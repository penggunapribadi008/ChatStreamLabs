// Bentuk isian username yang dikenali tiap platform (port dari ytTarget/ttTarget/twTarget/kkTarget di src/server.js).
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use regex::Regex;
use std::sync::OnceLock;

// encodeURIComponent
const URI_COMP: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'!').remove(b'~').remove(b'*').remove(b'\'').remove(b'(').remove(b')');
pub fn enc(s: &str) -> String {
    utf8_percent_encode(s, URI_COMP).to_string()
}
pub fn dec(s: &str) -> String {
    percent_decode_str(s).decode_utf8().map(|c| c.to_string()).unwrap_or_else(|_| s.to_string())
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct YtTarget {
    pub live_id: Option<String>,
    pub channel_id: Option<String>,
    pub handle: Option<String>,
    pub alt: Option<String>,
    pub legacy: Option<String>,
    pub name: Option<String>,
}

fn re(cell: &'static OnceLock<Regex>, p: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(p).unwrap())
}

/// isian YouTube: link video/live, @handle, link channel, ID channel (UC...), kata biasa (handle), nama tampilan (dicari lewat pencarian)
pub fn yt_target(s: &str) -> Option<YtTarget> {
    static A: OnceLock<Regex> = OnceLock::new();
    static B: OnceLock<Regex> = OnceLock::new();
    static C: OnceLock<Regex> = OnceLock::new();
    static D: OnceLock<Regex> = OnceLock::new();
    static E: OnceLock<Regex> = OnceLock::new();
    static F: OnceLock<Regex> = OnceLock::new();
    static G: OnceLock<Regex> = OnceLock::new();
    static H: OnceLock<Regex> = OnceLock::new();
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    // (?:[?&]v=|youtu\.be\/|\/live\/|\/shorts\/)([\w-]{11})(?![\w-])  -- Rust tidak punya lookahead: dicek manual
    let ra = re(&A, r"(?:[?&]v=|youtu\.be/|/live/|/shorts/)([A-Za-z0-9_-]{11})");
    let mut at = 0;
    while at <= s.len() {
        let Some(c) = ra.captures_at(s, at) else { break };
        let all = c.get(0).unwrap();
        let next = s[all.end()..].chars().next();
        if !next.map(|n| n.is_ascii_alphanumeric() || n == '_' || n == '-').unwrap_or(false) {
            return Some(YtTarget { live_id: Some(c[1].to_string()), ..Default::default() });
        }
        at = all.start() + 1;
        while at < s.len() && !s.is_char_boundary(at) {
            at += 1;
        }
    }
    if let Some(m) = re(&B, r"(?i)youtube\.com/channel/(UC[A-Za-z0-9_-]{22})").captures(s) {
        return Some(YtTarget { channel_id: Some(m[1].to_string()), ..Default::default() });
    }
    if let Some(m) = re(&C, r"(?i)youtube\.com/(@[^\s/?#]+)").captures(s) {
        return Some(YtTarget { handle: Some(dec(&m[1])), ..Default::default() });
    }
    if let Some(m) = re(&D, r"(?i)youtube\.com/c/([^\s/?#]+)").captures(s) {
        return Some(YtTarget { legacy: Some(format!("c/{}", dec(&m[1]))), ..Default::default() });
    }
    if let Some(m) = re(&E, r"(?i)youtube\.com/user/([^\s/?#]+)").captures(s) {
        return Some(YtTarget { legacy: Some(format!("user/{}", dec(&m[1]))), ..Default::default() });
    }
    if re(&F, r"^UC[A-Za-z0-9_-]{22}$").is_match(s) {
        return Some(YtTarget { channel_id: Some(s.to_string()), ..Default::default() });
    }
    if re(&G, r"^@[^\s/?#]{2,}$").is_match(s) {
        return Some(YtTarget { handle: Some(dec(s)), ..Default::default() });
    }
    if re(&H, r"^[A-Za-z0-9_.\-\u{00C0}-\u{FFFF}]{3,40}$").is_match(s) {
        return Some(YtTarget { handle: Some(format!("@{}", s)), alt: Some(s.to_string()), ..Default::default() });
    }
    if s.to_lowercase().starts_with("http://") || s.to_lowercase().starts_with("https://") {
        return None;
    }
    let n = s.chars().count();
    if (2..=100).contains(&n) {
        return Some(YtTarget { name: Some(s.to_string()), ..Default::default() });
    }
    None
}

pub fn tt_target(s: &str) -> Option<String> {
    static A: OnceLock<Regex> = OnceLock::new();
    static B: OnceLock<Regex> = OnceLock::new();
    let s = s.trim();
    re(&A, r"(?i)tiktok\.com/@([A-Za-z0-9_.]+)").captures(s).or_else(|| re(&B, r"^@?([A-Za-z0-9_.]+)$").captures(s)).map(|m| m[1].to_string())
}
pub fn tw_target(s: &str) -> Option<String> {
    static A: OnceLock<Regex> = OnceLock::new();
    static B: OnceLock<Regex> = OnceLock::new();
    let s = s.trim();
    re(&A, r"(?i)twitch\.tv/(?:(?:popout|moderator|embed|u)/)*([A-Za-z0-9_]{3,25})")
        .captures(s)
        .or_else(|| re(&B, r"^[@#]?([A-Za-z0-9_]{3,25})$").captures(s))
        .map(|m| m[1].to_lowercase())
}
/// slug Kick = nama pengguna huruf kecil dengan garis bawah diganti tanda hubung
pub fn kk_target(s: &str) -> Option<String> {
    static A: OnceLock<Regex> = OnceLock::new();
    static B: OnceLock<Regex> = OnceLock::new();
    let s = s.trim();
    re(&A, r"(?i)kick\.com/(?:popout/)?([A-Za-z0-9_\-]{3,25})")
        .captures(s)
        .or_else(|| re(&B, r"^@?([A-Za-z0-9_\-]{3,25})$").captures(s))
        .map(|m| m[1].to_lowercase().replace('_', "-"))
}
