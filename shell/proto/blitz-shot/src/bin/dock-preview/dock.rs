use chrono::{Local, TimeZone};
use dock_core::{
    activity, chat, defaults,
    dock_style::{DockStyle, Properties, WindowState},
    header::{elapsed, Platforms},
    notifications::Notifications,
};
use serde_json::{Map, Value};
use std::collections::VecDeque;
use std::fmt::Write;

const CSS: &str = include_str!("../../../../../../src/ui/style.css");

struct Row {
    platform: String,
    html: String,
    sample: bool,
    expires: Option<i64>,
}

pub struct Dock {
    saved: Value,
    settings: Map<String, Value>,
    platforms: Platforms,
    viewers: Value,
    likes: Value,
    since: Option<i64>,
    rows: VecDeque<Row>,
    notifications: Notifications,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            saved: Value::Null,
            settings: defaults::cur_dock(&Value::Null),
            platforms: Platforms::default(),
            viewers: Value::Null,
            likes: Value::Null,
            since: None,
            rows: VecDeque::new(),
            notifications: Notifications::default(),
        }
    }
}

fn attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn style(vars: &Properties) -> String {
    let mut out = String::new();
    for (k, v) in vars {
        let _ = write!(out, "{k}:{v};");
    }
    attr(&out)
}

impl Dock {
    pub fn max_offset(&self) -> usize {
        self.rows.len().saturating_sub(1)
    }
    fn limit(&self) -> usize {
        self.settings["max"].as_u64().unwrap_or(300) as usize
    }

    fn trim(&mut self) {
        let extra = self.rows.len().saturating_sub(self.limit());
        self.rows.drain(..extra);
    }

    fn add(&mut self, msg: &Value, now: i64) {
        let p = msg["p"].as_str().unwrap_or("");
        if !self.platforms.filters().contains(&p) {
            return;
        }
        let sample = msg["sample"] == true;
        let (html, expires) = if msg["kind"].as_str().is_some_and(|v| !v.is_empty()) {
            self.notifications.receive(now, msg, &self.settings, false);
            let Some(card) = activity::dock_activity(msg, &self.settings, now, false, false).card
            else {
                return;
            };
            let expires = card.remove_at_ms();
            (card.html, expires)
        } else {
            if !chat::visible(msg, &self.settings) {
                return;
            }
            let ts = msg["t"].as_i64().unwrap_or(now);
            let offset = Local
                .timestamp_millis_opt(ts)
                .single()
                .map_or(0, |t| i64::from(t.offset().local_minus_utc() / 60));
            let fade = self.settings["fade"].as_f64().unwrap_or(0.0);
            let hold = if !msg["sc"].is_null() {
                let k = match p {
                    "twitch" => "twBitsHold",
                    "kick" => "kkKicksHold",
                    _ => "ytScHold",
                };
                self.settings
                    .get(k)
                    .and_then(Value::as_f64)
                    .filter(|n| *n > 0.0)
                    .unwrap_or(3.0)
            } else {
                1.0
            };
            let end = (!sample && fade > 0.0).then(|| {
                now.saturating_add((fade * hold * 1000.0) as i64)
                    .saturating_add(450)
            });
            (chat::build_chat(msg, &self.settings, offset), end)
        };
        self.rows.push_back(Row {
            platform: p.into(),
            html,
            sample,
            expires,
        });
        self.trim();
    }

    pub fn apply(&mut self, event: &Value, now: i64) {
        let d = &event["data"];
        match event["type"].as_str().unwrap_or("") {
            "init" => {
                *self = Self::default();
                self.saved = d["settings"].clone();
                self.settings = defaults::cur_dock(&self.saved["dock"]);
                self.platforms.update(&d["cfg"]["enabled"]);
                self.viewers = d["viewers"].clone();
                self.likes = d["likes"].clone();
                self.since = d["since"].as_i64();
                let fade = self.settings["fade"].as_f64().unwrap_or(0.0);
                let cutoff = now.saturating_sub(if fade > 0.0 {
                    (fade * 1000.0) as i64
                } else {
                    1_000_000_000_000
                });
                if let Some(history) = d["history"].as_array() {
                    let limit = self.limit();
                    let recent: Vec<_> = history
                        .iter()
                        .filter(|m| m["t"].as_i64().unwrap_or(0) > cutoff)
                        .rev()
                        .take(if limit == 0 { 300 } else { limit.min(300) })
                        .collect();
                    for msg in recent.into_iter().rev() {
                        self.add(msg, now);
                    }
                }
            }
            "msg"
                if d["target"]
                    .as_str()
                    .map_or(true, |s| s.is_empty() || s == "dock") =>
            {
                self.add(d, now)
            }
            "cfg" => {
                self.platforms.update(&d["enabled"]);
                let enabled = self.platforms.filters();
                self.rows
                    .retain(|row| enabled.contains(&row.platform.as_str()));
            }
            "settings" => {
                self.saved = d.clone();
                self.settings = defaults::cur_dock(&d["dock"]);
                self.trim();
            }
            "draft" if d["view"] == "dock" => {
                self.settings = defaults::cur_dock(&d["values"]);
                self.trim();
            }
            "draftclear" => {
                self.settings = defaults::cur_dock(&self.saved["dock"]);
                self.rows.retain(|r| !r.sample);
                self.trim();
            }
            "sampleclear" => self.rows.retain(|r| !r.sample),
            "cmd" if d["name"] == "clear" => self.rows.clear(),
            "viewers" => self.viewers = d.clone(),
            "likes" => self.likes = d.clone(),
            "since" => self.since = d["since"].as_i64(),
            _ => {}
        }
    }

