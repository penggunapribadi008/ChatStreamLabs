use crate::chat::{esc, logo_of, s_of, truthy};
use serde_json::{json, Map, Value};

fn field(m: &Value, key: &str, fallback: &str) -> String {
    if truthy(m.get(key)) { s_of(m.get(key)) } else { fallback.into() }
}

pub(crate) fn number(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).unwrap_or(0.0)
}

// fmt() di app.js mempertahankan string dan memformat angka dengan locale id-ID.
fn count(m: &Value, key: &str, fallback: &str) -> String {
    if !truthy(m.get(key)) || !m[key].is_number() { return field(m, key, fallback); }
    let raw = if let Some(n) = m[key].as_u64() { n.to_string() }
        else if let Some(n) = m[key].as_i64() { n.to_string() }
        else { format!("{:.3}", (number(&m[key]) * 1000.0).round() / 1000.0)
            .trim_end_matches('0').trim_end_matches('.').to_string() };
    let (whole, frac) = raw.split_once('.').unwrap_or((&raw, ""));
    let digits = whole.trim_start_matches('-');
    let mut out = String::from(if whole.starts_with('-') { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 { out.push('.'); }
        out.push(c);
    }
    if !frac.is_empty() { out.push(','); out.push_str(frac); }
    out
}

fn description(m: &Value, platform: &str, kind: &str) -> String {
    let n = number(&m["n"]);
    let months = field(m, "months", "");
    let plan = match field(m, "plan", "").as_str() {
        "Prime" => " (Prime)", "1000" => " (Tier 1)", "2000" => " (Tier 2)", "3000" => " (Tier 3)", _ => "",
    };
    let text = field(m, "text", "");
    let quote = if text.is_empty() { String::new() } else { format!(": “{text}”") };
    match (platform, kind) {
        ("twitch", "sub") if number(&m["months"]) > 1.0 => format!(" resub{plan} · {months} bulan{quote}"),
        ("twitch", "sub") => format!(" berlangganan{plan}{quote}"),
        ("twitch", "gift") if n > 1.0 => format!(" membagikan {} gift sub{plan}", count(m, "n", "1")),
        ("twitch", "gift") => format!(" memberi gift sub ke {}{plan}", field(m, "to", "seseorang")),
        ("kick", "raid") if !truthy(m.get("n")) => " me-raid channel ini".into(),
        ("twitch" | "kick", "raid") => format!(" me-raid dengan {} penonton", count(m, "n", "0")),
        ("twitch", "announce") => format!(": {text}"),
        ("twitch", "first") => " chat untuk pertama kalinya".into(),
        ("kick", "sub") if number(&m["months"]) > 1.0 => format!(" berlangganan · {months} bulan"),
        ("kick", "gift") => format!(" membagikan {} gift sub", count(m, "n", "1")),
        ("kick", "reward") => format!(" menukar “{}”{quote}", field(m, "title", "hadiah")),
        (_, "gift") => {
            let mut line = format!(" mengirim {}", field(m, "gift", "hadiah"));
            if n > 1.0 { line.push_str(&format!(" ×{}", field(m, "n", ""))); }
            if truthy(m.get("coins")) { line.push_str(&format!(" ({} koin)", count(m, "coins", "0"))); }
            line
        }
        (_, "join") => " bergabung".into(),
        (_, "like") => format!(" menyukai live ×{}", count(m, "n", "1")),
        (_, "follow") => " mulai mengikuti".into(),
        (_, "share") => " membagikan live".into(),
        (_, "repost") => " memposting ulang live".into(),
        (_, "sub") => " berlangganan".into(),
        _ => String::new(),
    }
}

fn icon(m: &Value, kind: &str) -> String {
    if let Some(img) = gift_url(m, kind) {
        return format!(r#"<img alt="" referrerpolicy="no-referrer" src="{}">"#, esc(img));
    }
    match kind {
        "join" => "👋", "like" => "❤️", "gift" => "🎁", "follow" => "➕", "repost" => "🔁", "sub" => "⭐", "raid" => "🚀",
        "announce" => "📢", "first" => "👋", "reward" => "🏆",
        "share" => r#"<svg class="pln" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M22 2 11 13"/><path d="M22 2 15 22l-4-9-9-4z"/></svg>"#,
        _ => "•",
    }.into()
}

/// Kartu yang masuk daftar pesan saat riwayat Dock diputar ulang.
pub fn history_card(m: &Value, settings: &Map<String, Value>) -> Option<String> {
    let p = m["p"].as_str()?;
    let kind = m["kind"].as_str()?;
    let pre = match p {
        "youtube" if kind == "gift" && settings.get("ytGift") == Some(&Value::Bool(true)) => "tt",
        "tiktok" if !matches!(kind, "join" | "like") => "tt",
        "twitch" => "tw", "kick" => "kk", _ => return None,
    };
    let mut chars = kind.chars();
    let key = format!("{pre}{}{}", chars.next()?.to_ascii_uppercase(), chars.as_str());
    if p != "youtube" {
        if pre != "tt" && !truthy(settings.get(&format!("{pre}Act"))) { return None; }
        if !truthy(settings.get(&key)) { return None; }
        if kind == "gift" && below_minimum(m, settings, pre) { return None; }
    }
    Some(render(m, settings, p, kind, pre, &key))
}

pub(crate) fn notification_card(m: &Value, settings: &Map<String, Value>, kind: &str, key: &str) -> String {
    render(m, settings, "tiktok", kind, "tt", key)
}

fn render(m: &Value, settings: &Map<String, Value>, p: &str, kind: &str, pre: &str, key: &str) -> String {
    let get = |suffix: &str| settings.get(&format!("{key}{suffix}"));
    let color = s_of(get("Fc"));
    let mut style = format!("color:{};", esc(&color));
    if truthy(get("Bg")) {
        let hex = s_of(get("BgC"));
        let rgb = u32::from_str_radix(hex.strip_prefix('#').unwrap_or(""), 16).unwrap_or(0);
        let alpha = get("BgOp").map(number).unwrap_or(0.0) / 100.0;
        style.push_str(&format!("background:rgba({},{},{},{alpha});", rgb >> 16 & 255, rgb >> 8 & 255, rgb & 255));
    }
    let sample = if truthy(m.get("sample")) { " sample" } else { "" };
    let class = if p == "youtube" { "yt" } else { pre };
    format!(r#"<div class="cs-act cs-{class} cs-{}{sample}" data-platform="{p}" style="{style}"><img class="lg" src="{}" alt=""><span class="ai">{}</span><span class="at"><b>{}</b><span>{}</span></span></div>"#,
        esc(kind), logo_of(p), icon(m, kind), esc(&field(m, "name", "?")), esc(&description(m, p, kind)))
}

fn below_minimum(m: &Value, s: &Map<String, Value>, pre: &str) -> bool {
    let value = if pre == "tt" {
        number(&m["coins"])
    } else if truthy(m.get("n")) {
        number(&m["n"])
    } else { 1.0 };
    s.get(&format!("{pre}GiftMin")).is_some_and(|min| value < number(min))
}

fn gift_url<'a>(m: &'a Value, kind: &str) -> Option<&'a str> {
    let url = m["img"].as_str()?;
    let (scheme, _) = url.split_once("://")?;
    (kind == "gift" && (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))).then_some(url)
}

