//! Memutar urutan event dan jam untuk tests/notification-parity.js.
use dock_core::{defaults, notifications::{Card, Notifications}};
use serde_json::{json, Value};
use std::io;

fn snapshot(card: &Card, now: i64) -> Value {
    json!({"html":card.html, "out":card.fading(now)})
}

fn main() {
    let steps: Vec<Value> = serde_json::from_reader(io::stdin().lock()).unwrap();
    let mut state = Notifications::default();
    let mut frames = Vec::new();
    for step in steps {
        let now = step["at"].as_i64().unwrap();
        if let Some(message) = step.get("m") {
            let settings = defaults::cur_dock(&step["settings"]);
            state.receive(now, message, &settings, step["replay"] == true);
        } else {
            state.advance(now);
        }
        frames.push(json!({
            "joins":state.joins().iter().map(|c| snapshot(c, now)).collect::<Vec<_>>(),
            "like":state.like().map(|c| snapshot(c, now))
        }));
    }
    println!("{}", json!(frames));
}
