use chrono::{Local, TimeZone};
use dock_core::{
    activity, chat, defaults,
    dock_style::{DockStyle, Properties, WindowState},
    header::{elapsed, Platforms},
    hearts::{LikeEffect, HEART_SVG},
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
    entered: Option<i64>,
    expires: Option<i64>,
    images: Vec<String>,
}

impl Row {
    fn write_content(&self, out: &mut String, failed: &impl Fn(&str) -> bool) {
        let Some(first) = self.images.first() else {
            out.push_str(&self.html);
            return;
        };
        if !failed(first) {
            out.push_str(&self.html);
            return;
        }
        let tag = |url: &str| {
            format!(
                r#"<img alt="" referrerpolicy="no-referrer" src="{}">"#,
                attr(url)
            )
        };
        let replacement = self
            .images
            .iter()
            .skip(1)
            .find(|u| !failed(u))
            .map(|u| tag(u))
            .unwrap_or_else(|| "🎁".into());
        out.push_str(&self.html.replacen(&tag(first), &replacement, 1));
    }
    fn write(&self, out: &mut String, failed: &impl Fn(&str) -> bool, now: i64, animation: &str) {
        let elapsed = self
            .entered
            .map_or(i64::MAX, |entered| now.saturating_sub(entered));
        let duration = match animation {
            "auto" | "slide" | "zoom" => 350,
            "fade" => 800,
            "bounce" => 600,
            "flip" => 500,
            "glitch" => 450,
            "type" => 900,
            _ => 0,
        };
        if elapsed >= duration {
            self.write_content(out, failed);
            return;
        }

        let t = elapsed.max(0) as f64 / duration as f64;
        let k = ease_out(t);
        let transform = match animation {
            "auto" | "slide" => format!("translateX({:.1}px)", -40. * (1. - k)),
            "zoom" => format!("scale({:.3})", 0.5 + 0.5 * k),
            "flip" => format!("scaleY({:.3})", k),
            "bounce" => {
                let y = if t < 0.6 {
                    40. - 48. * t / 0.6
                } else if t < 0.8 {
                    -8. + 11. * (t - 0.6) / 0.2
                } else {
                    3. * (1. - (t - 0.8) / 0.2)
                };
                format!("translateY({y:.1}px)")
            }
            "glitch" => format!("translateX({}px)", [-8, 6, -4, 0][(t * 4.) as usize]),
            _ => "none".into(),
        };
        let opacity = if animation == "type" {
            ease_out((t * 4.5).min(1.))
        } else {
            k
        };
        let _ = write!(
            out,
            r#"<div style="opacity:{opacity:.3};transform:{transform}">"#
        );
        self.write_content(out, failed);
        out.push_str("</div>");
    }
}

