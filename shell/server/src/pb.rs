// Pembaca/penulis protobuf minimal untuk protokol webcast TikTok. Skema (nomor field) dibuat otomatis: tt_schema.rs (tools/gen-tt-schema.js).
// Keluaran dekode meniru objek hasil dekode pustaka JS tiktok-live-proto v3 (nilai bawaan terisi: "" / 0 / "0" / false / []), supaya logika penanganan event identik.
use crate::tt_schema::{schema, K};
use base64::Engine;
use serde_json::{json, Map, Value};

struct R<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> R<'a> {
    fn varint(&mut self) -> Result<u64, String> {
        let mut v: u64 = 0;
        let mut sh = 0;
        loop {
            let c = *self.b.get(self.p).ok_or("varint terpotong")?;
            self.p += 1;
            v |= ((c & 0x7f) as u64) << sh;
            if c & 0x80 == 0 {
                return Ok(v);
            }
            sh += 7;
            if sh > 63 {
                return Err("varint terlalu panjang".into());
            }
        }
    }
    fn bytes(&mut self) -> Result<&'a [u8], String> {
        let n = self.varint()? as usize;
        let e = self.p.checked_add(n).filter(|e| *e <= self.b.len()).ok_or("panjang melebihi data")?;
        let s = &self.b[self.p..e];
        self.p = e;
        Ok(s)
    }
    fn skip(&mut self, wt: u64) -> Result<(), String> {
        match wt {
            0 => {
                self.varint()?;
            }
            1 => self.p += 8,
            2 => {
                self.bytes()?;
            }
            5 => self.p += 4,
            _ => return Err(format!("wire type tidak didukung: {}", wt)),
        }
        if self.p > self.b.len() {
            return Err("data terpotong".into());
        }
        Ok(())
    }
}

fn default_of(k: K) -> Option<Value> {
    Some(match k {
        K::Str => json!(""),
        K::Bytes => json!(""),
        K::Bool => json!(false),
        K::Int => json!(0),
        K::I64 | K::U64 => json!("0"),
        K::RepMsg(_) | K::RepStr => json!([]),
        K::Map => json!({}),
        K::Msg(_) => return None,
    })
}

pub fn decode(msg: &str, buf: &[u8]) -> Result<Value, String> {
    let fields = schema(msg).ok_or_else(|| format!("skema tidak dikenal: {}", msg))?;
    let mut o = Map::new();
    for f in fields {
        if let Some(d) = default_of(f.k) {
            o.insert(f.name.to_string(), d);
        }
    }
    let mut r = R { b: buf, p: 0 };
    while r.p < buf.len() {
        let tag = r.varint()?;
        let (num, wt) = ((tag >> 3) as u32, tag & 7);
        let Some(f) = fields.iter().find(|f| f.n == num) else {
            r.skip(wt)?;
            continue;
        };
        match (f.k, wt) {
            (K::Str, 2) => {
                o.insert(f.name.into(), json!(String::from_utf8_lossy(r.bytes()?).to_string()));
            }
            (K::Bytes, 2) => {
                o.insert(f.name.into(), json!(base64::engine::general_purpose::STANDARD.encode(r.bytes()?)));
            }
            (K::Bool, 0) => {
                o.insert(f.name.into(), json!(r.varint()? != 0));
            }
            (K::Int, 0) => {
                o.insert(f.name.into(), json!(r.varint()? as i32));
            }
            (K::I64, 0) => {
                o.insert(f.name.into(), json!((r.varint()? as i64).to_string()));
            }
            (K::U64, 0) => {
                o.insert(f.name.into(), json!(r.varint()?.to_string()));
            }
            (K::Msg(t), 2) => {
                let b = r.bytes()?;
                o.insert(f.name.into(), decode(t, b)?);
            }
            (K::RepMsg(t), 2) => {
                let b = r.bytes()?;
                let v = decode(t, b)?;
                o.get_mut(f.name).and_then(|x| x.as_array_mut()).map(|a| a.push(v));
            }
            (K::RepStr, 2) => {
                let s = String::from_utf8_lossy(r.bytes()?).to_string();
                o.get_mut(f.name).and_then(|x| x.as_array_mut()).map(|a| a.push(json!(s)));
            }
            (K::Map, 2) => {
                let b = r.bytes()?;
                let ent = format!("{}_{}{}Entry", msg, f.name[..1].to_uppercase(), &f.name[1..]);
                let e = decode(&ent, b)?;
                let k = e.get("key").and_then(|x| x.as_str()).unwrap_or("").to_string();
                o.get_mut(f.name).and_then(|x| x.as_object_mut()).map(|m| m.insert(k, e.get("value").cloned().unwrap_or(json!(""))));
            }
            _ => r.skip(wt)?,
        }
    }
    Ok(Value::Object(o))
}

pub fn b64_bytes(v: Option<&Value>) -> Vec<u8> {
    v.and_then(|x| x.as_str()).and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok()).unwrap_or_default()
}

// ---------------------------------------------------------------- penulis (hanya yang dipakai: bingkai, heartbeat, enter room, ack)
fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}
fn put_tag(out: &mut Vec<u8>, num: u32, wt: u32) {
    put_varint(out, ((num << 3) | wt) as u64);
}
fn put_str(out: &mut Vec<u8>, num: u32, s: &str) {
    if s.is_empty() {
        return;
    }
    put_tag(out, num, 2);
    put_varint(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}
/// int64 yang bernilai teks; "0" tidak ditulis (aturan ts-proto)
fn put_i64s(out: &mut Vec<u8>, num: u32, s: &str) {
    let v: i64 = s.parse().unwrap_or(0);
    if v == 0 {
        return;
    }
    put_tag(out, num, 0);
    put_varint(out, v as u64);
}

/// WebcastPushFrame (seqId/service/method "0" dan headers kosong tidak ditulis)
pub fn push_frame(log_id: &str, payload_type: &str, payload: &[u8]) -> Vec<u8> {
    let mut o = vec![];
    put_i64s(&mut o, 2, log_id);
    put_str(&mut o, 6, "pb");
    put_str(&mut o, 7, payload_type);
    if !payload.is_empty() {
        put_tag(&mut o, 8, 2);
        put_varint(&mut o, payload.len() as u64);
        o.extend_from_slice(payload);
    }
    o
}
pub fn heartbeat_payload(room_id: &str, seq: u64) -> Vec<u8> {
    let mut o = vec![];
    put_i64s(&mut o, 1, room_id);
    put_i64s(&mut o, 2, &seq.to_string());
    o
}
pub fn enter_room_payload(room_id: &str, enter_unique_id: &str) -> Vec<u8> {
    let mut o = vec![];
    put_i64s(&mut o, 1, room_id);
    put_i64s(&mut o, 4, "12"); // liveId
    put_str(&mut o, 5, "audience");
    put_i64s(&mut o, 8, enter_unique_id);
    put_str(&mut o, 9, "0"); // filterWelcomeMsg
    o
}
