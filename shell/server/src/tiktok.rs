// Konektor TikTok LIVE dalam Rust (tahap 2): pengganti src/connectors.js startTT + pustaka tiktok-live-connector 2.5.0 (kode itu diport apa adanya).
// Alur (sama dengan pustaka): cari room ID (HTML SIGI_STATE -> api-live -> Euler) -> info room (offline = status 4) -> minta URL WebSocket yang
// DITANDATANGANI server Euler Stream (balasan protobuf) -> sambung WebSocket, kirim im_enter_room, heartbeat 10 dtk, ack, dekode pesan.
// Logika event/like/hadiah/penonton SAMA dengan connectors.js (termasuk nama field yang dicari; lihat HANDOFF.md soal temuan nama field).
use crate::conn::cur_gen;
use crate::pb;
use crate::server::S;
use crate::util::*;
use futures_util::{SinkExt, StreamExt};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};

const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/129.0.0.0 Safari/537.36 Edg/128.0.2739.79";
const LIB_VER: &str = "2.5.0";
const HOST_WEB: &str = "www.tiktok.com";
const HOST_WEBCAST: &str = "webcast.tiktok.com";

fn test_base(var: &str, real: &str) -> String {
    match std::env::var(var) {
        Ok(b) if !b.is_empty() => b.trim_end_matches('/').to_string(),
        _ => real.to_string(),
    }
}
fn sign_base() -> String {
    match std::env::var("SIGN_API_URL") {
        Ok(b) if !b.is_empty() => b.trim_end_matches('/').to_string(),
        _ => test_base("CSL_TEST_EULER", "https://api.eulerstream.com"),
    }
}
fn web_base(host: &str) -> String {
    // hanya tes: CSL_TEST_TT_WEB / CSL_TEST_TT_WEBCAST mengganti https://www.tiktok.com / https://webcast.tiktok.com
    let var = if host == HOST_WEB { "CSL_TEST_TT_WEB" } else { "CSL_TEST_TT_WEBCAST" };
    test_base(var, &format!("https://{}", host))
}

