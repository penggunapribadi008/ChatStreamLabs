//! YouTube interactions. No background API calls. Only the Dock may request changes.
use super::*;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Interactions {
    pub(super) level: Mutex<Option<Round>>,
    poll: tokio::sync::Mutex<Poll>,
}

#[derive(Default)]
struct Poll {
    epoch: u64,
    active: Option<String>,
    next_read: Option<Instant>,
}
pub(super) struct Round {
    video: String,
    until: Instant,
    number: usize,
    initial: usize,
    viewers: HashSet<String>,
}
impl Round {
    fn goal(&self) -> usize {
        (self.initial + (self.number - 1) * 5).min(100)
    }
    fn snapshot(&self, now: Instant) -> Value {
        json!({"level":self.number,"goal":self.goal(),"count":self.viewers.len(),
            "remaining":self.until.saturating_duration_since(now).as_millis() as u64})
    }
    fn add(&mut self, id: &str, now: Instant) -> bool {
        if id.is_empty() || now >= self.until || !self.viewers.insert(id.to_owned()) {
            return false;
        }
        if self.viewers.len() >= self.goal() {
            self.number += 1;
            self.viewers.clear();
            self.until = now + Duration::from_secs(300);
        }
        true
    }
}

// Called only for new messages from the live connector, never history or previews.
pub fn on_chat(s: &S, video: &str, c: &Value) {
    let mut level = s.official.interactions.level.lock().unwrap();
    let Some(round) = level.as_mut() else { return };
    if round.video != video
        || c.get("isOwner") == Some(&Value::Bool(true))
        || !c["message"].as_array().is_some_and(|m| !m.is_empty())
    {
        return;
    }
    let now = Instant::now();
    if round.add(c["author"]["channelId"].as_str().unwrap_or(""), now) {
        let update = round.snapshot(now);
        drop(level);
        s.emit("cslLevel", update);
    }
}

fn clean(v: &Value, max: usize) -> Result<&str> {
    let t = v.as_str().unwrap_or("").trim();
    if t.is_empty() || t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(format!("Isi teks 1–{max} karakter dalam satu baris."));
    }
    Ok(t)
}
fn create_body(b: &Value, chat: &str) -> Result<Value> {
    let question = clean(&b["question"], 100)?;
    let choices = b["options"]
        .as_array()
        .filter(|a| (2..=4).contains(&a.len()))
        .ok_or("Isi 2–4 pilihan.")?;
    let mut unique = HashSet::new();
    let mut options = vec![];
    for choice in choices {
        let t = clean(choice, 35)?;
        if !unique.insert(t.to_lowercase()) {
            return Err("Setiap pilihan harus berbeda.".into());
        }
        options.push(json!({"optionText":t}));
    }
    Ok(json!({"snippet":{"liveChatId":chat,"type":"pollEvent",
        "pollDetails":{"metadata":{"questionText":question,"options":options}}}}))
}

pub async fn run(s: &S, b: &Value) -> Value {
    match perform(s, b).await {
        Ok(v) => v,
        Err(error) => json!({"error":error}),
    }
}

