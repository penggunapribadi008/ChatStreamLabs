// dock-render <pengaturan.json> <pesan.json> [selisih-menit-dari-UTC]  -> larik JSON berisi HTML tiap pesan chat yang tampil (untuk tes kesamaan dengan app.js)
use dock_core::{chat, defaults};
use serde_json::{json, Value};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let settings: Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let msgs: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&a[2]).unwrap()).unwrap();
    let off: i64 = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(0);
    let s = defaults::cur_dock(&settings);
    let out: Vec<Value> = msgs.iter().filter(|m| !chat_kind(m)).filter(|m| chat::visible(m, &s)).map(|m| json!(chat::build_chat(m, &s, off))).collect();
    println!("{}", Value::Array(out));
}
fn chat_kind(m: &Value) -> bool {
    m.get("kind").map(|k| !k.is_null() && k != &json!("") && k != &json!(0) && k != &json!(false)).unwrap_or(false)
}
