// Statistik sesi live (untuk jendela "Laporan penonton"). Port dari src/stats.js; format analytics.json SAMA.
use crate::util::*;
use indexmap::IndexMap;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

const MAXS: usize = 20;
const IDLE: i64 = 30 * 60_000;
const MAXSAMP: usize = 5000;
const EVMAX: usize = 150;
const Q: [&str; 4] = ["y", "t", "w", "k"];

pub fn parse_amount(a: &str) -> (String, f64) {
    let a = a.trim();
    // /\d[\d.,\s]*/
    let b: Vec<char> = a.chars().collect();
    let Some(st) = b.iter().position(|c| c.is_ascii_digit()) else {
        return (if a.is_empty() { "?".into() } else { a.into() }, 0.0);
    };
    let mut en = st + 1;
    while en < b.len() && (b[en].is_ascii_digit() || matches!(b[en], '.' | ',') || b[en].is_whitespace()) {
        en += 1;
    }
    let m: String = b[st..en].iter().collect();
    let num_s: String = m.chars().filter(|c| !c.is_whitespace()).collect::<String>().trim_end_matches(['.', ',']).to_string();
    let rest: String = b[..st].iter().chain(b[en..].iter()).collect();
    let rest = rest.split_whitespace().collect::<Vec<_>>().join(" ");
    let cur = if rest.is_empty() { "?".to_string() } else { rest };
    let dots = num_s.matches('.').count();
    let commas = num_s.matches(',').count();
    let v: Option<f64>;
    if dots > 0 && commas > 0 {
        let dec = if num_s.rfind('.') > num_s.rfind(',') { '.' } else { ',' };
        let th = if dec == '.' { ',' } else { '.' };
        let t = num_s.split(th).collect::<Vec<_>>().join("").replacen(dec, ".", 1);
        v = parse_float(&t);
    } else if dots > 0 || commas > 0 {
        let sep = if dots > 0 { '.' } else { ',' };
        let parts: Vec<&str> = num_s.split(sep).collect();
        if dots + commas > 1 || parts.get(1).map(|p| p.len() == 3).unwrap_or(false) {
            v = parse_float(&parts.join(""));
        } else {
            v = parse_float(&parts.join("."));
        }
    } else {
        v = parse_float(&num_s);
    }
    (cur, v.filter(|x| x.is_finite()).unwrap_or(0.0))
}

struct Live {
    id: String,
    start: i64,
    s: Vec<(i64, [Option<i64>; 4])>,
    c: [i64; 4],
    cpm: BTreeMap<i64, i64>,
    cpmp: [BTreeMap<i64, i64>; 4],
    ev: IndexMap<String, Vec<Value>>,
    users: [IndexMap<String, i64>; 4],
    seen: [IndexMap<String, (i64, i64)>; 4],
    gm: IndexMap<String, (i64, i64)>,
    o: IndexMap<String, i64>,
    sc_n: i64,
    sc_tot: IndexMap<String, f64>,
    sc_list: Vec<Value>,
    sc_stk: i64,
    g_n: i64,
    g_coins: i64,
    l: i64,
    f: i64,
    sh: i64,
    j: i64,
    sb: i64,
    mem: i64,
}
impl Live {
    fn fresh(now: i64) -> Live {
        Live {
            id: now.to_string(), start: now, s: vec![], c: [0; 4], cpm: BTreeMap::new(), cpmp: Default::default(), ev: IndexMap::new(),
            users: Default::default(), seen: Default::default(), gm: IndexMap::new(), o: IndexMap::new(), sc_n: 0, sc_tot: IndexMap::new(),
            sc_list: vec![], sc_stk: 0, g_n: 0, g_coins: 0, l: 0, f: 0, sh: 0, j: 0, sb: 0, mem: 0,
        }
    }
}