async fn perform(s: &S, b: &Value) -> Result<Value> {
    let p = Platform::Youtube;
    let name = p.name();
    let video = active_target(s, p)?;
    let action = b["action"].as_str().unwrap_or("");
    let state = &s.official.interactions;
    if matches!(action, "level" | "start" | "stop") {
        let mut guard = state.level.lock().unwrap();
        let now = Instant::now();
        if guard.as_ref().is_some_and(|r| r.video != video) {
            *guard = None;
        }
        if action == "start" {
            if guard.as_ref().is_some_and(|r| r.until > now) {
                return Err("Tantangan masih berjalan.".into());
            }
            let initial = b["goal"]
                .as_u64()
                .filter(|v| matches!(v, 5 | 10 | 20))
                .ok_or("Pilih target awal.")? as usize;
            *guard = Some(Round {
                video,
                until: now + Duration::from_secs(300),
                number: 1,
                initial,
                viewers: HashSet::new(),
            });
        } else if action == "stop" {
            *guard = None;
        }
        return Ok(json!({"round":guard.as_ref().map(|r|r.snapshot(now))}));
    }

    let mut poll = state
        .poll
        .try_lock()
        .map_err(|_| "Tunggu permintaan sebelumnya.")?;
    let a = s
        .official
        .slots
        .lock()
        .unwrap()
        .get(name)
        .and_then(|v| v.account.clone())
        .ok_or("Izinkan kirim YouTube di Koneksi.")?;
    if !may_send(s, name)
        || !s.is_en(name)
        || a.target.as_ref() != Some(&video)
        || b["session"].as_str() != Some(a.epoch.to_string().as_str())
    {
        return Err("Akun atau siaran berubah. Periksa Koneksi.".into());
    }
    if poll.epoch != a.epoch {
        *poll = Poll {
            epoch: a.epoch,
            ..Default::default()
        };
    }
    let client = http()?;
    let token = access(&a)?;
    let url = format!("{YT}/liveChat/messages");
    let item = match action {
        "create" => {
            if poll.active.is_some() {
                return Err("Perbarui polling yang sedang aktif.".into());
            }
            let body = create_body(b, &a.chat)?;
            response(
                client
                    .post(endpoint(s, url))
                    .bearer_auth(token)
                    .query(&[("part", "id,snippet")])
                    .json(&body),
            )
            .await?
        }
        "refresh" => {
            if poll.next_read.is_some_and(|t| Instant::now() < t) {
                return Err("Tunggu sebentar sebelum memperbarui.".into());
            }
            poll.next_read = Some(Instant::now() + Duration::from_secs(5));
            let result = response(client.get(endpoint(s, url)).bearer_auth(token).query(&[
                ("part", "id,snippet"),
                ("liveChatId", a.chat.as_str()),
                (
                    "fields",
                    "activePollItem(id,snippet(pollDetails)),pollingIntervalMillis",
                ),
            ]))
            .await?;
            poll.next_read = Some(
                Instant::now()
                    + Duration::from_millis(
                        result["pollingIntervalMillis"]
                            .as_u64()
                            .unwrap_or(5000)
                            .clamp(5000, 86400000),
                    ),
            );
            result["activePollItem"].clone()
        }
        "close" => {
            let id = poll
                .active
                .as_deref()
                .filter(|id| Some(*id) == b["id"].as_str())
                .ok_or("Perbarui polling sebelum mengakhirinya.")?;
            response(
                client
                    .post(endpoint(s, format!("{url}/transition")))
                    .header(reqwest::header::CONTENT_LENGTH, "0")
                    .bearer_auth(token)
                    .query(&[("part", "id,snippet"), ("id", id), ("status", "closed")]),
            )
            .await?
        }
        _ => return Err("Aksi tidak dikenal.".into()),
    };
    if !check(s, p, a.epoch) || active_target(s, p)? != video {
        return Err("Siaran berubah. Periksa YouTube.".into());
    }
    if item.is_null() && action == "refresh" {
        poll.active = None;
        return Ok(json!({"poll":null}));
    }
    let id = field(&item, "/id")?;
    let details = &item["snippet"]["pollDetails"];
    let status = field(details, "/status")?;
    if !matches!(status, "active" | "closed") {
        return Err("Perbarui status polling.".into());
    }
    poll.active = (status == "active").then(|| id.to_owned());
    Ok(
        json!({"poll":{"id":id,"status":status,"question":details["metadata"]["questionText"],"options":details["metadata"]["options"]}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_viewers_and_expiry() {
        let t = Instant::now();
        let mut r = Round {
            video: "v".into(),
            until: t + Duration::from_secs(300),
            number: 1,
            initial: 5,
            viewers: HashSet::new(),
        };
        assert!(r.add("a", t));
        assert!(!r.add("a", t));
        for id in ["b", "c", "d", "e"] {
            assert!(r.add(id, t));
        }
        assert_eq!((r.number, r.goal(), r.viewers.len()), (2, 10, 0));
        assert!(!r.add("a", r.until));
    }
    #[test]
    fn only_valid_poll_input() {
        for choices in [
            json!(["A"]),
            json!([" A", "a"]),
            json!(["a", "b", "c", "d", "e"]),
            json!(["a", "b".repeat(36)]),
        ] {
            assert!(create_body(&json!({"question":"Q","options":choices}), "room").is_err());
        }
        let v = create_body(&json!({"question":"Q","options":["a","b"]}), "room").unwrap();
        assert_eq!(v["snippet"]["type"], "pollEvent");
        assert!(v["snippet"]["pollDetails"].get("status").is_none());
    }
}