/// Urutan sumber untuk pemuat gambar Dock. Setelah percobaan terakhir tampilkan ikon 🎁.
fn image_sources(url: &str) -> Vec<String> {
    use std::sync::OnceLock;
    static EXT: OnceLock<regex::Regex> = OnceLock::new();
    let ext = EXT.get_or_init(|| regex::Regex::new(r"(?i)\.(image|heic|heif|webp|png|jpe?g)(?:\?|$)").unwrap());
    let mut sources = vec![url.to_owned()];
    if let Some(m) = ext.captures(url).and_then(|captures| captures.get(1)) {
        for alt in ["webp", "png"] {
            if !m.as_str().eq_ignore_ascii_case(alt) {
                let mut next = url.to_owned();
                next.replace_range(m.range(), alt);
                sources.push(next);
            }
        }
    }
    sources
}

pub struct DockPost {
    pub path: &'static str,
    pub body: Value,
}

fn gift_post(m: &Value, s: &Map<String, Value>, now_ms: i64, preview: bool, replay: bool) -> Option<DockPost> {
    if preview || m["kind"] != "gift" { return None; }
    match m["p"].as_str()? {
        "youtube" if !replay && s.get("ytGiftAl") != Some(&Value::Bool(false)) => {}
        "tiktok" => {
            if s.get("ttGiftAl") != Some(&Value::Bool(true)) {
                let setting = s.get("ttGiftAl").map(|v| v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string())).unwrap_or_else(|| "undefined".into());
                return (!replay).then(|| DockPost { path: "/log", body: json!({"msg":format!("alert: hadiah TikTok masuk tapi alert tidak dikirim (ttGiftAl={setting})")}) });
            }
            if below_minimum(m, s, "tt") { return None; }
        }
        _ => return None,
    }
    let age = now_ms as f64 - number(&m["t"]);
    if age > 8000.0 {
        return Some(DockPost { path: "/log", body: json!({"msg":format!("alert: dock membuang alert karena sudah lewat 8 dtk ({} dtk)", (age / 1000.0).round())}) });
    }
    let mut payload = Map::new();
    for key in ["kind", "name", "gift", "n", "coins", "others", "img", "t"] {
        if let Some(v) = m.get(key) { payload.insert(key.into(), v.clone()); }
    }
    for (key, setting) in [("dur","ttGiftAlDur"),("max","ttGiftAlMax"),("size","ttGiftAlSz"),("order","ttGiftAlOrder")] {
        if let Some(v) = s.get(setting) { payload.insert(key.into(), v.clone()); }
    }
    Some(DockPost { path: "/galert", body: json!({"m":payload}) })
}