fn int_map(m: &BTreeMap<i64, i64>) -> Value {
    let mut o = Map::new();
    for (k, v) in m {
        o.insert(k.to_string(), json!(v));
    }
    Value::Object(o)
}
fn sorted_desc<K: Clone, V: Copy + PartialOrd>(items: Vec<(K, V)>) -> Vec<(K, V)> {
    let mut v = items;
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)); // stabil, sama dengan Array.sort JS
    v
}

fn vs_top(seen: &[IndexMap<String, (i64, i64)>; 4]) -> Value {
    let mut o = Map::new();
    for (i, q) in Q.iter().enumerate() {
        let mut a: Vec<(String, i64, i64)> = seen[i].iter().map(|(n, v)| (n.clone(), v.0, v.1)).filter(|x| x.2 > x.1).collect();
        a.sort_by(|x, y| (y.2 - y.1).cmp(&(x.2 - x.1)));
        a.truncate(150);
        o.insert(q.to_string(), Value::Array(a.into_iter().map(|(n, a, b)| json!([n, a, b])).collect()));
    }
    Value::Object(o)
}

fn snap(s: &Live) -> Value {
    let mut c = Map::new();
    let mut cpmp = Map::new();
    let mut u = Map::new();
    for (i, q) in Q.iter().enumerate() {
        c.insert(q.to_string(), json!(s.c[i]));
        cpmp.insert(q.to_string(), int_map(&s.cpmp[i]));
        u.insert(q.to_string(), json!(s.users[i].len()));
    }
    let mut top = vec![];
    for (i, q) in Q.iter().enumerate() {
        let items: Vec<(String, i64)> = s.users[i].iter().map(|(k, v)| (k.clone(), *v)).collect();
        for (n, c) in sorted_desc(items).into_iter().take(15) {
            top.push(json!([n, q, c]));
        }
    }
    let gt: Vec<Value> = {
        let items: Vec<(String, (i64, i64))> = s.gm.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let mut v = items;
        v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
        v.into_iter().take(10).map(|(n, (c, k))| json!([n, c, k])).collect()
    };
    let mut ev = Map::new();
    for (k, v) in &s.ev {
        ev.insert(k.clone(), Value::Array(v.clone()));
    }
    let mut tot = Map::new();
    for (k, v) in &s.sc_tot {
        tot.insert(k.clone(), num(*v));
    }
    let mut o = Map::new();
    for (k, v) in &s.o {
        o.insert(k.clone(), json!(v));
    }
    json!({
        "id": s.id, "start": s.start, "end": Value::Null,
        "s": s.s.iter().map(|(t, v)| json!([t, v[0], v[1], v[2], v[3]])).collect::<Vec<_>>(),
        "c": c, "cpm": int_map(&s.cpm), "cpmp": cpmp, "ev": ev, "vs": vs_top(&s.seen), "u": u, "top": top, "gt": gt,
        "sc": {"n": s.sc_n, "tot": tot, "list": s.sc_list.iter().take(200).cloned().collect::<Vec<_>>(), "stk": s.sc_stk},
        "g": {"n": s.g_n, "coins": s.g_coins}, "l": s.l, "f": s.f, "sh": s.sh, "j": s.j, "sb": s.sb, "mem": s.mem, "o": o
    })
}

pub struct Stats {
    file: PathBuf,
    sessions: Vec<Value>,
    cur: Option<Live>,
    last_data: i64,
    dirty: bool,
    pub save_pending: bool,
}

fn gi(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(to_num).map(|x| x as i64).unwrap_or(0)
}
fn gf(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(to_num).unwrap_or(0.0)
}
fn tot_of(r: &Value) -> Option<f64> {
    let a = r.as_array()?;
    let g = |i: usize| a.get(i).filter(|x| !x.is_null()).and_then(to_num);
    if g(1).is_none() && g(2).is_none() && g(3).is_none() && g(4).is_none() {
        return None;
    }
    Some(g(1).unwrap_or(0.0) + g(2).unwrap_or(0.0) + g(3).unwrap_or(0.0) + g(4).unwrap_or(0.0))
}
fn cell(r: &Value, i: usize) -> Option<f64> {
    r.get(i).filter(|x| !x.is_null()).and_then(to_num)
}
fn avg_round(v: &[f64]) -> Value {
    if v.is_empty() { Value::Null } else { num(jround(v.iter().sum::<f64>() / v.len() as f64)) }
}