// ---------------------------------------------------------------- klien HTTP (params, header, cookie seperti pustaka)
struct Client {
    http: reqwest::Client,
    jar: Mutex<IndexMap<String, String>>,
    params: Mutex<Vec<(String, String)>>,
}
impl Client {
    fn new() -> Client {
        let ver = &UA[UA.find('/').unwrap() + 1..];
        let did: String = (0..19).map(|_| char::from(b'0' + (rand::random::<u8>() % 10))).collect();
        let kv = |k: &str, v: &str| (k.to_string(), v.to_string());
        let params = vec![
            kv("aid", "1988"), kv("app_language", "en"), kv("app_name", "tiktok_web"), kv("browser_language", "en-DE"), kv("browser_name", "Mozilla"), kv("browser_online", "true"),
            kv("browser_platform", "MacIntel"), kv("browser_version", ver), kv("cookie_enabled", "true"), kv("device_platform", "web_pc"), kv("focus_state", "true"), kv("from_page", "user"),
            kv("history_len", "10"), kv("is_fullscreen", "false"), kv("is_page_visible", "true"), kv("screen_height", "1080"), kv("screen_width", "1920"), kv("tz_name", "Europe/Berlin"),
            kv("referer", "https://www.tiktok.com/"), kv("root_referer", "https://www.tiktok.com/"), kv("channel", "tiktok_web"), kv("data_collection_enabled", "true"), kv("os", "mac"),
            kv("priority_region", "DE"), kv("region", "DE"), kv("user_is_login", "true"), kv("webcast_language", "en"), kv("device_id", &did),
            kv("cursor", ""), kv("room_id", ""), kv("internal_ext", ""),
        ];
        let mut jar = IndexMap::new();
        jar.insert("tt-target-idc".to_string(), "useast1a".to_string());
        Client { http: reqwest::Client::builder().redirect(reqwest::redirect::Policy::limited(10)).build().unwrap(), jar: Mutex::new(jar), params: Mutex::new(params) }
    }
    fn set_param(&self, k: &str, v: &str) {
        let mut p = self.params.lock().unwrap();
        match p.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 = v.to_string(),
            None => p.push((k.to_string(), v.to_string())),
        }
    }
    fn query(&self, extra: &[(&str, &str)]) -> String {
        let mut p = self.params.lock().unwrap().clone();
        for (k, v) in extra {
            match p.iter_mut().find(|x| x.0 == *k) {
                Some(x) => x.1 = v.to_string(),
                None => p.push((k.to_string(), v.to_string())),
            }
        }
        let mut s = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in p {
            s.append_pair(&k, &v);
        }
        s.finish()
    }
    fn cookie_string(&self, anonymous: bool) -> String {
        let enc = |s: &str| crate::targets::enc(s);
        self.jar.lock().unwrap().iter().filter(|(k, _)| !anonymous || !["sessionid", "sessionid_ss", "sid_tt", "sid_guard", "tt-target-idc"].contains(&k.as_str())).map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("; ")
    }
    fn set_cookie_raw(&self, raw: &str) {
        let first = raw.split(';').next().unwrap_or("");
        let mut parts = first.split('=');
        let name = parts.next().unwrap_or("").to_string();
        let value = parts.collect::<Vec<_>>().join("=");
        if !name.is_empty() {
            self.jar.lock().unwrap().insert(crate::targets::dec(&name), crate::targets::dec(&value));
        }
    }
    fn take_cookies(&self, r: &reqwest::Response) {
        for c in r.headers().get_all("set-cookie") {
            if let Ok(s) = c.to_str() {
                self.set_cookie_raw(s);
            }
        }
    }
    async fn get(&self, host: &str, path: &str, extra: &[(&str, &str)]) -> Result<reqwest::Response, String> {
        let url = format!("{}/{}?{}", web_base(host), path, self.query(extra));
        let r = self
            .http
            .get(&url)
            .header("Cookie", self.cookie_string(false))
            .header("Cache-Control", "max-age=0")
            .header("User-Agent", UA)
            .header("Accept", "text/html,application/json,application/protobuf")
            .header("Referer", "https://www.tiktok.com/")
            .header("Origin", "https://www.tiktok.com")
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Sec-Fetch-Site", "same-site")
            .header("Sec-Fetch-Mode", "cors")
            .header("Sec-Fetch-Dest", "empty")
            .header("Sec-Fetch-Ua-Mobile", "?0")
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        self.take_cookies(&r);
        if !r.status().is_success() {
            return Err(format!("Response code {} ({})", r.status().as_u16(), r.status().canonical_reason().unwrap_or("")));
        }
        Ok(r)
    }
    async fn get_json(&self, host: &str, path: &str, extra: &[(&str, &str)]) -> Result<Value, String> {
        self.get(host, path, extra).await?.json::<Value>().await.map_err(|e| e.to_string())
    }
}

fn euler_req(c: &Client, path: &str, q: &[(&str, String)], accept: &str) -> reqwest::RequestBuilder {
    let mut s = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in q {
        s.append_pair(k, v);
    }
    let qs = s.finish();
    let mut rb = c
        .http
        .get(format!("{}{}{}{}", sign_base(), path, if qs.is_empty() { "" } else { "?" }, qs))
        .header("Accept", accept)
        .header("User-Agent", format!("tiktok-live-connector/{} {}", LIB_VER, if cfg!(windows) { "win32" } else { "linux" }))
        .timeout(Duration::from_secs(10));
    if let Ok(k) = std::env::var("SIGN_API_KEY") {
        if !k.is_empty() {
            rb = rb.header("x-api-key", k);
        }
    }
    rb
}

