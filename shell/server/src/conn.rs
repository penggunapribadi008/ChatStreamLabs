// Konektor: YouTube (yt.rs), Twitch (IRC lewat WebSocket), Kick (Pusher), TikTok (tiktok.rs).
// Port dari bagian startYT/startTT/startTW/startKK/pollXX di src/server.js.
use crate::platforms;
use crate::server::*;
use crate::targets::*;
use crate::util::*;
use crate::yt;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;

pub const KUA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const BADUN_TT: &str = "username tidak dikenali: isi @username TikTok (lihat di link tiktok.com/@...), bukan nama tampilan";
const BADUN_TW: &str = "username tidak dikenali: isi nama dari link twitch.tv/NAMA, bukan nama tampilan";
const BADUN_KK: &str = "username tidak dikenali: isi nama dari link kick.com/NAMA, bukan nama tampilan";

fn cfg_s(s: &S, k: &str) -> String {
    vstr(s.st.lock().unwrap().cfg.get(k))
}
pub fn cur_gen(s: &S, i: usize) -> u64 {
    s.st.lock().unwrap().gen[i]
}
/// naikkan generasi sambungan platform i dan hentikan tugas lamanya
fn bump(s: &S, i: usize) -> u64 {
    let mut st = s.st.lock().unwrap();
    if i == 0 { st.yt_live.clear(); }
    st.gen[i] += 1;
    if let Some(h) = st.tasks[i].take() {
        h.abort();
    }
    if let Some(h) = st.vpoll[i].take() {
        h.abort();
    }
    st.gen[i]
}
fn set_task(s: &S, i: usize, h: tokio::task::JoinHandle<()>) {
    s.st.lock().unwrap().tasks[i] = Some(h.abort_handle());
}
async fn retry_wait(s: &S, k: &str, msg: &str, ms: u64) {
    s.set_status(k, &format!("{} - coba lagi {} detik", msg, ((ms as f64) / 1000.0).round() as i64));
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

// ---------------------------------------------------------------- YouTube
pub fn start_yt(s: &S) {
    let my = bump(s, 0);
    crate::official::clear_sender(s,"youtube");
    s.set_viewers("youtube", None);
    if !s.is_en("youtube") {
        return s.set_status("youtube", "nonaktif");
    }
    let c = cfg_s(s, "youtube");
    if c.is_empty() {
        return s.set_status("youtube", "belum diisi");
    }
    let Some(t) = yt_target(&c) else { return s.set_status("youtube", "username tidak dikenali") };
    let h = tokio::spawn(run_yt(s.clone(), my, t));
    set_task(s, 0, h);
}

async fn run_yt(s: S, my: u64, t: YtTarget) {
    let mut memo = yt::Memo::default();
    loop {
        if cur_gen(&s, 0) != my {
            return;
        }
        s.set_status("youtube", "menyambung...");
        let note = {
            let s = s.clone();
            move |m: &str| s.note_log(m)
        };
        let f = yt::yt_find(&s, &t, &mut memo, &note).await;
        if cur_gen(&s, 0) != my {
            return;
        }
        let id = match f {
            Err(e) => {
                let linked = e.soft && crate::official::youtube::linked_handle(&s)
                    .is_some_and(|handle| handle.eq_ignore_ascii_case(&cfg_s(&s, "youtube")));
                let delay = if linked { 3_000 } else if e.hard { 60_000 } else { 15_000 };
                retry_wait(&s, "youtube", &e.err, delay).await;
                continue;
            }
            Ok(id) => id,
        };
        let mut opts = match yt::fetch_live_page(&s, &id).await {
            Err(e) => {
                retry_wait(&s, "youtube", &format!("gagal: {}", e), 15_000).await;
                continue;
            }
            Ok(o) => o,
        };
        // Ignore late results after disconnect or a channel change.
        {
            let mut st = s.st.lock().unwrap();
            if st.gen[0] != my { return; }
            st.yt_live = opts.live_id.clone();
        }
        poll_yt(&s, &opts.live_id, my);
        s.set_status("youtube", "terhubung");
        crate::official::youtube::connected_live(&s);
        // Sesudah tersambung, error sesaat (sinyal putus 1-2 detik) diabaikan; baru putus kalau 6 error dalam 20 detik (mis. live sudah berakhir).
        let mut errs: Vec<Instant> = vec![];
        let why = loop {
            tokio::time::sleep(Duration::from_millis(1000)).await;
            if cur_gen(&s, 0) != my {
                return;
            }
            match yt::fetch_chat(&s, &opts).await {
                Ok((items, cont)) => {
                    for c in items {
                        crate::official::interaction::on_chat(&s,&opts.live_id,&c);
                        let mut msg = yt::chat_to_msg(&c);
                        crate::official::interaction::remember(&s, &opts.live_id, &c, &mut msg);
                        s.push(msg);
                    }
                    opts.continuation = cont;
                }
                Err(e) => {
                    let now = Instant::now();
                    errs.retain(|t| now.duration_since(*t) < Duration::from_secs(20));
                    errs.push(now);
                    if errs.len() >= 6 {
                        break format!("gagal: {} (berulang)", e);
                    }
                }
            }
        };
        if cur_gen(&s, 0) != my {return;}
        crate::official::clear_sender(&s,"youtube");
        retry_wait(&s, "youtube", &why, 15_000).await;
    }
}

/// jumlah penonton YouTube tiap 20 dtk
pub fn poll_yt(s: &S, id: &str, my: u64) {
    let s2 = s.clone();
    let id = id.to_string();
    let h = tokio::spawn(async move {
        loop {
            if cur_gen(&s2, 0) != my {
                return;
            }
            let mut n = yt::yt_watching(&s2, &id).await;
            if n.is_none() {
                // cadangan: cara lama
                n = async {
                    let t = s2.http.get(yt::yurl(&format!("https://www.youtube.com/live_stats?v={}", id))).send().await.ok()?.text().await.ok()?;
                    let t = t.trim();
                    if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) { t.parse::<i64>().ok() } else { None }
                }
                .await;
            }
            if cur_gen(&s2, 0) != my {
                return;
            }
            s2.set_viewers("youtube", n);
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    });
    let mut st = s.st.lock().unwrap();
    if let Some(o) = st.vpoll[0].take() {
        o.abort();
    }
    st.vpoll[0] = Some(h.abort_handle());
}

// ---------------------------------------------------------------- TikTok (Rust sejak tahap 2: tiktok.rs)
pub fn start_tt(s: &S) {
    let my = bump(s, 1);
    s.set_viewers("tiktok", None);
    s.set_likes("tiktok", None);
    if !s.is_en("tiktok") {
        return s.set_status("tiktok", "nonaktif");
    }
    let c = cfg_s(s, "tiktok");
    if c.is_empty() {
        return s.set_status("tiktok", "belum diisi");
    }
    let Some(user) = tt_target(&c) else { return s.set_status("tiktok", BADUN_TT) };
    let h = crate::tiktok::spawn(s, my, user);
    set_task(s, 1, h);
}

// ---------------------------------------------------------------- Twitch
pub fn start_tw(s: &S) {
    let my = bump(s, 2);
    s.set_viewers("twitch", None);
    if !s.is_en("twitch") {
        return s.set_status("twitch", "nonaktif");
    }
    let c = cfg_s(s, "twitch");
    if c.is_empty() {
        return s.set_status("twitch", "belum diisi");
    }
    let Some(login) = tw_target(&c) else { return s.set_status("twitch", BADUN_TW) };
    let h = tokio::spawn(run_tw(s.clone(), my, login));
    set_task(s, 2, h);
}

fn poll_tw(s: &S, login: &str, my: u64) {
    let s2 = s.clone();
    let login = login.to_string();
    let h = tokio::spawn(async move {
        loop {
            if cur_gen(&s2, 2) != my {
                return;
            }
            let r = async {
                let r = s2
                    .http
                    .post("https://gql.twitch.tv/gql")
                    .header("Client-ID", "kimne78kx3ncx6brgo4mv6wki5h1ko")
                    .json(&json!({"query": format!("query{{user(login:\"{}\"){{stream{{viewersCount}}}}}}", login)}))
                    .send()
                    .await
                    .ok()?;
                let j: Value = r.json().await.ok()?;
                Some(match j.pointer("/data/user/stream").filter(|x| truthy(Some(x))) {
                    Some(st) => Some(num_or(st.get("viewersCount"), 0.0) as i64),
                    None => None,
                })
            }
            .await;
            s2.set_viewers("twitch", r.flatten());
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
    let mut st = s.st.lock().unwrap();
    if let Some(o) = st.vpoll[2].take() {
        o.abort();
    }
    st.vpoll[2] = Some(h.abort_handle());
}

async fn run_tw(s: S, my: u64, login: String) {
    let mut fails: u32 = 0; // gagal beruntun (jeda makin lama); reset saat berhasil JOIN
    loop {
        if cur_gen(&s, 2) != my {
            return;
        }
        s.set_status("twitch", "menyambung...");
        let msg = tw_once(&s, my, &login, &mut fails).await;
        if cur_gen(&s, 2) != my {
            return;
        }
        s.set_viewers("twitch", None);
        let d = backoff(fails, 10_000);
        fails += 1;
        retry_wait(&s, "twitch", &msg, d).await;
    }
}

/// satu sambungan Twitch IRC; mengembalikan alasan putus
async fn tw_once(s: &S, my: u64, login: &str, fails: &mut u32) -> String {
    let conn = tokio::time::timeout(Duration::from_secs(20), tokio_tungstenite::connect_async(std::env::var("CSL_TEST_TW_WS").unwrap_or_else(|_| "wss://irc-ws.chat.twitch.tv:443".into()))).await;
    let mut ws = match conn {
        Err(_) => return "koneksi macet".into(),
        Ok(Err(e)) => return format!("gagal: {}", e),
        Ok(Ok((w, _))) => w,
    };
    let mut last = Instant::now();
    for l in ["CAP REQ :twitch.tv/tags twitch.tv/commands".to_string(), "PASS SCHMOOPIIE".to_string(), format!("NICK justinfan{}", 10000 + rand::random::<u32>() % 80000), format!("JOIN #{}", login)] {
        if ws.send(Message::Text(l)).await.is_err() {
            return "terputus".into();
        }
    }
    let mut tick = tokio::time::interval(Duration::from_secs(30));
    tick.tick().await;
    loop {
        tokio::select! {
            m = ws.next() => {
                let Some(m) = m else { return "terputus".into() };
                let m = match m { Ok(m) => m, Err(e) => return format!("gagal: {}", e) };
                last = Instant::now();
                let raw = match m { Message::Text(t) => t, Message::Binary(b) => String::from_utf8_lossy(&b).to_string(), Message::Close(_) => return "terputus".into(), _ => continue };
                for line in raw.split("\r\n") {
                    if line.is_empty() { continue; }
                    if line.starts_with("PING") { let _ = ws.send(Message::Text(format!("PONG{}", &line[4..]))).await; continue; }
                    let Some(m) = platforms::parse_irc(line) else { continue };
                    if m.cmd == "JOIN" { *fails = 0; s.set_status("twitch", "terhubung"); poll_tw(s, login, my); continue; }
                    if m.cmd == "RECONNECT" { return "Twitch meminta sambung ulang".into(); }
                    for x in platforms::twitch_line(&m) { s.push(x); }
                }
            }
            _ = tick.tick() => {
                // Pengawas: sambungan yang diam-diam mati dulu tidak terdeteksi. 4 menit tanpa kabar = PING; 7 menit = putus.
                let i = last.elapsed();
                if i > Duration::from_secs(420) { return "tidak ada kabar dari Twitch".into(); }
                if i > Duration::from_secs(240) { let _ = ws.send(Message::Text("PING :tmi.twitch.tv".into())).await; }
            }
        }
    }
}

// ---------------------------------------------------------------- Kick
async fn kick_get(s: &S, url: &str) -> Result<Value, String> {
    let mut err = String::new();
    // Hanya untuk tes: CSL_TEST_KICK_API mengganti https://kick.com
    let url = &match std::env::var("CSL_TEST_KICK_API") {
        Ok(b) if !b.is_empty() => url.replacen("https://kick.com", b.trim_end_matches('/'), 1),
        _ => url.to_string(),
    };
    match s.http.get(url).header("User-Agent", KUA).header("Accept", "application/json").header("Accept-Language", "en-US,en;q=0.9").send().await {
        Ok(r) => {
            if r.status().is_success() {
                match r.json::<Value>().await {
                    Ok(j) => return Ok(j),
                    Err(e) => err = e.to_string(),
                }
            } else {
                err = format!("HTTP {}", r.status().as_u16());
            }
        }
        Err(e) => err = e.to_string(),
    }
    // Kick dilindungi Cloudflare: cadangan lewat jaringan Chromium milik cangkang (kalau cangkang mendukung)
    let r = s.bridge.ask("netFetch", vec![json!(url)], json!({"status": 0, "text": ""})).await;
    let st = r.get("status").and_then(to_num).unwrap_or(0.0) as i64;
    if st == 200 {
        match serde_json::from_str::<Value>(&vstr(r.get("text"))) {
            Ok(j) => return Ok(j),
            Err(e) => err = e.to_string(),
        }
    } else {
        err = format!("HTTP {}", st);
    }
    Err(err)
}

pub struct KInfo {
    pub room: i64,
    pub channel: i64,
    pub viewers: Option<i64>,
}
async fn kick_info(s: &S, slug: &str) -> Result<KInfo, String> {
    let j = match kick_get(s, &format!("https://kick.com/api/v2/channels/{}", slug)).await {
        Ok(j) => j,
        Err(_) => kick_get(s, &format!("https://kick.com/api/v1/channels/{}", slug)).await?,
    };
    let room = j.pointer("/chatroom/id").and_then(to_num).unwrap_or(0.0) as i64;
    let channel = if truthy(j.get("id")) { num_or(j.get("id"), 0.0) } else { num_or(j.pointer("/user/id"), 0.0) } as i64;
    let viewers = if truthy(j.get("livestream")) { Some(num_or(j.pointer("/livestream/viewer_count"), 0.0) as i64) } else { None };
    Ok(KInfo { room, channel, viewers })
}
fn kick_save(s: &S, st: &St) {
    let _ = std::fs::write(s.base.join("kick-cache.json"), Value::Object(st.kick_cache.clone()).to_string());
}
fn kick_remember(s: &S, slug: &str, room: i64, chan: i64) {
    if room == 0 {
        return;
    }
    let mut st = s.st.lock().unwrap();
    if let Some(o) = st.kick_cache.get(slug) {
        if o.get("room").and_then(|x| x.as_i64()) == Some(room) && o.get("chan").and_then(|x| x.as_i64()) == Some(chan) {
            return;
        }
    }
    st.kick_cache.insert(slug.into(), json!({"room": room, "chan": chan}));
    kick_save(s, &st);
}

fn poll_kk(s: &S, slug: &str, my: u64) {
    let s2 = s.clone();
    let slug = slug.to_string();
    let h = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            if cur_gen(&s2, 3) != my {
                return;
            }
            let v = kick_info(&s2, &slug).await.ok().and_then(|i| i.viewers);
            s2.set_viewers("kick", v);
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
    let mut st = s.st.lock().unwrap();
    if let Some(o) = st.vpoll[3].take() {
        o.abort();
    }
    st.vpoll[3] = Some(h.abort_handle());
}

pub fn start_kk(s: &S) {
    let my = bump(s, 3);
    s.set_viewers("kick", None);
    if !s.is_en("kick") {
        return s.set_status("kick", "nonaktif");
    }
    let c = cfg_s(s, "kick");
    if c.is_empty() {
        return s.set_status("kick", "belum diisi");
    }
    let Some(slug) = kk_target(&c) else { return s.set_status("kick", BADUN_KK) };
    let h = tokio::spawn(run_kk(s.clone(), my, slug));
    set_task(s, 3, h);
}

async fn run_kk(s: S, my: u64, slug: String) {
    let mut fails: u32 = 0;
    loop {
        if cur_gen(&s, 3) != my {
            return;
        }
        s.set_status("kick", "menyambung...");
        let msg = kk_once(&s, my, &slug, &mut fails).await;
        if cur_gen(&s, 3) != my {
            return;
        }
        s.set_viewers("kick", None);
        let d = backoff(fails, 15_000);
        fails += 1;
        retry_wait(&s, "kick", &msg, d).await;
    }
}

async fn kk_once(s: &S, my: u64, slug: &str, fails: &mut u32) -> String {
    let cfg_room = cfg_s(s, "kickRoom").parse::<i64>().unwrap_or(0);
    let mut room = cfg_room;
    let mut chan = 0i64;
    let mut used_cache = false;
    match kick_info(s, slug).await {
        Ok(i) => {
            if room == 0 {
                room = i.room;
            }
            chan = i.channel;
            if cfg_room == 0 {
                kick_remember(s, slug, room, chan);
            }
        }
        Err(e) => {
            if room == 0 {
                let c = s.st.lock().unwrap().kick_cache.get(slug).cloned();
                match c.filter(|c| truthy(c.get("room"))) {
                    Some(c) => {
                        room = c.get("room").and_then(|x| x.as_i64()).unwrap_or(0);
                        chan = c.get("chan").and_then(|x| x.as_i64()).unwrap_or(0);
                        used_cache = true;
                        eprintln!("[kick] API menolak ({}), memakai ID chatroom simpanan", e);
                    }
                    None => return format!("gagal ambil info channel ({}); isi \"ID chatroom Kick\" manual di Koneksi bila terus begini", e),
                }
            }
        }
    }
    if cur_gen(s, 3) != my {
        return String::new();
    }
    if room == 0 {
        return "channel tidak ketemu di Kick, cek username".into();
    }
    let t0 = Instant::now();
    let conn = tokio::time::timeout(Duration::from_secs(20), tokio_tungstenite::connect_async(std::env::var("CSL_TEST_KICK_WS").unwrap_or_else(|_| "wss://ws-us2.pusher.com/app/32cbd69e4b950bf97679?protocol=7&client=js&version=8.4.0&flash=false".into()))).await;
    let mut ws = match conn {
        Err(_) => return "koneksi macet".into(),
        Ok(Err(e)) => return format!("gagal: {}", e),
        Ok(Ok((w, _))) => w,
    };
    let mut seen: std::collections::VecDeque<String> = Default::default();
    let mut last = Instant::now();
    let mut connected = false;
    let mut tick = tokio::time::interval(Duration::from_secs(30));
    tick.tick().await;
    let room_re = regex::Regex::new(r"^chatrooms\.\d+\.v2$").unwrap();
    loop {
        tokio::select! {
            m = ws.next() => {
                let Some(m) = m else { return "terputus".into() };
                let m = match m { Ok(m) => m, Err(e) => return format!("gagal: {}", e) };
                last = Instant::now();
                let raw = match m { Message::Text(t) => t, Message::Binary(b) => String::from_utf8_lossy(&b).to_string(), Message::Close(_) => return "terputus".into(), _ => continue };
                let Ok(f) = serde_json::from_str::<Value>(&raw) else { continue };
                let ev = vstr(f.get("event"));
                if ev == "pusher:connection_established" {
                    let mut chans = vec![format!("chatrooms.{}.v2", room)];
                    if chan != 0 { chans.push(format!("channel.{}", chan)); chans.push(format!("channel_{}", chan)); }
                    for c in chans {
                        let _ = ws.send(Message::Text(json!({"event": "pusher:subscribe", "data": {"auth": "", "channel": c}}).to_string())).await;
                    }
                } else if ev == "pusher_internal:subscription_succeeded" {
                    if room_re.is_match(&vstr(f.get("channel"))) { connected = true; *fails = 0; s.set_status("kick", "terhubung"); poll_kk(s, slug, my); }
                } else if ev == "pusher:ping" {
                    let _ = ws.send(Message::Text(json!({"event": "pusher:pong", "data": {}}).to_string())).await;
                } else if !ev.is_empty() && !ev.starts_with("pusher") {
                    let key = format!("{}|{}", ev, vstr(f.get("data")));
                    if seen.contains(&key) { continue; }
                    seen.push_back(key);
                    if seen.len() > 200 { seen.pop_front(); }
                    for x in platforms::kick_event(&ev, f.get("data").unwrap_or(&Value::Null)) { s.push(x); }
                }
            }
            _ = tick.tick() => {
                // Pengawas. Pusher mengirim ping tiap ±2 menit: diam 4 menit = ping sendiri, 6 menit = putus. Belum masuk chatroom 25 detik = ulangi.
                if !connected && t0.elapsed() > Duration::from_secs(25) {
                    if used_cache { let mut st = s.st.lock().unwrap(); st.kick_cache.remove(slug); kick_save(s, &st); }
                    return "tidak bisa masuk chatroom Kick".into();
                }
                let i = last.elapsed();
                if i > Duration::from_secs(360) { return "tidak ada kabar dari Kick".into(); }
                if i > Duration::from_secs(240) { let _ = ws.send(Message::Text(json!({"event": "pusher:ping", "data": {}}).to_string())).await; }
            }
        }
    }
}

// ---------------------------------------------------------------- berhenti semua
pub fn stop_all(s: &S) {
    for p in ["youtube", "twitch"] { crate::official::clear_sender(s, p); }
    for i in 0..4 {
        bump(s, i);
    }
    s.st.lock().unwrap().yt_live.clear();
    for k in PF4 {
        s.set_viewers(k, None);
    }
    for k in PF4 {
        let en = s.is_en(k);
        s.set_status(k, if en { "terputus" } else { "nonaktif" });
    }
}