impl Stats {
    pub fn new(file: PathBuf) -> Stats {
        let mut sessions: Vec<Value> = vec![];
        if let Ok(t) = std::fs::read_to_string(&file) {
            if let Ok(j) = serde_json::from_str::<Value>(&t) {
                if let Some(a) = j.get("sessions").and_then(|x| x.as_array()) {
                    sessions = a.clone();
                }
                if let Some(l) = j.get("live").filter(|x| truthy(Some(x))) {
                    sessions.insert(0, l.clone());
                }
            }
        }
        for s in sessions.iter_mut() {
            if !truthy(s.get("end")) {
                let last = s.get("s").and_then(|a| a.as_array()).and_then(|a| a.last()).and_then(|r| r.get(0)).and_then(to_num);
                let start = gf(s, "start");
                let l = last.unwrap_or(start);
                s["end"] = num(l.max(start));
            }
        }
        Stats { file, sessions, cur: None, last_data: 0, dirty: false, save_pending: false }
    }
    fn ensure(&mut self) -> &mut Live {
        let now = now_ms();
        if self.cur.is_none() {
            self.cur = Some(Live::fresh(now));
            self.dirty = true;
        }
        self.last_data = now;
        self.cur.as_mut().unwrap()
    }
    pub fn save(&mut self) {
        self.dirty = false;
        let live = self.cur.as_ref().map(snap).unwrap_or(Value::Null);
        let doc = json!({"sessions": self.sessions, "live": live});
        let _ = std::fs::write(&self.file, doc.to_string());
    }
    /// dipanggil timer 60 dtk setelah touch()
    pub fn flush_if_dirty(&mut self) {
        self.save_pending = false;
        if self.dirty {
            self.save();
        }
    }
    /// true = jadwalkan penyimpanan 60 dtk lagi
    fn touch(&mut self) {
        self.dirty = true;
        self.save_pending_hint();
    }
    fn save_pending_hint(&mut self) {}
    pub fn needs_timer(&mut self) -> bool {
        if self.dirty && !self.save_pending {
            self.save_pending = true;
            return true;
        }
        false
    }
    pub fn end(&mut self) {
        let Some(c) = self.cur.take() else { return };
        let mut sn = snap(&c);
        sn["end"] = json!(now_ms());
        self.sessions.insert(0, sn);
        self.sessions.truncate(MAXS);
        self.save();
    }
    pub fn active(&self) -> bool {
        self.cur.is_some()
    }
    pub fn since(&self) -> Option<i64> {
        self.cur.as_ref().map(|c| c.start)
    }
    pub fn tick(&mut self, yt: Option<i64>, tt: Option<i64>, tw: Option<i64>, kk: Option<i64>) {
        let now = now_ms();
        if yt.is_none() && tt.is_none() && tw.is_none() && kk.is_none() {
            if self.cur.is_some() && now - self.last_data > IDLE {
                self.end();
            }
            return;
        }
        let s = self.ensure();
        s.s.push((now, [yt, tt, tw, kk]));
        if s.s.len() > MAXSAMP {
            s.s = s.s.drain(..).enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, x)| x).collect();
        }
        self.touch();
    }
    pub fn like(&mut self, n: i64) {
        self.ensure().l += n;
        self.touch();
    }

    pub fn add(&mut self, m: &Value) {
        if truthy(m.get("test")) {
            return;
        }
        let p = vstr(m.get("p"));
        let k = match p.as_str() { "youtube" => 0, "tiktok" => 1, "twitch" => 2, "kick" => 3, _ => 1 };
        let kind = vstr(m.get("kind"));
        let has_kind = truthy(m.get("kind"));
        let name_raw = vstr(m.get("name"));
        let nm_s: String = name_raw.chars().take(60).collect();
        let t_now = now_ms();
        let s = self.ensure();
        let mi_now = (t_now - s.start).div_euclid(60000);
        let mut ev = |s: &mut Live, key: &str, x: &str| {
            let a = s.ev.entry(key.to_string()).or_default();
            a.push(json!({"n": nm_s, "t": t_now, "x": x}));
            if a.len() > EVMAX {
                a.remove(0);
            }
        };
        let evm = |s: &mut Live, key: &str| {
            let a = s.ev.entry(key.to_string()).or_default();
            if let Some(e) = a.iter_mut().find(|z| z.get("n").and_then(|x| x.as_str()) == Some(nm_s.as_str())) {
                e["c"] = json!(gi(e, "c") + 1);
                e["t"] = json!(t_now);
            } else {
                a.push(json!({"n": nm_s, "t": t_now, "c": 1}));
                if a.len() > EVMAX {
                    let mut o = 0;
                    for (i, z) in a.iter().enumerate() {
                        if gi(z, "t") < gi(&a[o], "t") {
                            o = i;
                        }
                    }
                    a.remove(o);
                }
            }
        };
        let oc = |s: &mut Live, key: &str, n: i64| {
            *s.o.entry(key.to_string()).or_insert(0) += n;
        };
        // "Viewers Stay"
        if !truthy(m.get("owner")) && !truthy(m.get("bot")) && !nm_s.is_empty() {
            let sm = &mut s.seen[k];
            if let Some(e) = sm.get_mut(&nm_s) {
                if t_now > e.1 {
                    e.1 = t_now;
                }
            } else if sm.len() < 5000 {
                sm.insert(nm_s.clone(), (t_now, t_now));
            }
        }
        let n_or1 = |m: &Value| -> i64 { let n = num_or(m.get("n"), 1.0); n as i64 };
        let xk = |m: &Value| -> String {
            match kind.as_str() {
                "gift" => format!("{} gift sub", n_or1(m)),
                "raid" => format!("{} penonton", num_or(m.get("n"), 0.0) as i64),
                "sub" => { let mo = num_or(m.get("months"), 0.0) as i64; if mo > 1 { format!("{} bulan", mo) } else { String::new() } }
                "reward" => vstr(m.get("title")),
                "announce" => vstr(m.get("text")).chars().take(80).collect(),
                _ => String::new(),
            }
        };
        let q = Q[k];
        if p == "twitch" || p == "kick" {
            if !has_kind {
                s.c[k] += 1;
                *s.users[k].entry(name_raw.clone()).or_insert(0) += 1;
                *s.cpm.entry(mi_now).or_insert(0) += 1;
                *s.cpmp[k].entry(mi_now).or_insert(0) += 1;
                if truthy(m.get("member")) {
                    oc(s, &format!("{}.mem", q), 1);
                    evm(s, &format!("{}.mem", q));
                }
                if let Some(sc) = m.get("sc").filter(|x| truthy(Some(x))) {
                    oc(s, &format!("{}.sc", q), 1);
                    let extra = if truthy(sc.get("bits")) { num_or(sc.get("bits"), 0.0) } else { num_or(sc.get("kicks"), 0.0) };
                    oc(s, &format!("{}.scN", q), extra as i64);
                    ev(s, &format!("{}.sc", q), &vstr(sc.get("amount")));
                }
            } else {
                oc(s, &format!("{}.{}", q, kind), 1);
                if kind == "gift" || kind == "raid" {
                    oc(s, &format!("{}.{}N", q, kind), n_or1(m));
                }
                ev(s, &format!("{}.{}", q, kind), &xk(m));
            }
            self.touch();
            return;
        }
        if !has_kind {
            s.c[k] += 1;
            *s.users[k].entry(name_raw.clone()).or_insert(0) += 1;
            *s.cpm.entry(mi_now).or_insert(0) += 1;
            *s.cpmp[k].entry(mi_now).or_insert(0) += 1;
            if truthy(m.get("member")) {
                s.mem += 1;
                if k == 0 {
                    evm(s, "y.mem");
                }
            }
            if truthy(m.get("newMember")) && k == 0 {
                oc(s, "y.new", 1);
                ev(s, "y.new", "");
            }
            if truthy(m.get("sticker")) {
                s.sc_stk += 1;
                if k == 0 {
                    let a = m.get("sc").map(|sc| vstr(sc.get("amount"))).unwrap_or_default();
                    ev(s, "y.stk", &a);
                }
            }
            if let Some(sc) = m.get("sc").filter(|x| truthy(Some(x))) {
                let amount = vstr(sc.get("amount"));
                let (cur, val) = parse_amount(&amount);
                s.sc_n += 1;
                *s.sc_tot.entry(cur.clone()).or_insert(0.0) += val;
                s.sc_list.push(json!({"name": m.get("name").cloned().unwrap_or(Value::Null), "amount": sc.get("amount").cloned().unwrap_or(Value::Null), "cur": cur, "val": num(val), "t": t_now, "stk": truthy(m.get("sticker"))}));
                s.sc_list.sort_by(|x, y| gf(y, "val").partial_cmp(&gf(x, "val")).unwrap_or(std::cmp::Ordering::Equal));
                s.sc_list.truncate(200);
                if k == 0 {
                    let sfx = if truthy(m.get("sticker")) { " (sticker)" } else { "" };
                    ev(s, "y.sc", &format!("{}{}", amount, sfx));
                }
            }
        } else if kind == "join" {
            s.j += 1;
        } else if kind == "follow" {
            s.f += 1;
            ev(s, &format!("{}.follow", q), "");
        } else if kind == "share" {
            s.sh += 1;
            ev(s, &format!("{}.share", q), "");
        } else if kind == "sub" {
            s.sb += 1;
            ev(s, &format!("{}.sub", q), "");
        } else if kind == "gift" {
            let n = n_or1(m);
            let c = num_or(m.get("coins"), 0.0) as i64;
            s.g_n += n;
            s.g_coins += c;
            let o = s.gm.entry(name_raw.clone()).or_insert((0, 0));
            o.0 += c;
            o.1 += n;
            let gname = first_str(&[m.get("gift")]).unwrap_or_else(|| "hadiah".into());
            let tail = if c != 0 { format!(" \u{b7} {} koin", c) } else { String::new() };
            ev(s, &format!("{}.gift", q), &format!("{} \u{d7}{}{}", gname, n, tail));
        }
        self.touch();
    }

    fn build(&self, sn: &Value, live: Option<Value>, now: i64) -> Value {
        let t0 = gi(sn, "start");
        let t1 = if truthy(sn.get("end")) { gi(sn, "end") } else { now };
        let dur = (t1 - t0).max(0);
        let empty = vec![];
        let s_arr: &Vec<Value> = sn.get("s").and_then(|x| x.as_array()).unwrap_or(&empty);
        let stat = |idx: usize| -> Value {
            let (mut sum, mut n) = (0.0, 0usize);
            let (mut mx, mut mn): (Option<(f64, i64)>, Option<(f64, i64)>) = (None, None);
            let (mut first, mut last): (Option<i64>, Option<i64>) = (None, None);
            for r in s_arr {
                let v = if idx == 0 { tot_of(r) } else { cell(r, idx) };
                let Some(v) = v else { continue };
                let rt = r.get(0).and_then(to_num).unwrap_or(0.0) as i64;
                sum += v;
                n += 1;
                if mx.map(|m| v > m.0).unwrap_or(true) { mx = Some((v, rt)); }
                if mn.map(|m| v < m.0).unwrap_or(true) { mn = Some((v, rt)); }
                if first.is_none() { first = Some(rt); }
                last = Some(rt);
            }
            let pk = |m: Option<(f64, i64)>| -> Value {
                match m { None => Value::Null, Some((v, t)) => json!({"v": num(v), "t": t, "min": num(jround((t - t0) as f64 / 60000.0))}) }
            };
            json!({"avg": if n > 0 { num(jround(sum / n as f64)) } else { Value::Null }, "peak": pk(mx), "low": pk(mn),
                   "online": match first { None => 0, Some(f) => last.unwrap() - f }, "n": n})
        };
        let step = ((s_arr.len() as f64 / 400.0).ceil() as usize).max(1);
        let mut series = vec![];
        let mut i = 0;
        while i < s_arr.len() {
            let g = &s_arr[i..(i + step).min(s_arr.len())];
            let av = |j: usize| -> Value { let a: Vec<f64> = g.iter().filter_map(|r| cell(r, j)).collect(); avg_round(&a) };
            series.push(json!([g[0].get(0).cloned().unwrap_or(Value::Null), av(1), av(2), av(3), av(4)]));
            i += step;
        }
        let mins = dur as f64 / 60000.0;
        let size: i64 = [1i64, 2, 5, 10, 15, 30, 60, 120].iter().copied().find(|b| mins / (*b as f64) <= 12.0).unwrap_or(240);
        let cpm = sn.get("cpm").and_then(|x| x.as_object()).cloned().unwrap_or_default();
        let cpmp = sn.get("cpmp").and_then(|x| x.as_object()).cloned();
        let cm = |o: &Map<String, Value>, m: i64| -> i64 { o.get(&m.to_string()).and_then(to_num).unwrap_or(0.0) as i64 };
        let mut blocks = vec![];
        let mut b: i64 = 0;
        while (b * size) as f64 <= mins && blocks.len() < 40 {
            let a = t0 + b * size * 60000;
            let z = a + size * 60000;
            let sr: Vec<&Value> = s_arr.iter().filter(|r| { let t = r.get(0).and_then(to_num).unwrap_or(0.0) as i64; t >= a && t < z }).collect();
            let rows: Vec<f64> = sr.iter().filter_map(|r| tot_of(r)).collect();
            let mut chat = 0;
            for m in (b * size)..((b + 1) * size) {
                chat += cm(&cpm, m);
            }
            let mut by = Map::new();
            for (qi, q) in Q.iter().enumerate() {
                let v: Vec<f64> = sr.iter().filter_map(|r| cell(r, qi + 1)).collect();
                let mut ch = Value::Null;
                if let Some(po) = cpmp.as_ref().and_then(|c| c.get(*q)).and_then(|x| x.as_object()) {
                    let mut t = 0;
                    for m in (b * size)..((b + 1) * size) {
                        t += cm(po, m);
                    }
                    ch = json!(t);
                }
                by.insert(q.to_string(), json!({"avg": avg_round(&v), "peak": if v.is_empty() { Value::Null } else { num(v.iter().cloned().fold(f64::MIN, f64::max)) }, "chat": ch}));
            }
            blocks.push(json!({"by": by, "from": b * size, "to": (b + 1) * size, "at": a, "avg": avg_round(&rows),
                               "peak": if rows.is_empty() { Value::Null } else { num(rows.iter().cloned().fold(f64::MIN, f64::max)) }, "chat": chat}));
            b += 1;
        }
        let peak_of = |o: &Map<String, Value>| -> Value {
            let mut best: Option<(i64, i64)> = None;
            for (k, v) in o {
                let v = to_num(v).unwrap_or(0.0) as i64;
                let kk: i64 = k.parse().unwrap_or(0);
                if best.map(|b| v > b.0).unwrap_or(true) { best = Some((v, kk)); }
            }
            match best { None => Value::Null, Some((v, k)) => json!({"v": v, "min": k, "t": t0 + k * 60000}) }
        };
        let pc = peak_of(&cpm);
        let mut pcp = Map::new();
        for q in Q {
            let mut cur = Value::Null;
            if let Some(po) = cpmp.as_ref().and_then(|c| c.get(q)).and_then(|x| x.as_object()) {
                cur = peak_of(po);
            }
            pcp.insert(q.to_string(), cur);
        }
        let c = sn.get("c").cloned().unwrap_or(json!({}));
        let u = sn.get("u").cloned().unwrap_or(json!({}));
        let (cy, ct, cw, ck) = (gi(&c, "y"), gi(&c, "t"), gi(&c, "w"), gi(&c, "k"));
        let chat_tot = cy + ct + cw + ck;
        let o = sn.get("o").and_then(|x| x.as_object()).cloned().unwrap_or_default();
        let og = |k: &str| -> i64 { o.get(k).and_then(to_num).unwrap_or(0.0) as i64 };
        let top = sn.get("top").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let per = |p: &str| -> Value {
            let mut a: Vec<&Value> = top.iter().filter(|x| x.get(1).and_then(|y| y.as_str()) == Some(p)).collect();
            a.sort_by(|x, y| gf2(y, 2).partial_cmp(&gf2(x, 2)).unwrap_or(std::cmp::Ordering::Equal));
            Value::Array(a.into_iter().take(10).map(|x| json!({"name": x.get(0).cloned().unwrap_or(Value::Null), "n": x.get(2).cloned().unwrap_or(Value::Null)})).collect())
        };
        let g = sn.get("g").cloned().unwrap_or(json!({}));
        let sc = sn.get("sc").cloned().unwrap_or(json!({}));
        let per_min = if mins >= 1.0 { let v = chat_tot as f64 / mins; num(format!("{:.1}", v).parse::<f64>().unwrap_or(v)) } else { json!(chat_tot) };
        let gifters: Vec<Value> = sn.get("gt").and_then(|x| x.as_array()).map(|a| a.iter().map(|x| json!({"name": x.get(0).cloned().unwrap_or(Value::Null), "coins": x.get(1).cloned().unwrap_or(Value::Null), "n": x.get(2).cloned().unwrap_or(Value::Null)})).collect()).unwrap_or_default();
        let totals: Vec<Value> = sc.get("tot").and_then(|x| x.as_object()).map(|m| m.iter().map(|(k, v)| json!({"cur": k, "sum": v})).collect()).unwrap_or_default();
        let sc_list: Vec<Value> = sc.get("list").and_then(|x| x.as_array()).map(|a| a.iter().take(5).cloned().collect()).unwrap_or_default();
        let live_v = live.clone().unwrap_or(Value::Null);
        json!({
            "id": sn.get("id").cloned().unwrap_or(Value::Null), "start": t0, "end": sn.get("end").cloned().unwrap_or(Value::Null),
            "live": live_v, "dur": dur, "now": live_v, "series": series, "blocks": blocks, "block": size,
            "total": stat(0), "yt": stat(1), "tt": stat(2), "tw": stat(3), "kk": stat(4),
            "chat": {"total": chat_tot, "y": cy, "t": ct, "w": cw, "k": ck, "uy": gi(&u, "y"), "ut": gi(&u, "t"), "uw": gi(&u, "w"), "uk": gi(&u, "k"),
                     "perMin": per_min, "peak": pc, "peakBy": pcp, "topY": per("y"), "topT": per("t"), "topW": per("w"), "topK": per("k")},
            "twitch": {"subs": og("w.sub"), "gifts": og("w.gift"), "giftSubs": og("w.giftN"), "raids": og("w.raid"), "raiders": og("w.raidN"), "bits": og("w.scN"), "bitMsgs": og("w.sc"), "announces": og("w.announce"), "firsts": og("w.first"), "subChat": og("w.mem")},
            "kick": {"subs": og("k.sub"), "gifts": og("k.gift"), "giftSubs": og("k.giftN"), "follows": og("k.follow"), "raids": og("k.raid"), "raiders": og("k.raidN"), "rewards": og("k.reward"), "kicks": og("k.scN"), "kickMsgs": og("k.sc"), "subChat": og("k.mem")},
            "tiktok": {"gifts": gi(&g, "n"), "coins": gi(&g, "coins"), "likes": gi(sn, "l"), "follows": gi(sn, "f"), "shares": gi(sn, "sh"), "joins": gi(sn, "j"), "subs": gi(sn, "sb"), "gifters": gifters},
            "youtube": {"sc": gi(&sc, "n"), "totals": totals, "top": sc_list, "stickers": gi(&sc, "stk"), "members": gi(sn, "mem"), "newMembers": og("y.new")}
        })
    }

    fn list(&self) -> Value {
        let mut out = vec![];
        if let Some(c) = &self.cur {
            let sn = snap(c);
            let b = self.build(&sn, None, now_ms());
            out.push(json!({"id": c.id, "start": c.start, "end": Value::Null, "live": true, "peak": b["total"]["peak"]}));
        }
        for s in &self.sessions {
            let b = self.build(s, None, gi(s, "end"));
            out.push(json!({"id": s.get("id").cloned().unwrap_or(Value::Null), "start": s.get("start").cloned().unwrap_or(Value::Null), "end": s.get("end").cloned().unwrap_or(Value::Null), "live": false, "peak": b["total"]["peak"]}));
        }
        Value::Array(out)
    }
    fn ev_of(sn: &Value) -> Value {
        let mut o = Map::new();
        if let Some(e) = sn.get("ev").and_then(|x| x.as_object()) {
            for (k, v) in e {
                let mut a = v.as_array().cloned().unwrap_or_default();
                a.reverse();
                o.insert(k.clone(), Value::Array(a));
            }
        }
        if let Some(vs) = sn.get("vs").and_then(|x| x.as_object()) {
            for (q, arr) in vs {
                let a: Vec<Value> = arr.as_array().map(|a| a.iter().map(|x| json!({"n": x.get(0).cloned().unwrap_or(Value::Null), "t": x.get(2).cloned().unwrap_or(Value::Null), "d": num(gf2(x, 2) - gf2(x, 1))})).collect()).unwrap_or_default();
                o.insert(format!("{}.vs", q), Value::Array(a));
            }
        }
        Value::Object(o)
    }
    pub fn get(&self, id: &str, now_v: &Value) -> Value {
        let now = now_ms();
        let mut rep = Value::Null;
        if let Some(c) = self.cur.as_ref().filter(|c| id == "cur" || id == c.id) {
            let sn = snap(c);
            let lv = json!({"yt": now_v.get("youtube").cloned().unwrap_or(Value::Null), "tt": now_v.get("tiktok").cloned().unwrap_or(Value::Null), "tw": now_v.get("twitch").cloned().unwrap_or(Value::Null), "kk": now_v.get("kick").cloned().unwrap_or(Value::Null)});
            rep = self.build(&sn, Some(lv), now);
            rep["ev"] = Self::ev_of(&sn);
        } else {
            let s = self.sessions.iter().find(|x| x.get("id").and_then(|i| i.as_str()) == Some(id)).or(if id == "cur" { self.sessions.first() } else { None });
            if let Some(s) = s {
                rep = self.build(s, None, gi(s, "end"));
                rep["ev"] = Self::ev_of(s);
            }
        }
        json!({"list": self.list(), "report": rep})
    }
    pub fn remove(&mut self, id: &str) {
        if let Some(i) = self.sessions.iter().position(|x| x.get("id").and_then(|i| i.as_str()) == Some(id)) {
            self.sessions.remove(i);
            self.save();
        }
    }
}
fn gf2(v: &Value, i: usize) -> f64 {
    v.get(i).and_then(to_num).unwrap_or(0.0)
}