async fn fetch_room_id(c: &Client, user: &str) -> Result<String, String> {
    // 1) HTML (SIGI_STATE)
    let r1 = async {
        let t = c.get(HOST_WEB, &format!("@{}/live", user), &[]).await?.text().await.map_err(|e| e.to_string())?;
        let m = Regex::new(r#"<script id="SIGI_STATE" type="application/json">(.*?)</script>"#).unwrap().captures(&t).ok_or("Failed to extract the SIGI_STATE HTML tag, you might be blocked by TikTok.")?;
        let j: Value = serde_json::from_str(&m[1]).map_err(|_| "Failed to parse SIGI_STATE into JSON. Are you captcha-blocked by TikTok?".to_string())?;
        let room = j.pointer("/LiveRoom/liveRoomUserInfo").ok_or("Failed to extract the LiveRoom object from SIGI_STATE.")?;
        let id = vstr(room.pointer("/user/roomId"));
        if id.is_empty() { Err("Failed to extract Room ID from HTML.".to_string()) } else { Ok(id) }
    }
    .await;
    if let Ok(id) = r1 {
        return Ok(id);
    }
    // 2) api-live
    let r2 = async {
        let j = c.get_json(HOST_WEB, "api-live/user/room/", &[("uniqueId", user), ("sourceType", "54")]).await?;
        if truthy(j.get("statusCode")) {
            return Err(format!("API Error {} ({})", vstr(j.get("statusCode")), first_str(&[j.get("message")]).unwrap_or_else(|| "Unknown Error".into())));
        }
        let id = vstr(j.pointer("/data/user/roomId"));
        if id.is_empty() { Err("Failed to extract Room ID from API.".to_string()) } else { Ok(id) }
    }
    .await;
    if let Ok(id) = r2 {
        return Ok(id);
    }
    // 3) Euler Stream (jalan terakhir)
    let r3 = async {
        let r = euler_req(c, &format!("/webcast/anchors/{}/room_id", crate::targets::enc(user)), &[], "application/json").send().await.map_err(|e| e.to_string())?;
        let j: Value = r.json().await.map_err(|e| e.to_string())?;
        let code = j.get("code").and_then(|x| x.as_i64()).unwrap_or(0);
        if [401, 402, 403].contains(&code) {
            return Err("Failed to retrieve Room ID from Euler Stream (no permission)".to_string());
        }
        if !truthy(j.get("ok")) {
            return Err(format!("Failed to retrieve Room ID from Euler due to an error: {}", vstr(j.get("message"))));
        }
        let id = vstr(j.get("room_id"));
        if id.is_empty() { Err("Failed to extract Room ID from Euler.".to_string()) } else { Ok(id) }
    }
    .await;
    r3.map_err(|_| "Failed to retrieve Room ID from all sources.".to_string())
}

async fn fetch_room_info(c: &Client, room_id: &str) -> Result<Value, String> {
    c.get_json(HOST_WEBCAST, "webcast/room/info/", &[("room_id", room_id)]).await
}

struct Signed {
    result: Value,
    room_id: Option<String>,
}
async fn fetch_signed(c: &Client, room_id: &str, cursor: &str) -> Result<Signed, String> {
    let q = [("client", "ttlive-node".to_string()), ("cursor", cursor.to_string()), ("user_agent", UA.to_string()), ("client_enter", "true".to_string()), ("platform", "web".to_string())];
    let r = euler_req(c, &format!("/webcast/rooms/{}/connect", crate::targets::enc(room_id)), &q, "application/protobuf,application/json").send().await.map_err(|e| format!("Connect Error: Failed to connect to sign server. {}", e))?;
    let st = r.status().as_u16();
    let ck = r.headers().get("x-set-tt-cookie").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    let rid = r.headers().get("x-room-id").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    let body = r.bytes().await.map_err(|e| e.to_string())?;
    let msg = |b: &[u8]| serde_json::from_slice::<Value>(b).ok();
    if st == 429 {
        let d = msg(&body).unwrap_or(json!({}));
        let lbl = first_str(&[d.get("limit_label")]).map(|l| format!("({}) ", l)).unwrap_or_default();
        return Err(format!("{}Too many connections started, try again later.", lbl));
    }
    if st == 402 {
        return Err("Error fetching the signed TikTok WebSocket".into());
    }
    if st != 200 {
        return Err(format!("[fetchSignedWebSocketFromEulerRoute] Unexpected sign server status {}. Payload:\n{}", st, String::from_utf8_lossy(&body)));
    }
    let Some(ck) = ck else { return Err("[fetchSignedWebSocketFromEulerRoute] No cookies received from sign server.".into()) };
    c.set_cookie_raw(&ck);
    let result = pb::decode("ProtoMessageFetchResult", &body).map_err(|e| format!("Failed to decode message type: ProtoMessageFetchResult: {}", e))?;
    Ok(Signed { result, room_id: rid })
}

// ---------------------------------------------------------------- total like dari info room (port findLikes/takeLikes)
fn num_of(v: &Value) -> Option<f64> {
    let n = match v {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) if !s.is_empty() => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    if n.is_finite() && n >= 0.0 { Some(n) } else { None }
}
fn find_likes(o: &Value, d: u32) -> Option<f64> {
    let lkey = Regex::new(r"(?i)^(total_?)?likes?(_?(count|cnt|num|total))?$").unwrap();
    let lskip = Regex::new(r"(?i)^(owner|user|author|anchor|host|gift|battle|link|cover|avatar|badge|fans|rank|top_?viewer|room_?auth)").unwrap();
    if d > 4 {
        return None;
    }
    let entries: Vec<(String, &Value)> = match o {
        Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(a) if a.len() <= 20 => a.iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
        _ => return None,
    };
    let mut best: Option<f64> = None;
    for (k, v) in entries {
        let n = if lkey.is_match(&k) {
            num_of(v)
        } else if (v.is_object() || v.is_array()) && !lskip.is_match(&k) {
            find_likes(v, d + 1)
        } else {
            None
        };
        if let Some(n) = n {
            if best.map(|b| n > b).unwrap_or(true) {
                best = Some(n);
            }
        }
    }
    best
}
fn likes_of(r: &Value) -> Option<f64> {
    if !r.is_object() {
        return None;
    }
    find_likes(if r.get("data").map(|d| d.is_object()).unwrap_or(false) { &r["data"] } else { r }, 0)
}

// ---------------------------------------------------------------- state bersama (seperti variabel modul connectors.js; direset tiap startTT)
#[derive(Default)]
struct Shared {
    like_buf: IndexMap<String, i64>,
    like_tot: IndexMap<String, i64>,
    like_timer: bool,
    room_likes: f64,
}
type Sh = Arc<Mutex<Shared>>;

fn like_add(s: &S, sh: &Sh, name: &str, n: i64) {
    let start = {
        let mut g = sh.lock().unwrap();
        *g.like_buf.entry(name.to_string()).or_insert(0) += n;
        *g.like_tot.entry(name.to_string()).or_insert(0) += n;
        if g.like_tot.len() > 5000 {
            g.like_tot.shift_remove_index(0);
        }
        let st = !g.like_timer;
        g.like_timer = true;
        st
    };
    if start {
        let (s2, sh2) = (s.clone(), sh.clone());
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let msg = {
                let mut g = sh2.lock().unwrap();
                g.like_timer = false;
                let mut a: Vec<(String, i64)> = std::mem::take(&mut g.like_buf).into_iter().collect();
                if a.is_empty() {
                    return;
                }
                a.sort_by(|x, y| y.1.cmp(&x.1));
                let list: Vec<Value> = a.iter().take(8).map(|(nm, c)| json!([nm, c, g.like_tot.get(nm).copied().filter(|x| *x != 0).unwrap_or(*c)])).collect();
                json!({"p": "tiktok", "kind": "like", "name": a[0].0, "others": a.len() - 1, "n": a.iter().map(|x| x.1).sum::<i64>(), "list": list})
            };
            s2.push(msg);
        });
    }
}

