use dock_core::{activity::dock_activity, defaults::cur_dock};
use serde_json::{json, Value};

fn main() {
    let cases: Vec<Value> = serde_json::from_reader(std::io::stdin().lock()).unwrap();
    let frames: Vec<_> = cases.iter().map(|c| {
        let out = dock_activity(&c["m"], &cur_dock(&c["settings"]), c["now"].as_i64().unwrap(),
            c["preview"] == true, c["replay"] == true);
        json!({
            "card": out.card.map(|card| json!({"html":card.html,"images":card.image_sources,
                "fade":card.fade_at_ms,"remove":card.remove_at_ms()})),
            "post": out.post.map(|p| json!([p.path,p.body]))
        })
    }).collect();
    println!("{}", json!(frames));
}
