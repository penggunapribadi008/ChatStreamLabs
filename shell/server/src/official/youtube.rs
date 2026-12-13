//! Keep a Google grant separate from permission to write to a specific live chat.
use super::*;
use crate::util::now_ms;
const KEY: &str = "youtube";
const FILE: &str = "youtube-session-v2.dpapi";
const STORAGE: &str = "Tidak bisa menyimpan sesi YouTube di Windows.";
const AGAIN: &str = "Izin Google kedaluwarsa. Login kembali.";
const CANCEL: &str = "Sesi berubah.";

#[derive(Clone)]
pub(super) struct Link {
    pub profile: Value,
    sealed: Vec<u8>,
}

fn open(bytes: &[u8]) -> Result<Value> {
    let data: Value = serde_json::from_slice(&protect(bytes, false)?).map_err(|_| AGAIN)?;
    if data["client"] != Platform::Youtube.client()?
        || data["host"] != relay_host()
        || data["format"] != "csl-youtube-v2"
    {
        return Err(AGAIN.into());
    }
    field(&data, "/refresh")?;
    field(&data, "/id")?;
    Ok(data)
}
fn remove(s: &S) -> Result<()> {
    match std::fs::remove_file(s.base.join(FILE)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err("Gagal menghapus sesi lokal. Periksa izin folder data CSL.".into()),
    }
}
fn save(s: &S, epoch: u64, data: &Value) -> Result<()> {
    let sealed = protect(data.to_string().as_bytes(), true)?;
    let mut slots = s.official.slots.lock().unwrap();
    let slot = slots
        .get_mut(KEY)
        .filter(|v| v.epoch == epoch)
        .ok_or(CANCEL)?;
    let tmp = s
        .base
        .join(format!("{}.{}.tmp", FILE, rand::random::<u64>()));
    let result = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| {
            use std::io::Write;
            f.write_all(&sealed)?;
            f.sync_all()
        })
        .and_then(|_| std::fs::rename(&tmp, s.base.join(FILE)));
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
        return Err(STORAGE.into());
    }
    slot.link = Some(Link {
        profile: data["profile"].clone(),
        sealed,
    });
    slot.notice.clear();
    Ok(())
}

pub fn linked_handle(s: &S) -> Option<String> {
    let slots = s.official.slots.lock().unwrap();
    let profile = &slots.get(KEY)?.link.as_ref()?.profile;
    Some(profile["handle"].as_str()?.to_owned())
}

pub fn follow(s: &S) {
    let Some(handle) = linked_handle(s) else { return };
    if !s.is_en(KEY) { return; }
    let enabled = {
        let mut st = s.st.lock().unwrap();
        if st.cfg.get(KEY).and_then(Value::as_str) != Some(&handle) {
            st.cfg.insert(KEY.into(), json!(handle));
            s.save_cfg(&st);
        }
        st.cfg["enabled"].clone()
    };
    s.emit("cfg", json!({"enabled":enabled, "youtube":handle}));
    crate::conn::start_yt(s);
}

pub fn restore(s: &S) {
    if !crate::PUBLIC_BUILD || !youtube_ready() || Platform::Youtube.client().is_err() {
        return;
    }
    let path = s.base.join(FILE);
    if !path.exists() {
        return;
    }
    let mut slots = s.official.slots.lock().unwrap();
    let slot = slots.entry(KEY.into()).or_default();
    match std::fs::read(path)
        .ok()
        .and_then(|v| open(&v).ok().map(|d| (v, d)))
    {
        Some((sealed, mut d)) => {
            let age = now_ms().saturating_sub(d["checked"].as_i64().unwrap_or(0));
            if !(0..2_592_000_000).contains(&age) {
                // Discard stale display data without signing the user out.
                d["profile"] = json!({"name":"YouTube"});
                d["until"] = json!(0);
                let epoch = slot.epoch;
                drop(slots);
                if save(s, epoch, &d).is_err() {
                    let _ = remove(s);
                    return;
                }
                let owner = s.clone();
                tokio::spawn(async move {
                    if let Err(msg) = renew(&owner, &mut d, epoch).await {
                        let mut slots = owner.official.slots.lock().unwrap();
                        let Some(v) = slots.get_mut(KEY).filter(|v| v.epoch == epoch) else {
                            return;
                        };
                        if msg == AGAIN {
                            v.link = None;
                            let _ = remove(&owner);
                        }
                        v.notice = msg;
                    } else if owner.st.lock().unwrap().gen[0] == 0 {
                        follow(&owner);
                    }
                    publish(&owner);
                });
                return;
            }
            slot.link = Some(Link {
                profile: d["profile"].clone(),
                sealed,
            });
        }
        None => slot.notice = "Sesi tidak dapat dibuka. Login kembali.".into(),
    }
}

