// Pengurai pesan Twitch (IRC) dan Kick (Pusher) menjadi pesan ChatStream. Port dari src/platforms.js: MURNI (tanpa jaringan).
use crate::util::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

fn unesc(v: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.peek().copied() {
                Some(n) if !matches!(n, '\n' | '\r' | '\u{2028}' | '\u{2029}') => {
                    it.next();
                    out.push(match n {
                        's' => ' ',
                        ':' => ';',
                        'r' => '\r',
                        'n' => '\n',
                        '\\' => '\\',
                        o => o,
                    });
                }
                _ => out.push(c),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Debug, Default, Clone)]
pub struct Irc {
    pub tags: HashMap<String, String>,
    pub prefix: String,
    pub cmd: String,
    pub params: Vec<String>,
    pub trailing: String,
}

pub fn parse_irc(line: &str) -> Option<Irc> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.is_empty() {
        return None;
    }
    let mut o = Irc::default();
    let mut i = 0usize;
    if line.starts_with('@') {
        let e = line.find(' ').unwrap_or(line.len());
        for t in line[1..e].split(';') {
            match t.find('=') {
                None => {
                    o.tags.insert(t.to_string(), String::new());
                }
                Some(k) => {
                    o.tags.insert(t[..k].to_string(), unesc(&t[k + 1..]));
                }
            }
        }
        i = (e + 1).min(line.len());
    }
    if line[i..].starts_with(':') {
        let e = line[i..].find(' ').map(|x| x + i).unwrap_or(line.len());
        o.prefix = line[i + 1..e].to_string();
        i = (e + 1).min(line.len());
    }
    let rest = &line[i..];
    let t = rest.find(" :");
    let head = match t {
        None => rest,
        Some(t) => &rest[..t],
    };
    if let Some(t) = t {
        o.trailing = rest[t + 2..].to_string();
    }
    let mut p = head.split(' ').filter(|s| !s.is_empty()).map(|s| s.to_string());
    o.cmd = p.next().unwrap_or_default();
    o.params = p.collect();
    Some(o)
}

pub fn bit_color(n: i64) -> &'static str {
    if n >= 10000 {
        "#f43021"
    } else if n >= 5000 {
        "#0099fe"
    } else if n >= 1000 {
        "#1db2a5"
    } else if n >= 100 {
        "#9c3ee8"
    } else {
        "#979797"
    }
}
fn tw_emote(id: &str) -> String {
    format!("https://static-cdn.jtvnw.net/emoticons/v2/{}/default/dark/2.0", id)
}

/// (mulai, akhir, url) dalam hitungan code point
pub type Emo = (usize, usize, String);

pub fn clean_text(text: &str, ranges: &[Emo], bits: i64) -> (String, Vec<Emo>) {
    static TOK: OnceLock<Regex> = OnceLock::new();
    let tok = TOK.get_or_init(|| Regex::new(r"^[A-Za-z]+(\d+)$").unwrap());
    let cps: Vec<char> = text.chars().collect();
    let mut keep = vec![true; cps.len()];
    if bits > 0 {
        let mut toks: Vec<(usize, usize)> = vec![];
        let mut s: Option<usize> = None;
        for k in 0..=cps.len() {
            let sp = k == cps.len() || cps[k] == ' ';
            if !sp && s.is_none() {
                s = Some(k);
            }
            if sp {
                if let Some(a) = s.take() {
                    toks.push((a, k));
                }
            }
        }
        let mut cand: Vec<(usize, usize)> = vec![];
        let mut sum: i64 = 0;
        for (a, b) in toks {
            let w: String = cps[a..b].iter().collect();
            if let Some(c) = tok.captures(&w) {
                cand.push((a, b));
                sum += parse_int(&c[1]).unwrap_or(0);
            }
        }
        if !cand.is_empty() && sum == bits {
            for (a, b) in cand {
                for k in a..(b + 1).min(cps.len()) {
                    keep[k] = false;
                }
            }
        }
    }
    let mut map = vec![0usize; cps.len() + 1];
    let mut n = 0;
    for k in 0..cps.len() {
        map[k] = n;
        if keep[k] {
            n += 1;
        }
    }
    map[cps.len()] = n;
    let mut emo = vec![];
    for (a, b, u) in ranges {
        if *a < keep.len() && keep[*a] {
            emo.push((map[*a], map[*a] + (b - a + 1), u.clone()));
        }
    }
    let t: String = cps.iter().enumerate().filter(|(k, _)| keep[*k]).map(|(_, c)| *c).collect();
    (t.trim_end().to_string(), emo)
}

