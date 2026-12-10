//! Snapshot efek hati untuk tes pembanding app.js.
use dock_core::hearts::{LikeEffect, HEART_SVG};
use serde_json::{json, Value};
use std::io;

fn main() {
    let events: Vec<Value> = serde_json::from_reader(io::stdin().lock()).unwrap();
    let mut effect = LikeEffect::default();
    let mut seed = 7u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(seed) / 4294967296.0
    };
    let mut frames = Vec::new();
    for event in events {
        let now = event["at"].as_u64().unwrap();
        effect.advance(now, &mut random);
        if event.get("current").is_some() {
            effect.receive(now,event["previous"].as_u64(),event["current"].as_u64(),
                event["preview"] == true,event["enabled"] != false);
        }
        let styles: Vec<_> = effect.hearts().iter().map(|h| &h.style).collect();
        frames.push(json!({"styles":styles,"text":effect.counter_text(),"visible":effect.counter_visible()}));
    }
    println!("{}",json!({"frames":frames,"svg":HEART_SVG}));
}