pub(super) fn unlink(s: &S) -> Result<Option<String>> {
    let mut slots = s.official.slots.lock().unwrap();
    let slot = slots.entry(KEY.to_string()).or_default();
    let token = slot
        .link
        .as_ref()
        .and_then(|l| open(&l.sealed).ok())
        .and_then(|d| d["refresh"].as_str().map(String::from));
    remove(s)?;
    slot.link = None;
    slot.epoch = slot.epoch.wrapping_add(1);
    slot.ready = false;
    slot.account = None;
    slot.pending = None;
    if let Some(task) = slot.reader.take() {
        task.abort();
    }
    Ok(token)
}

fn credentials(data: &mut Value, result: &Value, start: i64) -> Result<()> {
    let ttl = result["expires_in"]
        .as_i64()
        .filter(|n| *n > 0 && *n <= 86400)
        .ok_or(AGAIN)?;
    if result["scope"]
        .as_str()
        .is_some_and(|scope| scope != Platform::Youtube.scopes(true, true))
    {
        return Err(AGAIN.into());
    }
    if let Some(refresh) = result["refresh_token"].as_str().filter(|v| !v.is_empty()) {
        data["refresh"] = json!(refresh);
    }
    field(data, "/refresh").map_err(|_| {
        "Google belum memberi izin offline. Periksa Worker versi 2 lalu login lagi."
    })?;
    data["access"] = json!(field(result, "/access_token")?);
    data["until"] = json!(start + ttl * 1000);
    Ok(())
}

async fn identify(s: &S, d: &mut Value) -> Result<()> {
    let result = response(
        http()?
            .get(endpoint(s, format!("{YT}/channels")))
            .bearer_auth(field(d, "/access")?)
            .query(&[("part", "snippet"), ("mine", "true")]),
    )
    .await?;
    let id = field(&result, "/items/0/id")?;
    if d["id"].as_str().is_some_and(|prev| prev != id) {
        return Err(AGAIN.into());
    }
    let snippet = &result["items"][0]["snippet"];
    let handle = snippet["customUrl"]
        .as_str()
        .filter(|v| v.starts_with('@') && v.len() > 1 && !v.contains(char::is_whitespace))
        .unwrap_or(id);
    let avatar = snippet
        .pointer("/thumbnails/default/url")
        .and_then(Value::as_str)
        .filter(|v| {
            v.starts_with("https://yt3.ggpht.com/")
                || v.starts_with("https://yt3.googleusercontent.com/")
        });
    d["id"] = json!(id);
    d["profile"] = json!({"name":field(snippet,"/title")?,"handle":handle,"avatar":avatar});
    d["checked"] = json!(now_ms());
    Ok(())
}

pub(super) async fn bind(s: &S, epoch: u64, result: &Value, start: i64) -> Result<()> {
    let mut d =
        json!({"format":"csl-youtube-v2","client":Platform::Youtube.client()?,"host":relay_host()});
    credentials(&mut d, result, start)?;
    identify(s, &mut d).await?;
    save(s, epoch, &d)?;
    publish(s);
    if let Ok(video) = active_target(s, Platform::Youtube) {
        self::start(s, video, epoch).await;
    } else if check(s, Platform::Youtube, epoch) {
        follow(s);
    }
    Ok(())
}

async fn renew(s: &S, d: &mut Value, epoch: u64) -> Result<()> {
    if !check(s, Platform::Youtube, epoch) {
        return Err(CANCEL.into());
    }
    let client = Platform::Youtube.client()?;
    let mut params = vec![
        ("grant_type", "refresh_token"),
        ("client_id", client.as_str()),
        ("refresh_token", field(d, "/refresh")?),
    ];
    let secret;
    let url = if relay_host().is_empty() {
        secret = local_secret(&client).ok_or(AGAIN)?;
        params.push(("client_secret", secret.as_str()));
        Platform::Youtube.token_url().to_owned()
    } else {
        relay_url(relay_host())?;
        format!("https://{}/refresh", relay_host())
    };
    let start = now_ms();
    let result = request_result(http()?.post(endpoint(s, url)).form(&params), true)
        .await
        .map_err(|e| {
            if e.contains("(invalid_grant)") {
                AGAIN.to_string()
            } else {
                e
            }
        })?;
    credentials(d, &result, start)?;
    identify(s, d).await?;
    save(s, epoch, d)
}

pub fn connected_live(s: &S) {
    let Ok(video) = active_target(s, Platform::Youtube) else {
        return;
    };
    let mut slots = s.official.slots.lock().unwrap();
    let Some(slot) = slots.get_mut(KEY).filter(|v| v.link.is_some()) else {
        return;
    };
    if let Some(old) = slot.reader.take() {
        old.abort();
    }
    slot.ready = false;
    slot.account = None;
    slot.epoch = slot.epoch.wrapping_add(1);
    let epoch = slot.epoch;
    let owner = s.clone();
    slot.reader = Some(
        tokio::spawn(async move {
            start(&owner, video, epoch).await;
        })
        .abort_handle(),
    );
    drop(slots);
    publish(s);
}