fn first_img(u: &Value) -> String {
    for k in ["avatarThumb", "avatarMedium", "avatarLarge", "profilePicture"] {
        if let Some(i) = u.get(k).filter(|x| truthy(Some(x))) {
            let x = first_str(&[i.pointer("/urlList/0"), i.pointer("/urls/0"), i.get("url")]);
            if let Some(x) = x {
                return x;
            }
        }
    }
    String::new()
}
fn nm(u: Option<&Value>) -> String {
    u.and_then(|u| first_str(&[u.get("nickname"), u.get("displayId"), u.get("uniqueId")])).unwrap_or_else(|| "?".into())
}

/// keadaan per sambungan (sama dengan variabel di dalam attempt() JS)
struct Att {
    synced: bool,
    no_tot: bool,
    lnone: u32,
    rp_at: IndexMap<String, i64>,
    dead: bool,
    ended: bool,
}

fn set_lk(s: &S, sh: &Sh, a: &mut Att, n: Option<f64>, src: &str) -> bool {
    let Some(n) = n.filter(|n| *n > 0.0) else { return false };
    let mut g = sh.lock().unwrap();
    if !a.synced {
        a.synced = true;
        g.room_likes = g.room_likes.max(n);
        let v = g.room_likes;
        drop(g);
        s.note_log(&format!("likes: sumber={}, total di live={}", src, num(v)));
        s.set_likes("tiktok", Some(v));
        return true;
    }
    if n > g.room_likes {
        g.room_likes = n;
        let v = n;
        drop(g);
        s.set_likes("tiktok", Some(v));
    }
    true
}
fn take_likes(s: &S, sh: &Sh, a: &mut Att, r: &Value) -> bool {
    if let Some(n) = likes_of(r) {
        a.lnone = 0;
        return set_lk(s, sh, a, Some(n), "info room");
    }
    a.lnone += 1;
    if a.lnone == 3 {
        let d = if r.get("data").map(|x| x.is_object()).unwrap_or(false) { &r["data"] } else { r };
        let keys: Vec<String> = d.as_object().map(|m| m.keys().take(40).cloned().collect()).unwrap_or_default();
        let stats = d.get("stats").and_then(|x| x.as_object()).map(|m| format!(" | stats = {}", m.keys().take(40).cloned().collect::<Vec<_>>().join(","))).unwrap_or_default();
        s.note_log(&format!("likes: info room TikTok tidak memuat jumlah like; field data = {}{}", keys.join(","), stats));
    }
    false
}