pub struct ActivityCard {
    pub html: String,
    pub image_sources: Vec<String>,
    pub fade_at_ms: Option<i64>,
}

impl ActivityCard {
    pub fn remove_at_ms(&self) -> Option<i64> { self.fade_at_ms.map(|t| t.saturating_add(450)) }
}

pub struct DockActivity {
    pub card: Option<ActivityCard>,
    pub post: Option<DockPost>,
}

/// Hasil addAct untuk renderer Dock. Join dan like TikTok memiliki wadah Notifications tersendiri.
pub fn dock_activity(m: &Value, s: &Map<String, Value>, now_ms: i64, preview: bool, replay: bool) -> DockActivity {
    let card = history_card(m, s).map(|html| {
        let fade = s.get("fade").map(number).unwrap_or(0.0);
        let fade_at_ms = (fade > 0.0 && !preview && !replay && !truthy(m.get("sample")))
            .then(|| now_ms.saturating_add((fade * 1000.0) as i64));
        let image_sources = gift_url(m, m["kind"].as_str().unwrap_or("")).map(image_sources).unwrap_or_default();
        ActivityCard { html, image_sources, fade_at_ms }
    });
    DockActivity { card, post: gift_post(m, s, now_ms, preview, replay) }
}

#[cfg(test)]
mod gift_tests {
    use super::*;
    use crate::defaults::cur_dock;

    #[test]
    fn alerts_and_cards_can_be_enabled_independently() {
        let gift = json!({"p":"tiktok","kind":"gift","coins":5,"t":2000});
        let alert_only = cur_dock(&json!({"ttGift":false,"ttGiftAl":true,"ttGiftMin":5}));
        let out = dock_activity(&gift, &alert_only, 10000, false, false);
        assert!(out.card.is_none());
        assert_eq!(out.post.unwrap().path, "/galert");
        assert_eq!(dock_activity(&gift, &alert_only, 10001, false, false).post.unwrap().path, "/log");
        let card_only = cur_dock(&json!({"ttGift":true,"ttGiftAl":false,"fade":1.5}));
        let card = dock_activity(&gift, &card_only, 10000, false, false).card.unwrap();
        assert_eq!(card.fade_at_ms, Some(11500));
        assert_eq!(card.remove_at_ms(), Some(11950));
    }

    #[test]
    fn image_fallback_preserves_query_and_skips_duplicate_formats() {
        assert_eq!(image_sources("https://img/a.WeBp?q=1"), ["https://img/a.WeBp?q=1","https://img/a.png?q=1"]);
        assert_eq!(image_sources("https://img/a"), ["https://img/a"]);
    }
}
