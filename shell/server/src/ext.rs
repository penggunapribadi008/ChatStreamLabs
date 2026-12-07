// Jembatan ke ekstensi Chrome (kirim chat, data tambahan YouTube) + tombol "Tambahkan overlay ke OBS". Port dari bagian akhir src/server.js.
use crate::server::*;
use crate::targets::*;
use crate::util::*;
use axum::extract::ws::{Message as WsMsg, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::{SinkExt, StreamExt};
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;

const OPEN_COOLDOWN: i64 = 15_000;
const OPEN_WAIT: u64 = 10_000;
const BG_WAIT: u64 = 3_000;

pub fn pname(p: &str) -> &'static str {
    match p {
        "youtube" => "YouTube",
        "tiktok" => "TikTok",
        "twitch" => "Twitch",
        _ => "Kick",
    }
}

// ---------------------------------------------------------------- alamat
pub fn chat_url_st(st: &St, p: &str) -> String {
    let c = |k: &str| vstr(st.cfg.get(k));
    match p {
        "youtube" => match yt_target(&c("youtube")) {
            None => String::new(),
            Some(t) => {
                if let Some(id) = t.live_id {
                    format!("https://www.youtube.com/watch?v={}", id)
                } else if let Some(h) = t.handle {
                    format!("https://www.youtube.com/{}/live", h)
                } else if let Some(c) = t.channel_id {
                    format!("https://www.youtube.com/channel/{}/live", c)
                } else if let Some(l) = t.legacy {
                    format!("https://www.youtube.com/{}/live", l)
                } else {
                    String::new()
                }
            }
        },
        "twitch" => tw_target(&c("twitch")).map(|u| format!("https://www.twitch.tv/popout/{}/chat?popout=", u)).unwrap_or_default(),
        "kick" => kk_target(&c("kick")).map(|u| format!("https://kick.com/{}", u)).unwrap_or_default(),
        _ => tt_target(&c("tiktok")).map(|u| format!("https://www.tiktok.com/@{}/live", u)).unwrap_or_default(),
    }
}
/// Alamat yang dibuka di tab latar. HARUS cocok dengan pola content script di extension/manifest.json.
pub fn ext_url_st(st: &St, p: &str) -> String {
    let c = |k: &str| vstr(st.cfg.get(k));
    match p {
        "youtube" => {
            let t = yt_target(&c("youtube"));
            let id = t.and_then(|t| t.live_id).filter(|x| !x.is_empty()).unwrap_or_else(|| st.yt_live.clone());
            if id.is_empty() { String::new() } else { format!("https://www.youtube.com/live_chat?is_popout=1&v={}", enc(&id)) }
        }
        "tiktok" => tt_target(&c("tiktok")).map(|u| format!("https://www.tiktok.com/@{}/live", u)).unwrap_or_default(),
        "twitch" => tw_target(&c("twitch")).map(|u| format!("https://www.twitch.tv/popout/{}/chat?popout=", u)).unwrap_or_default(),
        "kick" => kk_target(&c("kick")).map(|u| format!("https://kick.com/{}", u)).unwrap_or_default(),
        _ => String::new(),
    }
}
/// kunci halaman: SAMA dengan key() di extension/bg.js
pub fn page_key(u: &str) -> String {
    let Ok(x) = url::Url::parse(u) else { return String::new() };
    let h = x.host_str().unwrap_or("").trim_start_matches("www.").to_string();
    let p = x.path().to_lowercase();
    match h.as_str() {
        "youtube.com" => {
            let v = x.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.to_string());
            match v {
                Some(v) if !v.is_empty() && Regex::new(r"^/(live_chat|watch)").unwrap().is_match(&p) => format!("yt:{}", v),
                _ => String::new(),
            }
        }
        "tiktok.com" => Regex::new(r"^/(@[^/]+)/live").unwrap().captures(&p).map(|m| format!("tt:{}", &m[1])).unwrap_or_default(),
        "twitch.tv" => Regex::new(r"^/(?:popout/)?([a-z0-9_]+)").unwrap().captures(&p).map(|m| format!("tw:{}", &m[1])).unwrap_or_default(),
        "kick.com" => Regex::new(r"^/(?:popout/)?([a-z0-9_-]+)").unwrap().captures(&p).map(|m| format!("kk:{}", &m[1])).unwrap_or_default(),
        _ => String::new(),
    }
}
fn want_key_st(st: &St, p: &str) -> String {
    page_key(&ext_url_st(st, p))
}
fn ok_conn(c: &ExtConn, p: &str, w: &str) -> bool {
    c.platform == p && (c.page.is_empty() || w.is_empty() || c.key == w)
}