/// satu pesan webcast yang sudah didekode -> aksi (port handler c.on(...) di connectors.js)
fn handle(s: &S, sh: &Sh, a: &mut Att, method: &str, d: &Value) {
    let user = d.get("user").filter(|x| x.is_object());
    match method {
        "WebcastChatMessage" => {
            let u = user.cloned().unwrap_or(json!({}));
            let admin = u.pointer("/userAttr/isAdmin").map(|x| truthy(Some(x))).unwrap_or(false);
            s.push(json!({"p": "tiktok", "name": first_str(&[u.get("nickname"), u.get("displayId"), u.get("uniqueId")]).unwrap_or_else(|| "?".into()), "avatar": first_img(&u),
                "mod": truthy(u.get("isModerator")) || truthy(u.get("isModeratorOfAnchor")) || admin, "text": vstr(d.get("content"))}));
        }
        "WebcastMemberMessage" => s.push(json!({"p": "tiktok", "kind": "join", "name": nm(user)})),
        "WebcastSocialMessage" => {
            let key = vstr(d.pointer("/common/displayText/key"));
            let rp = {
                let parts: Vec<String> = [d.get("displayType"), d.get("label"), d.get("action"), d.pointer("/common/displayText/key")].iter().filter_map(|x| x.and_then(|v| v.as_str()).map(|s| s.to_string())).collect();
                Regex::new(r"(?i)repost|re-?share").unwrap().is_match(&parts.join(" "))
            };
            let repost = |s: &S, a: &mut Att| {
                let n = nm(user);
                let t = now_ms();
                if t - a.rp_at.get(&n).copied().unwrap_or(0) < 3000 {
                    return;
                }
                a.rp_at.insert(n.clone(), t);
                s.push(json!({"p": "tiktok", "kind": "repost", "name": n}));
            };
            if key.contains("follow") {
                s.push(json!({"p": "tiktok", "kind": "follow", "name": nm(user)}));
            } else if key.contains("share") {
                if rp { repost(s, a) } else { s.push(json!({"p": "tiktok", "kind": "share", "name": nm(user)})) }
            } else if rp {
                repost(s, a);
            }
        }
        // WebcastSubNotifyMessage -> "subNotify": aplikasi mendengarkan 'subscribe' (tidak pernah terpancar), jadi sama seperti sebelumnya tidak ada aksi
        "WebcastGiftMessage" => {
            let gd = d.get("giftDetails").filter(|x| truthy(Some(x))).or_else(|| d.get("gift").filter(|x| truthy(Some(x)))).cloned().unwrap_or(json!({}));
            let ty = if !gd.get("giftType").map(|x| x.is_null()).unwrap_or(true) { gd.get("giftType") } else { d.get("giftType") };
            if ty.and_then(to_num) == Some(1.0) && !truthy(d.get("repeatEnd")) {
                return; // streak masih berjalan: tunggu event akhir
            }
            let n = num_or(d.get("repeatCount"), 1.0);
            let dia = num_or(if !gd.get("diamondCount").map(|x| x.is_null()).unwrap_or(true) { gd.get("diamondCount") } else { d.get("diamondCount") }, 0.0);
            let gi = [gd.get("giftImage"), gd.get("image"), d.get("giftImage")].into_iter().flatten().find(|x| truthy(Some(x))).cloned().unwrap_or(json!({}));
            let img = first_str(&[gd.get("giftPictureUrl"), d.get("giftPictureUrl"), gi.get("giftPictureUrl"), gi.pointer("/urlList/0"), gd.pointer("/icon/urlList/0")]).unwrap_or_default();
            let mut m = json!({"p": "tiktok", "kind": "gift", "name": nm(user), "gift": first_str(&[gd.get("giftName"), gd.get("name"), d.get("giftName")]).unwrap_or_else(|| "hadiah".into()), "n": num(n), "coins": num(dia * n)});
            if Regex::new(r"^https?://").unwrap().is_match(&img) {
                m["img"] = json!(img);
            }
            s.push(m);
        }
        "WebcastLikeMessage" => {
            let n = num_or(d.get("likeCount"), 1.0) as i64;
            s.stats_do(|st| st.like(n));
            like_add(s, sh, &nm(user), n);
            let tc = [d.get("totalLikeCount"), d.get("total"), d.get("totalLikes")].into_iter().filter_map(|x| x.and_then(num_of)).find(|x| *x > 0.0);
            if tc.is_none() && !a.no_tot {
                a.no_tot = true;
                let keys: Vec<String> = d.as_object().map(|m| m.keys().take(40).cloned().collect()).unwrap_or_default();
                s.note_log(&format!("likes: event like tanpa total; field = {}", keys.join(",")));
            }
            if let Some(tc) = tc {
                if !a.synced {
                    s.note_log(&format!("likes: sumber=event like (totalLikeCount), total di live={}", num(tc)));
                }
                a.synced = true;
                let up = {
                    let mut g = sh.lock().unwrap();
                    if tc > g.room_likes {
                        g.room_likes = tc;
                        true
                    } else {
                        false
                    }
                };
                if up {
                    s.set_likes("tiktok", Some(tc));
                }
            } else {
                let v = {
                    let mut g = sh.lock().unwrap();
                    g.room_likes += n as f64;
                    g.room_likes
                };
                s.set_likes("tiktok", Some(v));
            }
        }
        "WebcastRoomUserSeqMessage" => {
            // hanya penonton yang sedang menonton (viewerCount/total); popularity & totalUser kumulatif, sengaja tidak dipakai
            let v: Vec<f64> = [d.get("viewerCount"), d.get("total")].iter().filter_map(|x| x.filter(|v| !v.is_null()).and_then(to_num)).filter(|x| x.is_finite() && *x >= 0.0).collect();
            if let Some(n) = v.iter().find(|x| **x > 0.0) {
                s.set_viewers("tiktok", Some(*n as i64));
            } else if !v.is_empty() {
                s.set_viewers("tiktok", Some(0));
            }
        }
        "WebcastControlMessage" => {
            let act = d.get("action").and_then(|x| x.as_i64()).unwrap_or(0);
            if act == 3 || act == 4 {
                a.ended = true;
            }
        }
        _ => {}
    }
}