pub fn tw_emotes(tag: &str) -> Vec<Emo> {
    let mut out = vec![];
    for g in tag.split('/') {
        let mut it = g.splitn(2, ':');
        let (id, pos) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        if id.is_empty() || pos.is_empty() {
            continue;
        }
        for r in pos.split(',') {
            let mut ab = r.split('-');
            let a = ab.next().and_then(|x| x.parse::<usize>().ok());
            let b = ab.next().and_then(|x| x.parse::<usize>().ok());
            if let (Some(a), Some(b)) = (a, b) {
                out.push((a, b, tw_emote(id)));
            }
        }
    }
    out.sort_by_key(|e| e.0);
    out
}

fn badge_set(tag: &str) -> HashSet<String> {
    tag.split(',').map(|b| b.split('/').next().unwrap_or("").to_string()).filter(|b| !b.is_empty()).collect()
}
pub fn emo_json(e: &[Emo]) -> Value {
    Value::Array(e.iter().map(|(a, b, u)| json!([a, b, u])).collect())
}

fn tag<'a>(t: &'a HashMap<String, String>, k: &str) -> &'a str {
    t.get(k).map(|s| s.as_str()).unwrap_or("")
}
fn pint(s: &str) -> i64 {
    parse_int(s).unwrap_or(0)
}
fn msg(p: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("p".into(), json!(p));
    m
}

