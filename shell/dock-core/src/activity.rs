use crate::chat::{esc, logo_of, s_of, truthy};
use serde_json::{Map, Value};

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
    let img = m["img"].as_str().unwrap_or("");
    let scheme = img.split_once("://").map(|(s, _)| s).unwrap_or("");
    if kind == "gift" && (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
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
        if kind == "gift" {
            let value = if p == "tiktok" { number(&m["coins"]) } else if truthy(m.get("n")) { number(&m["n"]) } else { 1.0 };
            if settings.get(&format!("{pre}GiftMin")).is_some_and(|min| value < number(min)) { return None; }
        }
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