fn process_result(s: &S, sh: &Sh, a: &mut Att, r: &Value) {
    for m in r.get("messages").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let method = vstr(m.get("method"));
        if crate::tt_schema::schema(&method).is_none() {
            continue; // pesan lain tidak dipakai aplikasi
        }
        let payload = pb::b64_bytes(m.get("payload"));
        match pb::decode(&method, &payload) {
            Ok(d) => handle(s, sh, a, &method, &d),
            Err(_) => {} // gagal dekode satu pesan: dilewati (seperti pustaka)
        }
    }
}

fn gunzip(b: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut out = vec![];
    flate2::read::GzDecoder::new(b).read_to_end(&mut out).ok()?;
    Some(out)
}

// ---------------------------------------------------------------- siklus hidup
pub fn spawn(s: &S, my: u64, user: String) -> tokio::task::JoinHandle<()> {
    tokio::spawn(run(s.clone(), my, user))
}

async fn run(s: S, my: u64, user: String) {
    let sh: Sh = Arc::new(Mutex::new(Shared::default())); // like/total di-reset setiap startTT
    s.set_likes("tiktok", None);
    let mut fails: u32 = 0; // gagal beruntun: jeda coba lagi 15 -> 30 -> 60 dtk; reset saat tersambung
    loop {
        if cur_gen(&s, 1) != my {
            return;
        }
        let msg = attempt(&s, my, &user, &sh, &mut fails).await;
        if cur_gen(&s, 1) != my {
            return;
        }
        s.set_viewers("tiktok", None);
        let d = std::cmp::min(60_000u64, 15_000u64 * 2u64.pow(fails.min(2)));
        fails += 1;
        s.set_status("tiktok", &format!("{} - coba lagi {} detik", msg, ((d as f64) / 1000.0).round() as i64));
        tokio::time::sleep(Duration::from_millis(d)).await;
    }
}