pub fn twitch_line(m: &Irc) -> Vec<Value> {
    static ACT: OnceLock<Regex> = OnceLock::new();
    let act = ACT.get_or_init(|| Regex::new(r"(?s)^\x01ACTION (.*?)\x01?$").unwrap());
    let t = &m.tags;
    let who = {
        let d = tag(t, "display-name");
        if !d.is_empty() {
            d.to_string()
        } else {
            let n = m.prefix.split('!').next().unwrap_or("");
            if n.is_empty() { "?".to_string() } else { n.to_string() }
        }
    };
    if m.cmd == "PRIVMSG" {
        let mut text = m.trailing.clone();
        let mut me = false;
        if let Some(c) = act.captures(&m.trailing) {
            text = c[1].to_string();
            me = true;
        }
        let bits = pint(tag(t, "bits"));
        let b = badge_set(tag(t, "badges"));
        let (ct, emo) = clean_text(&text, &tw_emotes(tag(t, "emotes")), bits);
        let mut out = vec![];
        if tag(t, "first-msg") == "1" {
            let mut f = msg("twitch");
            f.insert("kind".into(), json!("first"));
            f.insert("name".into(), json!(who));
            out.push(Value::Object(f));
        }
        let mut o = msg("twitch");
        o.insert("name".into(), json!(who));
        o.insert("text".into(), json!(ct));
        if !emo.is_empty() {
            o.insert("emo".into(), emo_json(&emo));
        }
        if me {
            o.insert("me".into(), json!(true));
        }
        o.insert("owner".into(), json!(b.contains("broadcaster")));
        o.insert("mod".into(), json!(b.contains("moderator")));
        o.insert("vip".into(), json!(b.contains("vip")));
        o.insert("member".into(), json!(b.contains("subscriber") || b.contains("founder")));
        if bits != 0 {
            o.insert("sc".into(), json!({"amount": format!("{} bits", fmt_id(bits as f64)), "color": bit_color(bits), "bits": bits}));
        }
        if tag(t, "msg-id") == "highlighted-message" {
            o.insert("hl".into(), json!(true));
        }
        out.push(Value::Object(o));
        return out;
    }
    if m.cmd == "USERNOTICE" {
        let id = tag(t, "msg-id");
        let plan = tag(t, "msg-param-sub-plan");
        let mut o = msg("twitch");
        match id {
            "sub" | "resub" => {
                o.insert("kind".into(), json!("sub"));
                o.insert("name".into(), json!(who));
                o.insert("plan".into(), json!(plan));
                let mo = pint(tag(t, "msg-param-cumulative-months"));
                o.insert("months".into(), json!(if mo == 0 { 1 } else { mo }));
                if !m.trailing.is_empty() {
                    o.insert("text".into(), json!(m.trailing));
                }
                return vec![Value::Object(o)];
            }
            "subgift" => {
                if !tag(t, "msg-param-community-gift-id").is_empty() {
                    return vec![];
                }
                o.insert("kind".into(), json!("gift"));
                o.insert("name".into(), json!(who));
                o.insert("n".into(), json!(1));
                o.insert("plan".into(), json!(plan));
                o.insert("to".into(), json!(tag(t, "msg-param-recipient-display-name")));
                return vec![Value::Object(o)];
            }
            "submysterygift" => {
                o.insert("kind".into(), json!("gift"));
                o.insert("name".into(), json!(who));
                let n = pint(tag(t, "msg-param-mass-gift-count"));
                o.insert("n".into(), json!(if n == 0 { 1 } else { n }));
                o.insert("plan".into(), json!(plan));
                return vec![Value::Object(o)];
            }
            "raid" => {
                let nm = if !tag(t, "msg-param-displayName").is_empty() {
                    tag(t, "msg-param-displayName").to_string()
                } else if !tag(t, "msg-param-login").is_empty() {
                    tag(t, "msg-param-login").to_string()
                } else {
                    who.clone()
                };
                o.insert("kind".into(), json!("raid"));
                o.insert("name".into(), json!(nm));
                o.insert("n".into(), json!(pint(tag(t, "msg-param-viewerCount"))));
                return vec![Value::Object(o)];
            }
            "announcement" => {
                o.insert("kind".into(), json!("announce"));
                o.insert("name".into(), json!(who));
                o.insert("text".into(), json!(m.trailing));
                o.insert("color".into(), json!(tag(t, "msg-param-color")));
                return vec![Value::Object(o)];
            }
            "ritual" if tag(t, "msg-param-ritual-name") == "new_chatter" => {
                o.insert("kind".into(), json!("first"));
                o.insert("name".into(), json!(who));
                return vec![Value::Object(o)];
            }
            _ => {}
        }
    }
    vec![]
}

pub fn kick_text(content: &Value) -> (String, Vec<Emo>) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\[emote:(\d+):([^\]]*)\]").unwrap());
    let content = vstr(Some(content));
    let mut text = String::new();
    let mut last = 0usize;
    let mut emo = vec![];
    for m in re.captures_iter(&content) {
        let all = m.get(0).unwrap();
        text.push_str(&content[last..all.start()]);
        let a = text.chars().count();
        text.push_str(&m[2]);
        emo.push((a, a + m[2].chars().count(), format!("https://files.kick.com/emotes/{}/fullsize", &m[1])));
        last = all.end();
    }
    text.push_str(&content[last..]);
    (text, emo)
}

fn jp(d: &Value) -> Value {
    match d {
        Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| json!({})),
        Value::Null => json!({}),
        o => o.clone(),
    }
}
fn ends(name: &str, suf: &str) -> bool {
    name.ends_with(suf)
}