impl Srv {
    pub fn ext_url(&self, p: &str) -> String {
        ext_url_st(&self.st.lock().unwrap(), p)
    }
    pub fn chat_url(&self, p: &str) -> String {
        chat_url_st(&self.st.lock().unwrap(), p)
    }
    pub fn has_ext(&self, p: &str) -> bool {
        let st = self.st.lock().unwrap();
        let w = want_key_st(&st, p);
        st.ext.iter().any(|c| ok_conn(c, p, &w))
    }
    fn wrong_tab(&self, p: &str) -> bool {
        let st = self.st.lock().unwrap();
        let w = want_key_st(&st, p);
        !w.is_empty() && st.ext.iter().any(|c| c.platform == p && !c.page.is_empty() && c.key != w)
    }
    fn bg_conn(&self) -> Option<tokio::sync::mpsc::UnboundedSender<String>> {
        self.st.lock().unwrap().ext.iter().filter(|c| c.bg).last().map(|c| c.tx.clone())
    }
    fn auto_open_on(&self) -> bool {
        let st = self.st.lock().unwrap();
        let g = &st.settings["global"];
        !matches!(g.get("autoOpen"), Some(Value::Bool(false))) && matches!(g.get("sendOn"), Some(Value::Bool(true)))
    }
    pub fn auto_open(self: &S, p: &str) {
        if !self.auto_open_on() || !self.is_en(p) || self.has_ext(p) || self.ext_url(p).is_empty() {
            return;
        }
        let (me, p) = (self.clone(), p.to_string());
        tokio::spawn(async move {
            let _ = ensure_ext(&me, &p).await;
        });
    }
}

