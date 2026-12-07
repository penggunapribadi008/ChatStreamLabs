// Pembantu kecil yang meniru perilaku JavaScript yang dipakai kode lama (Number, parseFloat, toLocaleString('id-ID'), dst.).
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicI64, Ordering};

static FAKE_NOW: AtomicI64 = AtomicI64::new(0);
/// Hanya untuk tes: waktu palsu (0 = pakai jam sungguhan).
pub fn set_fake_now(v: i64) {
    FAKE_NOW.store(v, Ordering::SeqCst);
}
pub fn now_ms() -> i64 {
    let f = FAKE_NOW.load(Ordering::SeqCst);
    if f != 0 {
        return f;
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Angka JSON seperti JavaScript: 5.0 ditulis 5.
pub fn num(f: f64) -> Value {
    if f.is_finite() && f.fract() == 0.0 && f.abs() < 9.0e15 {
        Value::from(f as i64)
    } else {
        serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null)
    }
}

/// Number(v) milik JS untuk nilai JSON (string angka ikut terbaca). None = NaN.
pub fn to_num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                return Some(0.0);
            }
            t.parse::<f64>().ok().filter(|x| x.is_finite())
        }
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::Null => Some(0.0),
        _ => None,
    }
}
/// `Number(x)||d`
pub fn num_or(v: Option<&Value>, d: f64) -> f64 {
    v.and_then(to_num).filter(|x| *x != 0.0).unwrap_or(d)
}

/// Kebenaran (truthiness) ala JS.
pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|x| x != 0.0 && !x.is_nan()).unwrap_or(true),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
/// String(v) untuk string/angka; selain itu kosong.
pub fn vstr(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                n.as_f64().map(|f| num(f).to_string()).unwrap_or_default()
            }
        }
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}
/// `a||b||c` untuk string.
pub fn first_str(vs: &[Option<&Value>]) -> Option<String> {
    for v in vs {
        if truthy(*v) {
            let s = vstr(*v);
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

/// parseInt(s,10) milik JS (awalan angka); None = NaN.
pub fn parse_int(s: &str) -> Option<i64> {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let st = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == st {
        return None;
    }
    t[..i].parse::<i64>().ok()
}
/// parseFloat milik JS (hanya awalan angka); None = NaN.
pub fn parse_float(s: &str) -> Option<f64> {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let ds = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut nd = i - ds;
    if i < b.len() && b[i] == b'.' {
        let j = i + 1;
        let mut k = j;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        nd += k - j;
        if nd > 0 {
            i = k;
        }
    }
    if nd == 0 {
        return None;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut k = i + 1;
        if k < b.len() && (b[k] == b'-' || b[k] == b'+') {
            k += 1;
        }
        let es = k;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if k > es {
            i = k;
        }
    }
    t[..i].parse::<f64>().ok()
}

/// (n).toLocaleString('id-ID'): pemisah ribuan titik, desimal koma.
pub fn fmt_id(n: f64) -> String {
    let neg = n < 0.0;
    let a = n.abs();
    let mut ip = a.trunc() as u64;
    let mut fp = ((a - a.trunc()) * 1000.0).round() as u64;
    if fp >= 1000 {
        ip += 1;
        fp = 0;
    }
    let s = ip.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if fp > 0 {
        let f = format!("{:03}", fp);
        out.push(',');
        out.push_str(f.trim_end_matches('0'));
    }
    if neg {
        out.insert(0, '-');
    }
    out
}

/// Math.round milik JS (setengah ke atas).
pub fn jround(x: f64) -> f64 {
    (x + 0.5).floor()
}

pub fn obj() -> Map<String, Value> {
    Map::new()
}
/// Masukkan hanya kalau ada (JS: undefined tidak ikut JSON).
pub fn put<T: Into<Value>>(m: &mut Map<String, Value>, k: &str, v: Option<T>) {
    if let Some(v) = v {
        m.insert(k.to_string(), v.into());
    }
}