// CSS ease-out = cubic-bezier(0,0,.58,1).
fn ease_out(x: f64) -> f64 {
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..12 {
        let t = (lo + hi) * 0.5;
        if 3. * (1. - t) * t * t * 0.58 + t * t * t < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = (lo + hi) * 0.5;
    t * t * (3. - 2. * t)
}

pub struct Dock {
    saved: Value,
    settings: Map<String, Value>,
    platforms: Platforms,
    status: Value,
    viewers: Value,
    likes: Value,
    since: Option<i64>,
    rows: VecDeque<Row>,
    notifications: Notifications,
    hearts: LikeEffect,
    seed: u32,
    filter: String,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            saved: Value::Null,
            settings: defaults::cur_dock(&Value::Null),
            platforms: Platforms::default(),
            status: Value::Null,
            viewers: Value::Null,
            likes: Value::Null,
            since: None,
            rows: VecDeque::new(),
            notifications: Notifications::default(),
            hearts: LikeEffect::default(),
            seed: 7,
            filter: "all".into(),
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
        self.rows
            .iter()
            .filter(|r| self.filter == "all" || r.platform == self.filter)
            .count()
            .saturating_sub(1)
    }
    pub fn top(&self) -> bool {
        self.settings["order"] == "top"
    }
    #[cfg(windows)]
    pub fn can_send(&self) -> bool {
        self.saved["global"]["sendOn"] == true
    }
    #[cfg(windows)]
    pub fn send_filter(&self) -> &str {
        &self.filter
    }
    #[cfg(windows)]
    pub fn send_targets(&self) -> Vec<&'static str> {
        self.platforms
            .filters()
            .into_iter()
            .filter(|p| {
                *p != "all"
                    && (self.filter == *p
                        || (self.filter == "all"
                            && self.status[*p]
                                .as_str()
                                .is_some_and(|s| s.to_ascii_lowercase().starts_with("terhubung"))))
            })
            .collect()
    }

    pub fn next_filter(&mut self) {
        let options = self.platforms.filters();
        let index = options.iter().position(|p| *p == self.filter).unwrap_or(0);
        self.filter = options[(index + 1) % options.len()].into();
    }
    fn animate(&mut self, now: i64) {
        self.hearts.advance(now.max(0) as u64, || {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            f64::from(self.seed) / 4294967296.0
        });
    }
    fn limit(&self) -> usize {
        self.settings["max"].as_u64().unwrap_or(300) as usize
    }

    fn trim(&mut self) {
        let extra = self.rows.len().saturating_sub(self.limit());
        self.rows.drain(..extra);
    }

    fn add(&mut self, msg: &Value, now: i64, live: bool) {
        let p = msg["p"].as_str().unwrap_or("");
        if !self.platforms.filters().contains(&p) {
            return;
        }
        let sample = msg["sample"] == true;
        let (html, expires, images) = if msg["kind"].as_str().is_some_and(|v| !v.is_empty()) {
            self.notifications.receive(now, msg, &self.settings, false);
            let Some(card) = activity::dock_activity(msg, &self.settings, now, false, false).card
            else {
                return;
            };
            let expires = card.remove_at_ms();
            (card.html, expires, card.image_sources)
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
            (
                chat::build_chat(msg, &self.settings, offset),
                end,
                Vec::new(),
            )
        };
        self.rows.push_back(Row {
            platform: p.into(),
            html,
            sample,
            entered: live.then_some(now),
            expires,
            images,
        });
        self.trim();
    }

    pub fn apply(&mut self, event: &Value, now: i64) {
        let d = &event["data"];
        match event["type"].as_str().unwrap_or("") {
            "init" => {
                let previous_filter = std::mem::take(&mut self.filter);
                *self = Self::default();
                self.saved = d["settings"].clone();
                self.settings = defaults::cur_dock(&self.saved["dock"]);
                self.platforms.update(&d["cfg"]["enabled"]);
                self.filter = self.platforms.filter(&previous_filter).into();
                self.status = d["status"].clone();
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
                        self.add(msg, now, false);
                    }
                }
            }
            "msg"
                if d["target"]
                    .as_str()
                    .map_or(true, |s| s.is_empty() || s == "dock") =>
            {
                self.add(d, now, true)
            }
            "cfg" => {
                self.platforms.update(&d["enabled"]);
                self.filter = self.platforms.filter(&self.filter).into();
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
            "status" => self.status = d.clone(),
            "viewers" => self.viewers = d.clone(),
            "likes" => {
                self.animate(now);
                self.hearts.receive(
                    now.max(0) as u64,
                    self.likes["tiktok"].as_u64(),
                    d["tiktok"].as_u64(),
                    false,
                    self.settings["ttLikeHeart"] != false,
                );
                self.likes = d.clone();
            }
            "since" => self.since = d["since"].as_i64(),
            _ => {}
        }
    }

    pub fn html(&mut self, now: i64, offset: usize) -> String {
        self.view(now, offset, usize::MAX, "", |_| false)
    }

    pub fn view(
        &mut self,
        now: i64,
        offset: usize,
        max_rows: usize,
        extra_css: &str,
        failed: impl Fn(&str) -> bool,
    ) -> String {
        self.animate(now);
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
                filter: &self.filter,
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
{extra_css}</style></head><body class="{} noanim" style="{}"><div id="app"><div id="top">"#,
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
        let rows: Vec<_> = self
            .rows
            .iter()
            .filter(|r| self.filter == "all" || r.platform == self.filter)
            .collect();
        let end = rows.len() - offset.min(rows.len().saturating_sub(1));
        let visible = rows[end.saturating_sub(max_rows)..end].iter();
        let animation = if offset == 0 {
            self.settings["anim"].as_str().unwrap_or("slide")
        } else {
            "none"
        };
        if top {
            for r in visible.rev() {
                r.write(&mut html, &failed, now, animation);
            }
        } else {
            for r in visible {
                r.write(&mut html, &failed, now, animation);
            }
        }
        html.push_str(r#"</div></div></div><div id="cbl">"#);
        if self.platforms.filters().contains(&"tiktok") {
            let _ = write!(html, r#"<div id="chl">{HEART_SVG}{}</div>"#, header.likes);
        }
        if let Some(t) = elapsed(now, self.since) {
            let _ = write!(
                html,
                r#"<div id="cts"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></svg>{t}</div>"#
            );
        }
        if self.filter != "all" {
            let _ = write!(html, r#"<div class="vchip">Filter: {}</div>"#, self.filter);
        }
        html.push_str(r#"</div><div id="hrt">"#);
        if self.hearts.counter_visible() {
            let _ = write!(
                html,
                r#"<b id="hrx" class="on">{}</b>"#,
                self.hearts.counter_text()
            );
        }
        html.push_str("</div></div></body></html>");
        html
    }

    pub fn settle_entries(&mut self) {
        for row in &mut self.rows {
            row.entered = None;
        }
    }

    pub fn has_recent_entry(&self, now: i64) -> bool {
        self.rows
            .back()
            .and_then(|r| r.entered)
            .is_some_and(|t| now.saturating_sub(t) < 900)
    }

    pub fn has_hearts(&self) -> bool {
        !self.hearts.hearts().is_empty()
    }

    pub fn paint_hearts(&self, now: i64, pixels: &mut [u32], width: usize, height: usize) {
        for h in self.hearts.hearts() {
            let t = (now.max(0) as u64).saturating_sub(h.born_ms) as f64
                / (h.expires_ms - h.born_ms - 150) as f64;
            if t >= 1.0 {
                continue;
            }
            let (opacity, y, scale, dx) = if t < 0.12 {
                let k = ease_out(t / 0.12);
                (k, 14.0 * k, 0.4 + 0.6 * k, 0.)
            } else {
                let k = ease_out((t - 0.12) / 0.88);
                (1. - k, 14. + 166. * k, 1. - 0.1 * k, h.drift_px as f64 * k)
            };
            let size = (h.size * scale).max(1.);
            let left = width as f64 - 27. + dx - size / 2.;
            let bottom = height as f64 - 78. - y;
            let top = bottom - size;
            for py in (top.max(0.) as usize)..(bottom.ceil() as usize).min(height) {
                for px in (left.max(0.) as usize)..((left + size).ceil() as usize).min(width) {
                    let x = ((px as f64 + 0.5 - left) / size - 0.5) * 2.4;
                    let y = (0.55 - (py as f64 + 0.5 - top) / size) * 2.4;
                    if (x * x + y * y - 1.).powi(3) > x * x * y.powi(3) {
                        continue;
                    }
                    let dst = &mut pixels[py * width + px];
                    let alpha = (opacity * 255.) as u32;
                    let mix = |shift: u32| {
                        (((*dst >> shift) & 255) * (255 - alpha) + ((h.rgb >> shift) & 255) * alpha)
                            / 255
                    };
                    *dst = mix(16) << 16 | mix(8) << 8 | mix(0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn sending_follows_settings_connection_and_selected_platform() {
        use serde_json::json;
        let mut d = super::Dock::default();
        assert!(!d.can_send());
        d.apply(
            &json!({"type":"init","data":{"settings":{"global":{"sendOn":true}},
            "cfg":{"enabled":{"youtube":true,"tiktok":true,"kick":false}},
            "status":{"youtube":"Terhubung - OK","tiktok":"Menunggu","kick":"Terhubung"}}}),
            0,
        );
        assert!(d.can_send());
        assert_eq!(d.send_targets(), ["youtube"]);
        d.apply(&json!({"type":"status","data":{}}), 1);
        assert!(d.send_targets().is_empty());
        d.next_filter();
        assert_eq!(d.send_targets(), ["youtube"]);
        d.apply(
            &json!({"type":"cfg","data":{"enabled":{"youtube":false}}}),
            2,
        );
        assert_eq!(d.send_filter(), "all");
        d.apply(
            &json!({"type":"settings","data":{"global":{"sendOn":false}}}),
            3,
        );
        assert!(!d.can_send());
    }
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
    fn live_rows_animate_once_and_history_is_immediate() {
        let mut dock = Dock::default();
        let row = json!({"p":"youtube","name":"Rani","text":"halo","t":100000});
        dock.apply(
            &json!({"type":"init","data":{"history":[row.clone()]}}),
            100000,
        );
        assert!(!dock
            .html(100000, 0)
            .contains("transform:translateX(-40.0px)"));
        dock.apply(&json!({"type":"msg","data":row}), 100001);
        assert!(dock
            .html(100001, 0)
            .contains("transform:translateX(-40.0px)"));
        assert!(!dock
            .html(100401, 0)
            .contains("transform:translateX(-40.0px)"));
    }

    #[test]
    fn arrival_changes_visible_chat_pixels() {
        let mut dock = Dock::default();
        dock.apply(
            &json!({"type":"msg","data":{"p":"youtube","name":"Rani","text":"Chat baru"}}),
            100000,
        );
        let frames =
            [100000, 100175, 100400].map(|t| blitz_shot::raster(&dock.html(t, 0), 320, 480, 1.0));
        for pair in frames.windows(2) {
            let changes = pair[0]
                .chunks_exact(4)
                .zip(pair[1].chunks_exact(4))
                .skip(320 * 200)
                .filter(|(a, b)| a != b)
                .count();
            assert!(changes > 30, "animasi terlihat hanya pada {changes} piksel");
        }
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
    #[test]
    fn filter_gift_fallback_and_hearts_share_the_live_view() {
        let mut dock = Dock::default();
        dock.apply(&json!({"type":"init","data":{"likes":{"tiktok":50},"settings":{"dock":{"ttGift":true},"global":{}}}}),50000);
        let img = "https://p16.tiktokcdn.com/rose.image";
        dock.apply(&json!({"type":"msg","data":{"p":"tiktok","kind":"gift","name":"Lina","gift":"Rose","img":img,"t":50000}}),50000);
        let retry = dock.view(50000, 0, usize::MAX, "", |u| u == img);
        assert!(retry.contains("https://p16.tiktokcdn.com/rose.webp"));
        let fallback = dock.view(50000, 0, usize::MAX, "", |_| true);
        assert!(fallback.contains("🎁") && !fallback.contains("rose.image"));
        dock.next_filter();
        assert!(!dock.html(50000, 0).contains("Lina"));
        dock.next_filter();
        assert!(dock.html(50000, 0).contains("Lina"));
        dock.apply(&json!({"type":"likes","data":{"tiktok":54}}), 50001);
        let visible = dock.html(50141, 0);
        assert!(visible.contains("x4"));
        let mut first = vec![0; 300 * 400];
        dock.paint_hearts(50141, &mut first, 300, 400);
        assert!(first.iter().any(|&p| p != 0));
        dock.html(50500, 0);
        let mut later = vec![0; 300 * 400];
        dock.paint_hearts(50500, &mut later, 300, 400);
        assert_ne!(first, later);
        let expired = dock.html(55000, 0);
        assert!(!dock.has_hearts() && !expired.contains(">x4<"));
    }
}