async fn wait_until(f: impl Fn() -> bool, ms: u64) -> bool {
    let end = std::time::Instant::now() + Duration::from_millis(ms);
    while std::time::Instant::now() < end {
        if f() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    f()
}

/// Pastikan content script platform terhubung: kalau belum, minta service worker membuka tab latar lalu tunggu. '' = terhubung, selain itu pesan error.
pub async fn ensure_ext(s: &S, p: &str) -> String {
    if s.has_ext(p) {
        return String::new();
    }
    let rx = {
        let mut st = s.st.lock().unwrap();
        if let Some(v) = st.opening.get_mut(p) {
            let (tx, rx) = oneshot::channel();
            v.push(tx);
            Some(rx)
        } else {
            st.opening.insert(p.to_string(), vec![]);
            None
        }
    };
    if let Some(rx) = rx {
        return rx.await.unwrap_or_default(); // panggilan bersamaan berbagi satu proses buka
    }
    let r = do_ensure(s, p).await;
    let ws = s.st.lock().unwrap().opening.remove(p).unwrap_or_default();
    for tx in ws {
        let _ = tx.send(r.clone());
    }
    r
}

async fn do_ensure(s: &S, p: &str) -> String {
    let nm = pname(p);
    let manual = format!("Buka halaman chat {} di Chrome sendiri (lihat Dashboard > Koneksi).", nm);
    if !s.auto_open_on() {
        return format!("ekstensi Chrome belum terhubung. {}", manual);
    }
    let url = s.ext_url(p);
    if url.is_empty() {
        let tip = if p == "youtube" { " (tunggu YouTube tersambung ke live yang sedang berjalan)" } else { " (isi username dulu di Koneksi)" };
        return format!("ekstensi Chrome belum terhubung dan alamat chat {} belum diketahui{}. {}", nm, tip, manual);
    }
    {
        let s2 = s.clone();
        wait_until(move || s2.bg_conn().is_some(), BG_WAIT).await;
    }
    let Some(bg) = s.bg_conn() else {
        return format!("ekstensi Chrome belum terhubung. Pastikan Chrome terbuka dan sudah login, ekstensi sudah dimuat ulang di chrome://extensions, lalu coba lagi. {}", manual);
    };
    let go = {
        let mut st = s.st.lock().unwrap();
        let last = st.last_open.get(p).copied().unwrap_or(0);
        if now_ms() - last > OPEN_COOLDOWN {
            st.last_open.insert(p.to_string(), now_ms());
            true
        } else {
            false
        }
    };
    if go {
        let _ = bg.send(json!({"type": "open", "platform": p, "url": url}).to_string());
    }
    {
        let (s2, p2) = (s.clone(), p.to_string());
        if wait_until(move || s2.has_ext(&p2), OPEN_WAIT).await {
            return String::new();
        }
    }
    if s.wrong_tab(p) {
        return format!("tab chat {} yang terbuka di Chrome bukan milik username yang kamu isi di Koneksi, jadi pesan tidak dikirim ke sana (supaya tidak salah channel). Halaman yang benar sudah diminta dibuka: tunggu sebentar lalu kirim lagi.", nm);
    }
    format!("halaman chat {} sudah dibuka di Chrome tetapi belum terhubung ke aplikasi (mungkin masih memuat atau belum login). Coba kirim lagi sebentar lagi.", nm)
}

async fn ext_send_raw(s: &S, platform: &str, text: &str) -> String {
    let (tx, rx, id) = {
        let mut st = s.st.lock().unwrap();
        let w = want_key_st(&st, platform);
        let Some(c) = st.ext.iter().find(|x| ok_conn(x, platform, &w)).map(|c| c.tx.clone()) else {
            return format!("ekstensi Chrome belum terhubung. Buka halaman chat {} di Chrome (lihat Dashboard > Koneksi).", pname(platform));
        };
        st.seq += 1;
        let id = st.seq.to_string();
        let (tx, rx) = oneshot::channel();
        st.pending_ext.insert(id.clone(), tx);
        (c, rx, id)
    };
    let as_of = if platform == "tiktok" { tt_target(&vstr(s.st.lock().unwrap().cfg.get("tiktok"))).map(|u| u.to_lowercase()) } else { None };
    let mut m = json!({"type": "send", "id": id, "text": text});
    if let Some(a) = as_of {
        m["as"] = json!(a);
    }
    let _ = tx.send(m.to_string());
    match tokio::time::timeout(Duration::from_secs(9), rx).await {
        Ok(Ok(r)) => {
            if truthy(r.get("ok")) { "ok".into() } else { first_str(&[r.get("error")]).unwrap_or_else(|| "gagal".into()) }
        }
        _ => {
            s.st.lock().unwrap().pending_ext.remove(&id);
            "halaman chat tidak merespons".into()
        }
    }
}

/// Kirim lewat ekstensi. Kalau tab baru dibuka dan kolom chat belum sempat tampil ("tidak ditemukan"), coba SEKALI lagi setelah jeda.
pub async fn ext_send(s: &S, platform: &str, text: &str) -> String {
    let mut fresh = false;
    if !s.has_ext(platform) {
        let e = ensure_ext(s, platform).await;
        if !e.is_empty() {
            return e;
        }
        fresh = true;
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
    let mut r = ext_send_raw(s, platform, text).await;
    if r != "ok" && fresh && r.to_lowercase().contains("tidak ditemukan") {
        tokio::time::sleep(Duration::from_millis(2500)).await;
        r = ext_send_raw(s, platform, text).await;
    }
    r
}

// v1.1.0: data YouTube yang tidak dibaca pembaca chat, dikirim ekstensi dari halaman chat YouTube di Chrome.
fn yt_recv(s: &S, m: &Value) {
    let k = vstr(m.get("k"));
    if k == "gift" && truthy(m.get("name")) && truthy(m.get("text")) {
        let img = vstr(m.get("img"));
        let re = Regex::new(r"(?i)^\s*(mengirimkan|mengirim|sent|sends?)\s+").unwrap();
        let g: String = re.replace(&vstr(m.get("text")), "").trim().chars().take(60).collect();
        let gift = if g.is_empty() { "hadiah".to_string() } else { g };
        let seq = {
            let mut st = s.st.lock().unwrap();
            st.seq += 1;
            st.seq
        };
        s.emit("msg", json!({"p": "youtube", "kind": "gift", "name": vstr(m.get("name")).chars().take(60).collect::<String>(), "gift": gift, "n": 1,
            "img": if img.starts_with("https://") { img } else { String::new() }, "t": now_ms(), "id": seq}));
    } else if k == "diag" && truthy(m.get("msg")) {
        s.note_log(&vstr(m.get("msg")).chars().take(780).collect::<String>());
    }
}

pub async fn ext_ws(State(s): State<S>, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
    let o = headers.get("origin").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let ok = o.is_empty() || Regex::new(r"^https://(www\.)?(youtube\.com|tiktok\.com|twitch\.tv|kick\.com)$").unwrap().is_match(&o) || o.starts_with("chrome-extension://");
    if !ok {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.on_upgrade(move |sock| ext_conn(s, sock))
}

async fn ext_conn(s: S, sock: WebSocket) {
    let (mut tx_ws, mut rx_ws) = sock.split();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let id = {
        let mut st = s.st.lock().unwrap();
        st.next_ext += 1;
        let id = st.next_ext;
        st.ext.push(ExtConn { id, tx: tx.clone(), platform: String::new(), bg: false, page: String::new(), key: String::new() });
        id
    };
    let w = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            if tx_ws.send(WsMsg::Text(m)).await.is_err() {
                break;
            }
        }
    });
    while let Some(Ok(m)) = rx_ws.next().await {
        let WsMsg::Text(raw) = m else { if matches!(m, WsMsg::Close(_)) { break } else { continue } };
        let Ok(m) = serde_json::from_str::<Value>(&raw) else { continue };
        let ty = vstr(m.get("type"));
        match ty.as_str() {
            "hello" if PF4.contains(&vstr(m.get("platform")).as_str()) => {
                let page: String = vstr(m.get("page")).chars().take(500).collect();
                let key = page_key(&page);
                let mut st = s.st.lock().unwrap();
                if let Some(c) = st.ext.iter_mut().find(|c| c.id == id) {
                    c.platform = vstr(m.get("platform"));
                    c.page = page;
                    c.key = key;
                }
            }
            "bg" => {
                // service worker ekstensi (pembuka tab latar); beri tahu versi aplikasi supaya ekstensi yang versinya beda memuat ulang dirinya
                let v = {
                    let mut st = s.st.lock().unwrap();
                    if let Some(c) = st.ext.iter_mut().find(|c| c.id == id) {
                        c.bg = true;
                    }
                    if st.ext_src_ok { st.app_ver.trim().to_string() } else { String::new() }
                };
                if !v.is_empty() {
                    let _ = tx.send(json!({"type": "ver", "version": v}).to_string());
                }
            }
            "ping" => {
                let _ = tx.send("{\"type\":\"pong\"}".into());
            }
            "yt" => {
                let plat = s.st.lock().unwrap().ext.iter().find(|c| c.id == id).map(|c| c.platform.clone()).unwrap_or_default();
                if plat == "youtube" && s.is_en("youtube") {
                    yt_recv(&s, &m);
                }
            }
            "result" => {
                let pid = vstr(m.get("id"));
                if let Some(t) = s.st.lock().unwrap().pending_ext.remove(&pid) {
                    let _ = t.send(m.clone());
                }
            }
            _ => {}
        }
    }
    s.st.lock().unwrap().ext.retain(|c| c.id != id);
    w.abort();
}