    pub fn html(&mut self, now: i64, offset: usize) -> String {
        self.notifications.advance(now);
        self.rows
            .retain(|r| r.expires.map_or(true, |end| end > now));
        let mut s = DockStyle::default();
        s.apply(
            &self.settings,
            &self.saved["global"],
            &WindowState {
                locked: false,
                pinned: false,
                preview: false,
                booting: false,
                filter: "all",
            },
        );
        let header = self
            .platforms
            .header(&self.viewers, &self.likes, &Value::Null);
        let top = self.settings["order"] == "top";
        let anchor = if top { "top" } else { "bottom" };
        let mut html = format!(
            r#"<!doctype html><html style="{}"><head><meta charset="utf-8"><style>{CSS}
#msgs{{position:absolute;{anchor}:0;width:100%}} body.dock #list{{position:absolute;inset:0 0 40px;overflow:hidden}} #cbl{{display:flex}} body.dock #app{{top:0;height:100vh}} body.dock #msgs{{margin:0;left:12px;right:12px;width:auto}} body{{background:#14151a}} .vchip{{display:flex;gap:5px}} .vchip.off{{display:none}}
</style></head><body class="{} noanim" style="{}"><div id="app"><div id="top">"#,
            style(&s.root),
            attr(&s.classes.join(" ")),
            style(&s.body)
        );
        for r in header.rows.iter().filter(|r| r.enabled) {
            let logo = chat::logo_of(r.platform);
            let label = match r.platform {
                "youtube" => "YouTube",
                "tiktok" => "TikTok",
                "twitch" => "Twitch",
                _ => "Kick",
            };
            let _ = write!(
                html,
                r#"<div class="vchip"><img src="{logo}" alt="{label}"><b>{}</b></div>"#,
                r.viewers
            );
        }
        let _ = write!(
            html,
            r#"<div class="vchip" id="tot"><small>Total penonton</small><b>{}</b></div></div><div id="lw"><div id="nt"><div id="ntj">"#,
            header.total
        );
        for c in self.notifications.joins() {
            html.push_str(&c.html);
        }
        html.push_str(r#"</div><div id="ntl">"#);
        if let Some(c) = self.notifications.like() {
            html.push_str(&c.html);
        }
        html.push_str(r#"</div></div><div id="list"><div id="msgs">"#);
        let end = self.rows.len() - offset.min(self.rows.len().saturating_sub(1));
        let visible = self.rows.iter().take(end);
        if top {
            for r in visible.rev() {
                html.push_str(&r.html);
            }
        } else {
            for r in visible {
                html.push_str(&r.html);
            }
        }
        html.push_str(r#"</div></div></div><div id="cbl">"#);
        if self.platforms.filters().contains(&"tiktok") {
            let _ = write!(html, r#"<div id="chl">♥ {}</div>"#, header.likes);
        }
        if let Some(t) = elapsed(now, self.since) {
            let _ = write!(html, r#"<div id="cts">{t}</div>"#);
        }
        html.push_str("</div></div></body></html>");
        html
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stream_reconnect_replaces_history_and_live_events_follow_settings() {
        let now = 1_800_000_000_000i64;
        let mut dock = Dock::default();
        let init = json!({"type":"init","data":{"settings":{"dock":{"max":3},"global":{}},
            "history":[{"p":"youtube","t":now,"text":"baris awal","name":"A"}],
            "viewers":{"youtube":12,"tiktok":3},"likes":{"tiktok":1234}}});
        dock.apply(&init, now);
        let first = dock.html(now, 0);
        assert!(
            first.contains("baris awal") && first.contains("<b>15</b>") && first.contains("1.234")
        );
        for (p, text, target) in [
            ("youtube", "pesan baru", "dock"),
            ("youtube", "bukan dock", "overlay"),
            ("kick", "nonaktif", "dock"),
        ] {
            dock.apply(&json!({"type":"msg","data":{"p":p,"text":text,"name":"B","t":now,"target":target}}),now);
        }
        let live = dock.html(now, 0);
        assert!(
            live.contains("pesan baru")
                && !live.contains("bukan dock")
                && !live.contains("nonaktif")
        );
        dock.apply(
            &json!({"type":"cfg","data":{"enabled":{"youtube":false}}}),
            now,
        );
        assert!(dock.rows.is_empty());
        dock.apply(&init, now);
        assert_eq!(dock.rows.len(), 1);
        dock.apply(&json!({"type":"cmd","data":{"name":"clear"}}), now);
        assert!(dock.rows.is_empty());
    }

    #[test]
    fn expiry_and_notifications_are_advanced_without_new_messages() {
        let mut dock = Dock::default();
        dock.apply(
            &json!({"type":"settings","data":{"dock":{"fade":1,"ttJoin":true}}}),
            100000,
        );
        for data in [
            json!({"p":"tiktok","kind":"join","name":"Lina","t":100000}),
            json!({"p":"youtube","name":"Rani","text":"pesan singkat","t":100000}),
        ] {
            dock.apply(&json!({"type":"msg","data":data}), 100000);
        }
        let html = dock.html(101449, 0);
        assert!(html.contains("Lina") && html.contains("pesan singkat"));
        assert!(!dock.html(101450, 0).contains("pesan singkat"));
        assert!(!dock.html(106450, 0).contains("Lina"));
    }
}