pub fn kick_event(ev: &str, raw: &Value) -> Vec<Value> {
    let d = jp(raw);
    let sender = d.get("sender").cloned().unwrap_or(json!({}));
    let who = first_str(&[sender.get("username"), d.get("username")]).unwrap_or_else(|| "?".into());
    let g = |k: &str| d.get(k);
    if ends(ev, "ChatMessageEvent") {
        let badges: HashSet<String> = sender
            .pointer("/identity/badges")
            .and_then(|b| b.as_array())
            .map(|a| a.iter().filter_map(|x| x.get("type")).map(|t| vstr(Some(t))).collect())
            .unwrap_or_default();
        let (text, emo) = kick_text(g("content").unwrap_or(&Value::Null));
        let mut o = msg("kick");
        o.insert("name".into(), json!(who));
        o.insert("text".into(), json!(text));
        if !emo.is_empty() {
            o.insert("emo".into(), emo_json(&emo));
        }
        o.insert("owner".into(), json!(badges.contains("broadcaster")));
        o.insert("mod".into(), json!(badges.contains("moderator")));
        o.insert("vip".into(), json!(badges.contains("vip")));
        o.insert("member".into(), json!(badges.contains("subscriber") || badges.contains("founder") || badges.contains("og")));
        return vec![Value::Object(o)];
    }
    if ev.to_lowercase().contains("kicksgifted") {
        let gift = g("gift").cloned().unwrap_or(json!({}));
        let amt = num_or(gift.get("amount"), 0.0);
        let (text, emo) = kick_text(g("message").unwrap_or(&Value::Null));
        let mut o = msg("kick");
        o.insert("name".into(), json!(who));
        o.insert("text".into(), json!(text));
        if !emo.is_empty() {
            o.insert("emo".into(), emo_json(&emo));
        }
        o.insert("sc".into(), json!({"amount": format!("{} Kicks", fmt_id(amt)), "color": "#53fc18", "kicks": num(amt), "gift": first_str(&[gift.get("name")]).unwrap_or_default()}));
        return vec![Value::Object(o)];
    }
    let mut o = msg("kick");
    if ends(ev, "GiftedSubscriptionsEvent") {
        let n = match g("gifted_usernames").and_then(|x| x.as_array()) {
            Some(a) => a.len() as f64,
            None => num_or(g("gifted_count"), 1.0),
        };
        o.insert("kind".into(), json!("gift"));
        o.insert("name".into(), json!(first_str(&[g("gifter_username")]).unwrap_or_else(|| "?".into())));
        o.insert("n".into(), num(if n == 0.0 { 1.0 } else { n }));
        return vec![Value::Object(o)];
    }
    if ends(ev, "SubscriptionEvent") {
        o.insert("kind".into(), json!("sub"));
        o.insert("name".into(), json!(first_str(&[g("username")]).unwrap_or_else(|| "?".into())));
        o.insert("months".into(), num(num_or(g("months"), 1.0)));
        return vec![Value::Object(o)];
    }
    if ends(ev, "StreamHostEvent") {
        o.insert("kind".into(), json!("raid"));
        o.insert("name".into(), json!(first_str(&[g("host_username")]).unwrap_or_else(|| "?".into())));
        o.insert("n".into(), num(num_or(g("number_viewers"), 0.0)));
        if let Some(t) = first_str(&[g("optional_message")]) {
            o.insert("text".into(), json!(t));
        }
        return vec![Value::Object(o)];
    }
    if ends(ev, "RewardRedeemedEvent") {
        o.insert("kind".into(), json!("reward"));
        o.insert("name".into(), json!(first_str(&[g("username")]).unwrap_or_else(|| "?".into())));
        o.insert("title".into(), json!(first_str(&[g("reward_title")]).unwrap_or_else(|| "hadiah".into())));
        if let Some(t) = first_str(&[g("user_input")]) {
            o.insert("text".into(), json!(t));
        }
        return vec![Value::Object(o)];
    }
    if ends(ev, "FollowersUpdated") {
        let followed_false = matches!(g("followed"), Some(Value::Bool(false)));
        if truthy(g("username")) && !followed_false {
            o.insert("kind".into(), json!("follow"));
            o.insert("name".into(), json!(vstr(g("username"))));
            return vec![Value::Object(o)];
        }
        return vec![];
    }
    vec![]
}
