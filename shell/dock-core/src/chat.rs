//! Pesan chat Dock: port `FLAGS`, `badgesOf`, `fillText`, `buildStd`, `styleMsg`, `mbdPut`, `scColor`, `hhmm` dan penyaring di `add()` (app.js baris 154-272, 374-390).
//! Keluaran = HTML satu elemen pesan. Kesamaan dengan app.js dibuktikan tests/dock-parity.js (DOM asli dibandingkan setelah dikanonkan).
use regex::Regex;
use serde_json::{Map, Value};

pub(crate) fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|x| x != 0.0 && !x.is_nan()).unwrap_or(true),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
pub(crate) fn s_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}
pub(crate) fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\u{a0}' => o.push_str("&nbsp;"),
            c => o.push(c),
        }
    }
    o
}
fn https(u: &str) -> bool {
    u.starts_with("https://")
}

pub fn pf_of(p: &str) -> &'static str {
    match p {
        "youtube" => "y",
        "tiktok" => "t",
        "twitch" => "w",
        "kick" => "k",
        _ => "t",
    }
}
fn pc(pf: &str) -> &'static str {
    match pf {
        "y" => "yt",
        "t" => "tt",
        "w" => "tw",
        _ => "kk",
    }
}
fn pn(pf: &str) -> &'static str {
    match pf {
        "y" => "youtube",
        "t" => "tiktok",
        "w" => "twitch",
        _ => "kick",
    }
}
pub fn logo_of(p: &str) -> &'static str {
    match p {
        "youtube" => "/yt.png",
        "twitch" => "/tw.png",
        "kick" => "/kick.png",
        _ => "/tt.png",
    }
}
fn sck(p: &str) -> &'static str {
    match p {
        "twitch" => "twBits",
        "kick" => "kkKicks",
        _ => "ytSc",
    }
}
fn memk(p: &str) -> &'static str {
    match p {
        "twitch" => "twMem",
        "kick" => "kkMem",
        _ => "ytMem",
    }
}
fn vipk(p: &str) -> Option<&'static str> {
    match p {
        "twitch" => Some("twVipBadge"),
        "kick" => Some("kkVipBadge"),
        _ => None,
    }
}

pub fn flags(m: &Value) -> String {
    let mut s = String::new();
    for (k, c) in [("bot", " isbot"), ("mod", " ismod"), ("owner", " isown"), ("vip", " isvip"), ("me", " isme"), ("sample", " sample"), ("sc", " sc"), ("member", " ismem")] {
        if truthy(m.get(k)) {
            s.push_str(c);
        }
    }
    s
}
fn badges_of(m: &Value) -> String {
    let mut s = String::new();
    for (k, c, t) in [("bot", "bot", "BOT"), ("mod", "mod", "MOD"), ("owner", "own", "OWNER"), ("vip", "vip", "VIP"), ("member", "mem", "MEMBER")] {
        if truthy(m.get(k)) {
            s.push_str(&format!("<span class=\"bd {}\">{}</span>", c, t));
        }
    }
    s
}
pub fn sc_color(m: &Value) -> String {
    let re = Regex::new(r"(?i)^#[0-9a-f]{6}$").unwrap();
    match m.get("sc").and_then(|s| s.get("color")) {
        Some(Value::String(c)) if re.is_match(c) => c.clone(),
        _ => "#ffca28".into(),
    }
}
/// hhmm(t) JS memakai zona waktu setempat; `offset_min` = selisih menit dari UTC (WIB = 420)
pub fn hhmm(t: i64, offset_min: i64) -> String {
    let m = (t.div_euclid(1000) + offset_min * 60).rem_euclid(86400);
    format!("{:02}:{:02}", m / 3600, (m % 3600) / 60)
}

/// isi teks chat: emote [[mulai,akhir,url],...] dalam hitungan karakter; Super Sticker YouTube = gambar
fn fill_text(m: &Value) -> String {
    let t = s_of(m.get("text"));
    let stk = s_of(m.get("stk"));
    if !stk.is_empty() && https(&stk) {
        let alt = if t.is_empty() { "[Super Sticker]".to_string() } else { t.clone() };
        let mut o = format!("<img class=\"cs-stk\" alt=\"{}\" referrerpolicy=\"no-referrer\" src=\"{}\">", esc(&alt), esc(&stk));
        if !t.is_empty() && t != "[Super Sticker]" {
            o.push_str(&esc(&format!(" {}", t)));
        }
        return o;
    }
    let emo = match m.get("emo").and_then(|e| e.as_array()) {
        Some(e) if !e.is_empty() => e,
        _ => return esc(&t),
    };
    let cp: Vec<char> = t.chars().collect();
    let mut pos = 0usize;
    let mut o = String::new();
    for e in emo {
        let a = e.get(0).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
        let b = e.get(1).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
        let u = s_of(e.get(2));
        if a.is_nan() || b.is_nan() || a < pos as f64 || b > cp.len() as f64 || !https(&u) {
            continue;
        }
        let (a, b) = (a as usize, b as usize);
        if a > pos {
            o.push_str(&esc(&cp[pos..a].iter().collect::<String>()));
        }
        let alt: String = if a <= b { cp[a..b].iter().collect() } else { String::new() };
        o.push_str(&format!("<img class=\"cs-emo\" alt=\"{}\" referrerpolicy=\"no-referrer\" src=\"{}\">", esc(&alt), esc(&u)));
        pos = b;
    }
    if pos < cp.len() {
        o.push_str(&esc(&cp[pos..].iter().collect::<String>()));
    }
    o
}