async fn start(s: &S, video: String, epoch: u64) {
    activate(s, video, epoch).await;
    let mut slots = s.official.slots.lock().unwrap();
    if let Some(slot) = slots.get_mut(KEY).filter(|v| v.epoch == epoch) {
        watch(s, slot);
    }
}

async fn activate(s: &S, video: String, epoch: u64) {
    let outcome = prepare(s, &video, epoch).await;
    let mut slots = s.official.slots.lock().unwrap();
    let Some(slot) = slots.get_mut(KEY).filter(|v| v.epoch == epoch) else {
        return;
    };
    match outcome {
        Ok(a) => {
            slot.valid_until = Some(a.expires);
            slot.ready = true;
            slot.notice.clear();
            slot.account = Some(a);
        }
        Err(msg) => {
            slot.ready = false;
            slot.account = None;
            if msg == AGAIN {
                slot.link = None;
                let _ = remove(s);
            }
            slot.notice = msg;
        }
    }
    drop(slots);
    publish(s);
}

async fn prepare(s: &S, video: &str, epoch: u64) -> Result<Account> {
    let sealed = s
        .official
        .slots
        .lock()
        .unwrap()
        .get(KEY)
        .filter(|v| v.epoch == epoch)
        .and_then(|v| v.link.as_ref())
        .ok_or(CANCEL)?
        .sealed
        .clone();
    let mut d = open(&sealed)?;
    if d["until"].as_i64().unwrap_or(0) <= now_ms() + 60000 {
        renew(s, &mut d, epoch).await?;
    }
    let mut retried = false;
    let live = loop {
        let result = response(
            http()?
                .get(endpoint(s, format!("{YT}/liveBroadcasts")))
                .bearer_auth(field(&d, "/access")?)
                .query(&[
                    ("part", "id,snippet,status"),
                    ("broadcastStatus", "active"),
                    ("broadcastType", "all"),
                    ("maxResults", "50"),
                ]),
        )
        .await;
        match result {
            Err(e) if !retried && e.contains("(HTTP 401)") => {
                retried = true;
                if !check(s, Platform::Youtube, epoch) {
                    return Err(CANCEL.into());
                }
                renew(s, &mut d, epoch).await?;
            }
            other => break other?,
        }
    };
    let token = field(&d, "/access")?;
    let id = field(&d, "/id")?;
    let item = live["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| {
            v["id"] == video
                && v["status"]["lifeCycleStatus"] == "live"
                && v["snippet"]["channelId"] == id
        })
        .ok_or("Kanal berbeda atau siaran belum aktif. Hanya baca.")?;
    if !check(s, Platform::Youtube, epoch)
        || !s.is_en(KEY)
        || active_target(s, Platform::Youtube)? != video
    {
        return Err(CANCEL.into());
    }
    let ms = d["until"].as_i64().unwrap_or_default() - now_ms();
    if ms < 1000 {
        return Err(AGAIN.into());
    }
    Ok(Account {
        target: Some(video.into()),
        id: id.into(),
        chat: field(item, "/snippet/liveChatId")?.into(),
        protected: protect(token.as_bytes(), true)?,
        name: field(&d, "/profile/name")?.into(),
        epoch,
        write: true,
        expires: Instant::now() + Duration::from_millis(ms as u64),
    })
}

// Sleep only while a verified live is connected. Never retry a message or a poll.
pub(super) fn watch(s: &S, slot: &mut Slot) {
    let Some(a) = slot.account.as_ref() else {
        return;
    };
    let Some(video) = a.target.clone() else {
        return;
    };
    let epoch = a.epoch;
    let owner = s.clone();
    let mut expires = a.expires;
    slot.reader = Some(
        tokio::spawn(async move {
            loop {
                let left = expires.saturating_duration_since(Instant::now());
                tokio::time::sleep(
                    left.saturating_sub(Duration::from_secs(45))
                        .max(Duration::from_secs(5)),
                )
                .await;
                if active_target(&owner, Platform::Youtube).ok().as_ref() != Some(&video)
                    || !check(&owner, Platform::Youtube, epoch)
                {
                    break;
                }
                activate(&owner, video.clone(), epoch).await;
                let slots = owner.official.slots.lock().unwrap();
                let Some(a) = slots
                    .get(KEY)
                    .filter(|v| v.epoch == epoch)
                    .and_then(|v| v.account.as_ref())
                else {
                    break;
                };
                expires = a.expires;
            }
        })
        .abort_handle(),
    );
}