// ---------------------------------------------------------------- OBS (obs-websocket v5)
pub async fn obs_add(password: &str, port: u16, width: i64, height: i64, url: &str) -> Result<Value, String> {
    let fut = obs_inner(password, port, width, height, url);
    match tokio::time::timeout(Duration::from_secs(9), fut).await {
        Ok(r) => r,
        Err(_) => Err("OBS tidak merespons. Pastikan OBS sedang terbuka.".into()),
    }
}

async fn obs_inner(password: &str, port: u16, width: i64, height: i64, url: &str) -> Result<Value, String> {
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{}", port))
        .await
        .map_err(|_| "Tidak bisa terhubung ke OBS. Di OBS buka Tools > WebSocket Server Settings, lalu centang Enable WebSocket server.".to_string())?;
    let mut n = 0u32;
    // Hello (op 0) -> Identify (op 1) -> Identified (op 2)
    let mut identified = false;
    let mut result: Option<Value> = None;
    let mut pending: Option<(String, &'static str)> = None;
    let mut scene = String::new();
    let name = "ChatStream Overlay";
    let st = json!({"url": url, "width": if width != 0 { width } else { 500 }, "height": if height != 0 { height } else { 900 }, "fps": 30, "css": "body { background-color: rgba(0, 0, 0, 0); margin: 0px auto; overflow: hidden; }"});
    macro_rules! req {
        ($ty:expr, $data:expr, $tag:expr) => {{
            n += 1;
            let id = format!("r{}", n);
            let _ = ws.send(Message::Text(json!({"op": 6, "d": {"requestType": $ty, "requestId": id, "requestData": $data}}).to_string())).await;
            pending = Some((id, $tag));
        }};
    }
    while let Some(m) = ws.next().await {
        let m = match m {
            Ok(m) => m,
            Err(_) => return Err("Tidak bisa terhubung ke OBS. Di OBS buka Tools > WebSocket Server Settings, lalu centang Enable WebSocket server.".into()),
        };
        let raw = match m {
            Message::Text(t) => t,
            Message::Close(c) => {
                if c.map(|c| u16::from(c.code) == 4009).unwrap_or(false) {
                    return Err("Password WebSocket OBS salah.".into());
                }
                break;
            }
            _ => continue,
        };
        let Ok(m) = serde_json::from_str::<Value>(&raw) else { continue };
        let op = m.get("op").and_then(|x| x.as_i64()).unwrap_or(-1);
        if op == 0 {
            let mut idt = json!({"rpcVersion": 1, "eventSubscriptions": 0});
            if let Some(a) = m.pointer("/d/authentication").filter(|x| truthy(Some(x))) {
                if password.is_empty() {
                    return Err("OBS meminta password WebSocket. Isi kolom password OBS.".into());
                }
                use base64::Engine;
                let b64 = base64::engine::general_purpose::STANDARD;
                let s1 = b64.encode(Sha256::digest(format!("{}{}", password, vstr(a.get("salt"))).as_bytes()));
                idt["authentication"] = json!(b64.encode(Sha256::digest(format!("{}{}", s1, vstr(a.get("challenge"))).as_bytes())));
            }
            let _ = ws.send(Message::Text(json!({"op": 1, "d": idt}).to_string())).await;
        } else if op == 2 && !identified {
            identified = true;
            req!("GetCurrentProgramScene", json!({}), "scene");
        } else if op == 7 {
            let d = &m["d"];
            let Some((pid, tag)) = pending.clone() else { continue };
            if vstr(d.get("requestId")) != pid {
                continue;
            }
            pending = None;
            let ok = truthy(d.pointer("/requestStatus/result"));
            let code = d.pointer("/requestStatus/code").and_then(|x| x.as_i64()).unwrap_or(0);
            let comment = first_str(&[d.pointer("/requestStatus/comment")]).unwrap_or_else(|| "permintaan ke OBS gagal".into());
            let rd = d.get("responseData").cloned().unwrap_or(json!({}));
            match tag {
                "scene" => {
                    if !ok {
                        return Err(comment);
                    }
                    scene = first_str(&[rd.get("currentProgramSceneName"), rd.get("sceneName")]).unwrap_or_default();
                    req!("CreateInput", json!({"sceneName": scene, "inputName": name, "inputKind": "browser_source", "inputSettings": st, "sceneItemEnabled": true}), "create");
                }
                "create" => {
                    if ok {
                        result = Some(json!({"scene": scene}));
                        break;
                    }
                    if code != 601 {
                        return Err(comment);
                    }
                    req!("SetInputSettings", json!({"inputName": name, "inputSettings": st, "overlay": true}), "set");
                }
                "set" => {
                    if !ok {
                        return Err(comment);
                    }
                    req!("CreateSceneItem", json!({"sceneName": scene, "sourceName": name, "sceneItemEnabled": true}), "item");
                }
                "item" => {
                    result = Some(json!({"scene": scene}));
                    break;
                }
                _ => {}
            }
        }
    }
    let _ = ws.close(None).await;
    result.ok_or_else(|| "Tidak bisa terhubung ke OBS. Di OBS buka Tools > WebSocket Server Settings, lalu centang Enable WebSocket server.".to_string())
}