fn get<'a>(s: &'a Map<String, Value>, k: &str) -> Option<&'a Value> {
    s.get(k)
}
fn sstr(s: &Map<String, Value>, k: &str) -> String {
    s_of(s.get(k))
}
fn sbool(s: &Map<String, Value>, k: &str) -> bool {
    truthy(s.get(k))
}
fn num(v: Option<&Value>, d: f64) -> f64 {
    v.and_then(|x| x.as_f64()).unwrap_or(d)
}

/// Apakah pesan ditampilkan? (penyaring di add(): sticker / chat berbayar dimatikan di pengaturan)
pub fn visible(m: &Value, s: &Map<String, Value>) -> bool {
    if truthy(m.get("sticker")) {
        return sbool(s, "ytSticker");
    }
    if truthy(m.get("sc")) {
        let p = s_of(m.get("p"));
        return sbool(s, sck(&p));
    }
    true
}

/// satu pesan chat Dock (struktur standar) sebagai HTML. `s` = cur('dock').
pub fn build_chat(m: &Value, s: &Map<String, Value>, offset_min: i64) -> String {
    let p = s_of(m.get("p"));
    let pf = pf_of(&p);
    let src = logo_of(&p);
    let pre = sck(&p);
    let mk = memk(&p);
    let mut classes = format!("m msg {} {}{}", pf, pc(pf), flags(m));
    let mut style: Vec<(String, String)> = vec![];
    // ---- buildStd
    let name = s_of(m.get("name"));
    let nm = name.replace(' ', "\u{a0}");
    let t = num(m.get("t"), 0.0) as i64;
    let mut amt = String::new();
    if let Some(sc) = m.get("sc").filter(|x| truthy(Some(x))) {
        style.push(("--sc".into(), sc_color(m)));
        amt = esc(&s_of(sc.get("amount")));
    }
    let avatar = s_of(m.get("avatar"));
    let (av_style, av_text) = if !avatar.is_empty() {
        (Some(format!("background-image:url(\"{}\")", avatar.replace('"', ""))), String::new())
    } else {
        let first = if name.is_empty() { "?".to_string() } else { name.chars().next().unwrap().to_uppercase().collect::<String>() };
        (None, esc(&first))
    };
    // ---- styleMsg (ikut menambah kelas dan variabel CSS)
    if truthy(m.get("sc")) {
        if sstr(s, &format!("{}Bg", pre)) == "none" {
            classes.push_str(" sc-nobg");
        }
        if sstr(s, &format!("{}Bg", pre)) == "custom" {
            style.retain(|x| x.0 != "--sc");
            style.push(("--sc".into(), sstr(s, &format!("{}BgC", pre))));
        }
        let op = num(get(s, &format!("{}BgOp", pre)), f64::NAN);
        style.push(("--sco".into(), format!("{}%", fmtn(op))));
        style.push(("--sco2".into(), format!("{}%", fmtn((op * 0.21 + 0.5).floor()))));
        if sbool(s, &format!("{}FcOn", pre)) {
            classes.push_str(" hasfc");
            style.push(("--scf".into(), sstr(s, &format!("{}Fc", pre))));
            style.push(("color".into(), sstr(s, &format!("{}Fc", pre))));
        }
        if !sbool(s, &format!("{}Amt", pre)) {
            classes.push_str(" noamt");
        }
    }
    if truthy(m.get("member")) && sbool(s, &format!("{}NameOn", mk)) {
        classes.push_str(" hasmc");
        style.push(("--mc".into(), sstr(s, &format!("{}C", mk))));
    }
    if truthy(m.get("member")) && !sbool(s, &format!("{}Badge", mk)) {
        classes.push_str(" nomem1");
    }
    if truthy(m.get("vip")) {
        if let Some(vk) = vipk(&p) {
            if !sbool(s, vk) {
                classes.push_str(" novip1");
            }
        }
    }
    if p == "youtube" && truthy(m.get("mod")) {
        classes.push_str(" ytmod");
        let mc = if truthy(s.get("ytModC")) { sstr(s, "ytModC") } else { "#5e84f1".into() };
        style.push(("--mdc".into(), mc));
        if !matches!(s.get("ytModNameOn"), Some(Value::Bool(false))) {
            classes.push_str(" hasmdc");
        }
        if matches!(s.get("ytModBadge"), Some(Value::Bool(false))) {
            classes.push_str(" nomod1");
        }
    }
    if truthy(m.get("hl")) && sbool(s, "twHl") {
        classes.push_str(" ishl");
    }
    // emblem member YouTube (mbdPut): sebelum nama, hanya kalau lencana member menyala
    let mut mbd = String::new();
    let mbd_src = s_of(m.get("mbd"));
    if truthy(m.get("member")) && sbool(s, &format!("{}Badge", mk)) && !mbd_src.is_empty() && https(&mbd_src) {
        mbd = format!("<img class=\"cs-mbd\" alt=\"\" referrerpolicy=\"no-referrer\" src=\"{}\">", esc(&mbd_src));
    }
    let style_attr = if style.is_empty() { String::new() } else { format!(" style=\"{}\"", esc(&style.iter().map(|(k, v)| format!("{}:{}", k, v)).collect::<Vec<_>>().join(";"))) };
    let av_attr = av_style.map(|x| format!(" style=\"{}\"", esc(&x))).unwrap_or_default();
    format!(
        "<div class=\"{cls}\" data-platform=\"{plat}\"{st}><span class=\"pl logo\"><img src=\"{src}\" alt=\"\"></span><div class=\"av avatar\"{avs}>{avt}</div><div class=\"body\"><div class=\"hd head\"><span class=\"tag\"><img class=\"pi\" src=\"{src}\" alt=\"\">{mbd}<b class=\"nm name\">{nm}</b></span><span class=\"tm time\">{tm}</span><span class=\"amt\">{amt}</span>{bd}</div><div class=\"tx text message\"><span>{tx}</span></div></div></div>",
        cls = esc(&classes),
        plat = pn(pf),
        st = style_attr,
        src = src,
        avs = av_attr,
        avt = av_text,
        mbd = mbd,
        nm = esc(&nm),
        tm = hhmm(t, offset_min),
        amt = amt,
        bd = badges_of(m),
        tx = fill_text(m)
    )
}
fn fmtn(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.fract() == 0.0 {
        format!("{}", x as i64)
    } else {
        format!("{}", x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn jam_menit_mengikuti_selisih_zona() {
        // 2026-12-08 03:05 UTC = 10:05 WIB
        assert_eq!(hhmm(1796699100000, 420), "10:05");
        assert_eq!(hhmm(1796699100000, 0), "03:05");
        assert_eq!(hhmm(1796699100000, -300), "22:05"); // hari sebelumnya, tetap 2 digit
    }
    #[test]
    fn bendera_dan_penyaring() {
        assert_eq!(flags(&json!({"mod": true, "sc": {"amount": "x"}, "member": true})), " ismod sc ismem");
        let s = crate::defaults::cur_dock(&json!({"ytSticker": false, "twBits": false}));
        assert!(!visible(&json!({"p": "youtube", "sticker": true}), &s));
        assert!(!visible(&json!({"p": "twitch", "sc": {"amount": "1 bits"}}), &s));
        assert!(visible(&json!({"p": "kick", "sc": {"amount": "1 Kicks"}}), &s));
        assert!(visible(&json!({"p": "youtube", "text": "biasa"}), &s));
    }
    #[test]
    fn teks_dan_emote_dihindarkan_dari_html() {
        let s = crate::defaults::cur_dock(&json!({}));
        let h = build_chat(&json!({"p": "tiktok", "name": "a b", "text": "<b>x</b> & \"y\"", "t": 0}), &s, 0);
        assert!(h.contains("&lt;b&gt;x&lt;/b&gt; &amp; &quot;y&quot;"));
        assert!(h.contains("a&nbsp;b")); // spasi pada nama non-breaking
        let e = build_chat(&json!({"p": "tiktok", "name": "n", "text": "hai 😀!", "emo": [[4, 5, "https://x/e.png"], [0, 1, "http://tidak-aman/e.png"]], "t": 0}), &s, 0);
        assert!(e.contains("<img class=\"cs-emo\" alt=\"😀\"") && !e.contains("tidak-aman"));
    }
    #[test]
    fn bawaan_dock_sesuai_app_js() {
        let d = crate::defaults::def_dock();
        assert_eq!(d["max"], 50);
        assert_eq!(d["avatar"], false);
        assert_eq!(d["ytScBgOp"], 38);
        assert_eq!(d["ttJoin"], true); // aktivitas 'd' (hanya dock) menyala di dock
        assert_eq!(d["ttLike"], false);
        assert_eq!(d["twFirst"], true);
        assert_eq!(d["kkRewardFc"], "#ffffff");
    }
}
