// YouTube: pencarian live (port ytFind/ytLiveId/ytChannels dari src/connectors.js) + pembaca chat (pengganti pustaka `youtube-chat` 2.2.0)
// + jumlah penonton (ytWatching/ytViewsFrom dari src/server.js).
use crate::server::S;
use crate::targets::{dec, enc, YtTarget};
use crate::util::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::time::Duration;
use unicode_normalization::UnicodeNormalization;

/// Hanya untuk tes: CSL_TEST_YT mengganti https://www.youtube.com
pub fn yurl(u: &str) -> String {
    match std::env::var("CSL_TEST_YT") {
        Ok(b) if !b.is_empty() => u.replacen("https://www.youtube.com", b.trim_end_matches('/'), 1),
        _ => u.to_string(),
    }
}

pub const YUA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

/// semua permintaan ke www.youtube.com memakai header browser (UA, bahasa, cookie persetujuan)
fn yget(s: &S, url: &str) -> reqwest::RequestBuilder {
    s.http.get(yurl(url)).header("User-Agent", YUA).header("Accept-Language", "en-US,en;q=0.9").header("Cookie", "CONSENT=YES+1; SOCS=CAI").timeout(Duration::from_secs(15))
}

pub fn yt_live_id(h: &str) -> Option<String> {
    let a = Regex::new(r#"(?i)<link\s+rel=["']canonical["']\s+href=["']https://www\.youtube\.com/watch\?v=([A-Za-z0-9_-]{11})["']"#).unwrap();
    let b = Regex::new(r#"(?i)<meta\s+property=["']og:url["']\s+content=["']https://www\.youtube\.com/watch\?v=([A-Za-z0-9_-]{11})["']"#).unwrap();
    let c = Regex::new(r#""videoDetails":\{"videoId":"([A-Za-z0-9_-]{11})""#).unwrap();
    let m = a.captures(h).or_else(|| b.captures(h)).or_else(|| c.captures(h))?;
    let bad = Regex::new(r#"["']isReplay["']\s*:\s*true|["']isLiveNow["']\s*:\s*false|["']isUpcoming["']\s*:\s*true"#).unwrap();
    if bad.is_match(h) {
        return None;
    }
    Some(m[1].to_string())
}

pub struct Chan {
    pub id: String,
    pub title: String,
    pub handle: String,
}
pub fn yt_channels(h: &str) -> Vec<Chan> {
    let a = Regex::new(r"var ytInitialData\s*=\s*(\{[\s\S]+?\});\s*</script>").unwrap();
    let b = Regex::new(r#"ytInitialData["']?\]?\s*=\s*(\{[\s\S]+?\});\s*</script>"#).unwrap();
    let Some(m) = a.captures(h).or_else(|| b.captures(h)) else { return vec![] };
    let Ok(j) = serde_json::from_str::<Value>(&m[1]) else { return vec![] };
    let txt = |t: Option<&Value>| -> String {
        match t {
            None => String::new(),
            Some(t) => t.get("simpleText").and_then(|x| x.as_str()).map(|x| x.to_string()).unwrap_or_else(|| t.get("runs").and_then(|r| r.as_array()).map(|r| r.iter().map(|x| vstr(x.get("text"))).collect::<String>()).unwrap_or_default()),
        }
    };
    fn walk(o: &Value, d: u32, out: &mut Vec<Chan>, txt: &dyn Fn(Option<&Value>) -> String) {
        if d > 14 {
            return;
        }
        match o {
            Value::Object(m) => {
                if let Some(c) = m.get("channelRenderer") {
                    if truthy(c.get("channelId")) {
                        let handle = c.pointer("/navigationEndpoint/browseEndpoint/canonicalBaseUrl").map(|x| vstr(Some(x))).unwrap_or_default();
                        out.push(Chan { id: vstr(c.get("channelId")), title: txt(c.get("title")), handle });
                        return;
                    }
                }
                for (_, v) in m {
                    walk(v, d + 1, out, txt);
                }
            }
            Value::Array(a) => {
                for v in a {
                    walk(v, d + 1, out, txt);
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    walk(&j, 0, &mut out, &txt);
    out
}

fn y_norm(x: &str) -> String {
    x.nfkc().collect::<String>().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

pub struct YErr {
    pub err: String,
    pub soft: bool,
    pub hard: bool,
}
fn yerr(e: impl Into<String>) -> YErr {
    YErr { err: e.into(), soft: false, hard: false }
}
#[derive(Default)]
pub struct Memo {
    pub cid: Option<String>,
    pub noted: bool,
}

async fn yt_search_channel(s: &S, q: &str) -> Result<String, String> {
    let r = yget(s, &format!("https://www.youtube.com/results?search_query={}&sp=EgIQAg%253D%253D", enc(q))).send().await.map_err(|e| e.to_string())?;
    if r.status().as_u16() != 200 {
        return Err(format!("pencarian YouTube menjawab {}", r.status().as_u16()));
    }
    let h = r.text().await.map_err(|e| e.to_string())?;
    let list = yt_channels(&h);
    let n = y_norm(q);
    let hq = if n.starts_with('@') { n.clone() } else { format!("@{}", n.split_whitespace().collect::<String>()) };
    let hit: Vec<&Chan> = list.iter().filter(|c| y_norm(&c.title) == n || y_norm(&dec(c.handle.trim_start_matches('/'))) == hq).collect();
    if hit.len() == 1 {
        return Ok(hit[0].id.clone());
    }
    if hit.len() > 1 {
        return Err(format!("nama channel kembar ({} channel), pakai ID channel UC... dari URL", hit.len()));
    }
    Err(if !list.is_empty() {
        format!("channel tidak ketemu dengan nama persis \"{}\", pakai link atau ID channel (UC...)", q)
    } else {
        format!("channel tidak ketemu: \"{}\" (pencarian kosong), pakai link atau ID channel (UC...)", q)
    })
}

/// target: liveId | channelId | handle[,alt] | legacy | name. Hasil: ID video live, atau galat {err,soft,hard}.
pub async fn yt_find(s: &S, t: &YtTarget, memo: &mut Memo, note: &(dyn Fn(&str) + Send + Sync)) -> Result<String, YErr> {
    if let Some(id) = &t.live_id {
        return Ok(id.clone());
    }
    loop {
        let path = if let Some(c) = &memo.cid {
            format!("/channel/{}", c)
        } else if let Some(c) = &t.channel_id {
            format!("/channel/{}", c)
        } else if let Some(h) = &t.handle {
            format!("/@{}", enc(h.trim_start_matches('@')))
        } else if let Some(l) = &t.legacy {
            format!("/{}", l.split('/').map(enc).collect::<Vec<_>>().join("/"))
        } else {
            String::new()
        };
        if !path.is_empty() {
            let r = yget(s, &format!("https://www.youtube.com{}/live", path)).send().await.map_err(|e| yerr(format!("gagal: {}", e.to_string().lines().next().unwrap_or(""))))?;
            let st = r.status().as_u16();
            if st == 404 {
                if !(t.alt.is_some() || t.name.is_some()) || memo.cid.is_some() {
                    return Err(YErr { err: "channel tidak ketemu, cek username / link / ID channel".into(), soft: false, hard: true });
                }
                // jatuh ke pencarian nama di bawah
            } else if st >= 400 {
                return Err(yerr(format!("YouTube menjawab {}", st)));
            } else {
                let fin = r.url().to_string();
                let h = r.text().await.map_err(|e| yerr(format!("gagal: {}", e)))?;
                if fin.contains("consent.youtube.com") || Regex::new(r#"action=["']https://consent\.youtube\.com"#).unwrap().is_match(&h) {
                    return Err(yerr("YouTube minta persetujuan cookie dulu (coba buka youtube.com di browser)"));
                }
                if let Some(id) = yt_live_id(&h) {
                    return Ok(id);
                }
                if !memo.noted {
                    memo.noted = true;
                    note(&format!("youtube: halaman {}/live terbuka tapi tidak ada live ({} karakter)", path, h.chars().count()));
                }
                return Err(YErr { err: "belum live (offline)".into(), soft: true, hard: false });
            }
        }
        let q = t.name.clone().or_else(|| t.alt.clone()).unwrap_or_default();
        match yt_search_channel(s, &q).await {
            Err(e) => return Err(YErr { err: e, soft: false, hard: true }),
            Ok(id) => {
                note(&format!("youtube: nama \"{}\" -> channel {}", q, id));
                memo.cid = Some(id);
            }
        }
    }
}

// ---------------------------------------------------------------- pembaca chat (pengganti youtube-chat)
pub struct Opts {
    pub live_id: String,
    pub api_key: String,
    pub client_version: String,
    pub continuation: String,
}

pub async fn fetch_live_page(s: &S, live_id: &str) -> Result<Opts, String> {
    let r = yget(s, &format!("https://www.youtube.com/watch?v={}", live_id)).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("Request failed with status code {}", r.status().as_u16()));
    }
    let data = r.text().await.map_err(|e| e.to_string())?;
    let id = Regex::new(r#"<link rel="canonical" href="https://www\.youtube\.com/watch\?v=(.+?)">"#).unwrap().captures(&data).map(|m| m[1].to_string()).ok_or("Live Stream was not found")?;
    if Regex::new(r#"['"]isReplay['"]:\s*(true)"#).unwrap().is_match(&data) {
        return Err(format!("{} is finished live", id));
    }
    let key = Regex::new(r#"['"]INNERTUBE_API_KEY['"]:\s*['"](.+?)['"]"#).unwrap().captures(&data).map(|m| m[1].to_string()).ok_or("API Key was not found")?;
    let ver = Regex::new(r#"['"]clientVersion['"]:\s*['"]([\d.]+?)['"]"#).unwrap().captures(&data).map(|m| m[1].to_string()).ok_or("Client Version was not found")?;
    let cont = Regex::new(r#"['"]continuation['"]:\s*['"](.+?)['"]"#).unwrap().captures(&data).map(|m| m[1].to_string()).ok_or("Continuation was not found")?;
    Ok(Opts { live_id: id, api_key: key, client_version: ver, continuation: cont })
}

fn thumb(v: Option<&Value>, idx: usize) -> String {
    let a = v.and_then(|x| x.get("thumbnails")).and_then(|x| x.as_array());
    match a {
        Some(a) if !a.is_empty() => vstr(a.get(idx).or_else(|| a.last()).and_then(|t| t.get("url"))),
        _ => String::new(),
    }
}
fn color_hex(n: Option<&Value>) -> String {
    // warna ARGB (angka) -> "#rrggbb"
    match n.and_then(to_num) {
        Some(x) => format!("#{:06x}", (x as u64) & 0xFFFFFF),
        None => String::new(),
    }
}
/// satu aksi chat -> item chat (bentuk SAMA dengan ChatItem milik youtube-chat) atau None
pub fn parse_action(a: &Value) -> Option<Value> {
    let item = a.pointer("/addChatItemAction/item")?;
    let r = item.get("liveChatTextMessageRenderer").or_else(|| item.get("liveChatPaidMessageRenderer")).or_else(|| item.get("liveChatPaidStickerRenderer")).or_else(|| item.get("liveChatMembershipItemRenderer"))?;
    let mut message: Vec<Value> = vec![];
    if let Some(runs) = r.pointer("/message/runs").and_then(|x| x.as_array()) {
        for run in runs {
            if run.get("text").is_some() {
                message.push(run.clone());
            } else if let Some(em) = run.get("emoji") {
                let custom = truthy(em.get("isCustomEmoji"));
                let sc = em.pointer("/shortcuts/0").map(|x| vstr(Some(x))).unwrap_or_default();
                let th = em.pointer("/image/thumbnails/0/url").map(|x| vstr(Some(x))).unwrap_or_default();
                message.push(json!({"url": th, "alt": sc, "isCustomEmoji": custom, "emojiText": if custom { sc.clone() } else { vstr(em.get("emojiId")) }}));
            }
        }
    }
    let name = vstr(r.pointer("/authorName/simpleText"));
    let mut author = json!({"name": name, "thumbnail": {"url": thumb(r.get("authorPhoto"), 1), "alt": name}, "channelId": vstr(r.get("authorExternalChannelId"))});
    let (mut mem, mut owner, mut modr) = (false, false, false);
    if let Some(bs) = r.get("authorBadges").and_then(|x| x.as_array()) {
        for e in bs {
            let Some(b) = e.get("liveChatAuthorBadgeRenderer") else { continue };
            if b.get("customThumbnail").is_some() {
                author["badge"] = json!({"thumbnail": {"url": thumb(b.get("customThumbnail"), 1), "alt": vstr(b.get("tooltip"))}, "label": vstr(b.get("tooltip"))});
                mem = true;
            } else {
                match vstr(b.pointer("/icon/iconType")).as_str() {
                    "OWNER" => owner = true,
                    "MODERATOR" => modr = true,
                    _ => {}
                }
            }
        }
    }
    let mut ret = Map::new();
    ret.insert("author".into(), author);
    if let Some(id) = r.get("id") { ret.insert("messageId".into(), id.clone()); }
    ret.insert("message".into(), Value::Array(message));
    ret.insert("isMembership".into(), json!(mem));
    ret.insert("isOwner".into(), json!(owner));
    ret.insert("isModerator".into(), json!(modr));
    if r.get("sticker").is_some() {
        let col = color_hex(r.get("backgroundColor").or_else(|| r.get("moneyChipBackgroundColor")).or_else(|| r.get("bodyBackgroundColor")));
        ret.insert("superchat".into(), json!({"amount": vstr(r.pointer("/purchaseAmountText/simpleText")), "color": col,
            "sticker": {"url": thumb(r.get("sticker"), 0), "alt": vstr(r.pointer("/sticker/accessibility/accessibilityData/label"))}}));
    } else if r.get("purchaseAmountText").is_some() {
        ret.insert("superchat".into(), json!({"amount": vstr(r.pointer("/purchaseAmountText/simpleText")), "color": color_hex(r.get("bodyBackgroundColor"))}));
    }
    Some(Value::Object(ret))
}

/// satu putaran polling: daftar item chat + continuation berikutnya
pub async fn fetch_chat(s: &S, o: &Opts) -> Result<(Vec<Value>, String), String> {
    let url = format!("https://www.youtube.com/youtubei/v1/live_chat/get_live_chat?key={}", o.api_key);
    let r = s
        .http
        .post(yurl(&url))
        .header("User-Agent", YUA)
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Cookie", "CONSENT=YES+1; SOCS=CAI")
        .timeout(Duration::from_secs(15))
        .json(&json!({"context": {"client": {"clientVersion": o.client_version, "clientName": "WEB"}}, "continuation": o.continuation}))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("Request failed with status code {}", r.status().as_u16()));
    }
    let j: Value = r.json().await.map_err(|e| e.to_string())?;
    let lc = j.pointer("/continuationContents/liveChatContinuation").ok_or("Cannot read properties of undefined (reading 'liveChatContinuation')")?;
    let items: Vec<Value> = lc.get("actions").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(parse_action).collect()).unwrap_or_default();
    let c0 = lc.pointer("/continuations/0").ok_or("Cannot read properties of undefined (reading '0')")?;
    let cont = c0.pointer("/invalidationContinuationData/continuation").or_else(|| c0.pointer("/timedContinuationData/continuation")).map(|x| vstr(Some(x))).unwrap_or_default();
    Ok((items, cont))
}

// ---------------------------------------------------------------- bentuk pesan ChatStream dari item chat (port connectors.js startYT)
fn y_img(o: Option<&Value>) -> Option<String> {
    let o = o?;
    let mut u = first_str(&[o.get("url"), o.pointer("/thumbnail/url")]).unwrap_or_default();
    if u.starts_with("//") {
        u = format!("https:{}", u);
    }
    if u.starts_with("https://") { Some(u) } else { None }
}
fn y_msg(c: &Value) -> (String, Vec<Value>) {
    let mut t = String::new();
    let mut emo = vec![];
    if let Some(ms) = c.get("message").and_then(|x| x.as_array()) {
        for x in ms {
            let s = first_str(&[x.get("text"), x.get("emojiText"), x.get("alt")]).unwrap_or_default();
            let u = if truthy(x.get("isCustomEmoji")) { y_img(Some(x)) } else { None };
            let a = t.chars().count();
            t.push_str(&s);
            if let (Some(u), false) = (u, s.is_empty()) {
                emo.push(json!([a, a + s.chars().count(), u]));
            }
        }
    }
    (t, emo)
}
pub fn chat_to_msg(c: &Value) -> Value {
    let sc = c.get("superchat").filter(|x| truthy(Some(x)));
    let (text, emo) = y_msg(c);
    let is_mem = truthy(c.get("isMembership"));
    let no_text = !c.get("message").and_then(|m| m.as_array()).map(|m| m.iter().any(|x| !first_str(&[x.get("text"), x.get("emojiText"), x.get("alt")]).unwrap_or_default().trim().is_empty())).unwrap_or(false);
    let sticker = sc.and_then(|s| s.get("sticker")).filter(|x| truthy(Some(x)));
    let mut m = Map::new();
    m.insert("p".into(), json!("youtube"));
    m.insert("member".into(), json!(is_mem));
    m.insert("newMember".into(), json!(is_mem && sc.is_none() && no_text));
    m.insert("sticker".into(), json!(sticker.is_some()));
    put(&mut m, "stk", y_img(sticker));
    put(&mut m, "mbd", y_img(c.pointer("/author/badge/thumbnail")));
    if !emo.is_empty() {
        m.insert("emo".into(), Value::Array(emo));
    }
    if let Some(sc) = sc {
        let col = vstr(sc.get("color"));
        let ok = Regex::new(r"(?i)^#?[0-9a-f]{6}$").unwrap().is_match(&col);
        m.insert("sc".into(), json!({"amount": vstr(sc.get("amount")), "color": if ok { format!("#{}", col.replace('#', "")) } else { "#ffca28".to_string() }}));
    }
    m.insert("name".into(), c.pointer("/author/name").cloned().unwrap_or(Value::Null));
    m.insert("avatar".into(), json!(vstr(c.pointer("/author/thumbnail/url"))));
    m.insert("mod".into(), json!(truthy(c.get("isModerator"))));
    m.insert("owner".into(), json!(truthy(c.get("isOwner"))));
    m.insert("text".into(), json!(if !text.is_empty() { text } else if sticker.is_some() { "[Super Sticker]".to_string() } else { String::new() }));
    Value::Object(m)
}

// ---------------------------------------------------------------- penonton (server.js)
pub fn yt_views_from(j: &Value) -> Option<i64> {
    fn walk(o: &Value, r: &mut Option<i64>) {
        if r.is_some() {
            return;
        }
        match o {
            Value::Object(m) => {
                if let Some(v) = m.get("videoViewCountRenderer").and_then(|x| x.get("viewCount")).filter(|x| truthy(Some(x))) {
                    let tx = first_str(&[v.get("simpleText")]).unwrap_or_else(|| v.get("runs").and_then(|r| r.as_array()).map(|r| r.iter().map(|x| vstr(x.get("text"))).collect::<String>()).unwrap_or_default());
                    if Regex::new(r"(?i)^\s*(no one|tidak ada|belum ada)").unwrap().is_match(&tx) {
                        *r = Some(0);
                    } else {
                        let d: String = tx.chars().filter(|c| c.is_ascii_digit()).collect();
                        if !d.is_empty() {
                            *r = d.parse::<i64>().ok();
                        }
                    }
                    return;
                }
                for (_, v) in m {
                    walk(v, r);
                    if r.is_some() {
                        return;
                    }
                }
            }
            Value::Array(a) => {
                for v in a {
                    walk(v, r);
                    if r.is_some() {
                        return;
                    }
                }
            }
            _ => {}
        }
    }
    let mut r = None;
    walk(j, &mut r);
    r
}
pub async fn yt_watching(s: &S, id: &str) -> Option<i64> {
    let r = s
        .http
        .post(yurl("https://www.youtube.com/youtubei/v1/updated_metadata?prettyPrint=false"))
        .timeout(Duration::from_secs(8))
        .header("User-Agent", crate::conn::KUA)
        .json(&json!({"context": {"client": {"clientName": "WEB", "clientVersion": "2.20250101.00.00", "hl": "en", "gl": "US"}}, "videoId": id}))
        .send()
        .await
        .ok()?;
    let j: Value = r.json().await.ok()?;
    yt_views_from(&j)
}