async fn attempt(s: &S, my: u64, user: &str, sh: &Sh, fails: &mut u32) -> String {
    let user = user.replace("https://www.tiktok.com/", "").replace("/live", "").replacen('@', "", 1).trim().to_string();
    let c = Client::new();
    let mut a = Att { synced: false, no_tot: false, lnone: 0, rp_at: IndexMap::new(), dead: false, ended: false };
    s.set_status("tiktok", "menyambung...");
    // ---- connect()
    let room_id = match fetch_room_id(&c, &user).await {
        Ok(r) => r,
        Err(e) => return format!("gagal: {}", e),
    };
    c.set_param("room_id", &room_id);
    let info = match fetch_room_info(&c, &room_id).await {
        Ok(i) => i,
        Err(e) => return format!("gagal: {}", e),
    };
    if info.pointer("/data/status").and_then(|x| x.as_i64()) == Some(4) {
        return "gagal: The requested user isn't online :(".into();
    }
    let cursor0 = c.params.lock().unwrap().iter().find(|x| x.0 == "cursor").map(|x| x.1.clone()).unwrap_or_default();
    let signed = match fetch_signed(&c, &room_id, &cursor0).await {
        Ok(x) => x,
        Err(e) => return format!("gagal: {}", e),
    };
    let room_id = signed.room_id.clone().filter(|x| !x.is_empty()).unwrap_or(room_id);
    c.set_param("room_id", &room_id);
    process_result(s, sh, &mut a, &signed.result);
    let cursor = vstr(signed.result.get("cursor"));
    if cursor.is_empty() {
        return "gagal: [fetchSignedWebSocketFromEulerRoute] Missing cursor in initial fetch response.".into();
    }
    let internal_ext = vstr(signed.result.get("internalExt"));
    c.set_param("cursor", &cursor);
    c.set_param("internal_ext", &internal_ext);
    // ---- WebSocket
    let mut q: Vec<(String, String)> = vec![];
    let kv = |k: &str, v: &str| (k.to_string(), v.to_string());
    let ver = &UA[UA.find('/').unwrap() + 1..];
    for (k, v) in [
        ("version_code", "180800"), ("aid", "1988"), ("app_language", "en"), ("app_name", "tiktok_web"), ("browser_platform", "MacIntel"), ("browser_language", "en-DE"), ("browser_name", "Mozilla"),
        ("browser_version", ver), ("browser_online", "true"), ("cookie_enabled", "true"), ("tz_name", "Europe/Berlin"), ("device_platform", "web"), ("identity", "audience"), ("live_id", "12"),
        ("webcast_language", "en"), ("ws_direct", "0"), ("sup_ws_ds_opt", "1"), ("update_version_code", "2.0.0"), ("did_rule", "3"), ("screen_height", "1080"), ("screen_width", "1920"),
        ("heartbeat_duration", "0"), ("resp_content_type", "protobuf"), ("history_comment_count", "6"), ("client_enter", "1"),
    ] {
        q.push(kv(k, v));
    }
    q.push(kv("last_rtt", &format!("{}", rand::random::<f64>() * 100.0 + 100.0)));
    q.push(kv("User-Agent", UA));
    let mut wp = vec![kv("compress", "gzip"), kv("room_id", &room_id), kv("internal_ext", &internal_ext), kv("cursor", &cursor)];
    if let Some(m) = signed.result.get("routeParams").and_then(|x| x.as_object()) {
        for (k, v) in m {
            let v = vstr(Some(v));
            if !v.is_empty() {
                wp.push((k.clone(), v));
            }
        }
    }
    for (k, v) in wp {
        match q.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 = v,
            None => q.push((k, v)),
        }
    }
    let qs = {
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in &q {
            ser.append_pair(k, v);
        }
        ser.finish()
    };
    let push_server = test_base("CSL_TEST_TT_WS", &vstr(signed.result.get("pushServer")));
    let ws_url = format!("{}?{}&version_code=270000", push_server, qs);
    let mut req = match ws_url.into_client_request() {
        Ok(r) => r,
        Err(e) => return format!("gagal: {}", e),
    };
    {
        let h = req.headers_mut();
        h.insert("Cookie", c.cookie_string(true).parse().unwrap_or_else(|_| "".parse().unwrap()));
        h.insert("User-Agent", UA.parse().unwrap());
    }
    let mut ws = match tokio::time::timeout(Duration::from_secs(20), tokio_tungstenite::connect_async(req)).await {
        Err(_) => return "gagal: Timed out whilst connecting to WebSocket".into(),
        Ok(Err(e)) => return format!("gagal: {}", e),
        Ok(Ok((w, _))) => w,
    };
    // switchRooms: im_enter_room + heartbeat tiap 10 dtk
    let enter_id: String = {
        let mut b = rand::random::<u64>();
        b &= 0x7fff_ffff_ffff_ffff;
        if b == 0 { b = 1 }
        b.to_string()
    };
    if ws.send(Message::Binary(pb::push_frame("0", "im_enter_room", &pb::enter_room_payload(&room_id, &enter_id)))).await.is_err() {
        return "terputus".into();
    }
    // ---- tersambung
    *fails = 0;
    s.set_status("tiktok", "terhubung");
    if !a.synced {
        s.set_likes("tiktok", Some(sh.lock().unwrap().room_likes));
    }
    take_likes(s, sh, &mut a, &info);
    let mut seq: u64 = 1;
    let mut hb = tokio::time::interval(Duration::from_secs(10));
    hb.tick().await;
    let mut poll = tokio::time::interval(Duration::from_secs(45));
    poll.tick().await;
    let first_poll = tokio::time::sleep(Duration::from_secs(3));
    tokio::pin!(first_poll);
    let mut first_done = a.synced;
    let (ptx, mut prx) = tokio::sync::mpsc::unbounded_channel::<Result<Value, String>>();
    let mut poll_on = true;
    let mut lfail = 0u32;
    let c = Arc::new(c);
    let spawn_poll = |c: Arc<Client>, rid: String, ptx: tokio::sync::mpsc::UnboundedSender<Result<Value, String>>| {
        tokio::spawn(async move {
            let _ = ptx.send(fetch_room_info(&c, &rid).await);
        });
    };
    loop {
        if cur_gen(s, 1) != my {
            let _ = ws.close(None).await;
            return String::new();
        }
        tokio::select! {
            m = ws.next() => {
                let Some(m) = m else { a.dead = true; return "terputus".into() };
                let m = match m { Ok(m) => m, Err(_) => return "terputus".into() };
                let raw = match m { Message::Binary(b) => b, Message::Close(_) => return "terputus".into(), Message::Ping(p) => { let _ = ws.send(Message::Pong(p)).await; continue } _ => continue };
                let Ok(frame) = pb::decode("WebcastPushFrame", &raw) else { continue };
                if vstr(frame.get("payloadEncoding")) == "pb" {
                    let mut payload = pb::b64_bytes(frame.get("payload"));
                    if payload.len() > 2 && payload[0] == 31 && payload[1] == 139 && payload[2] == 8 {
                        if let Some(u) = gunzip(&payload) { payload = u; } else { continue }
                    }
                    if !payload.is_empty() {
                        if let Ok(res) = pb::decode("ProtoMessageFetchResult", &payload) {
                            if truthy(res.get("needAck")) && !vstr(res.get("internalExt")).is_empty() {
                                let ack = pb::push_frame(&vstr(frame.get("logId")), "ack", vstr(res.get("internalExt")).as_bytes());
                                let _ = ws.send(Message::Binary(ack)).await;
                            }
                            process_result(s, sh, &mut a, &res);
                            if a.ended { let _ = ws.close(None).await; return "terputus".into(); }
                        }
                    }
                }
            }
            _ = hb.tick() => {
                let _ = ws.send(Message::Binary(pb::push_frame("0", "hb", &pb::heartbeat_payload(&room_id, seq)))).await;
                seq += 1;
            }
            _ = poll.tick(), if poll_on => spawn_poll(c.clone(), room_id.clone(), ptx.clone()),
            _ = &mut first_poll, if !first_done => { first_done = true; if !a.synced && poll_on { spawn_poll(c.clone(), room_id.clone(), ptx.clone()); } }
            r = prx.recv() => {
                match r {
                    Some(Ok(v)) => { lfail = 0; take_likes(s, sh, &mut a, &v); }
                    Some(Err(e)) => { if lfail == 0 { s.note_log(&format!("likes: fetchRoomInfo gagal: {}", e.chars().take(200).collect::<String>())); } lfail += 1; if lfail >= 3 { poll_on = false; } }
                    None => {}
                }
            }
        }
    }
}

#[cfg(test)]
pub fn likes_of_for_test(r: &Value) -> Option<f64> {
    likes_of(r)
}
