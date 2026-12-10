//! Notifikasi yang tampil di bawah bilah penonton TikTok. Waktu dalam milidetik Unix.
use crate::activity::{notification_card, number};
use crate::chat::{s_of, truthy};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};

const JOIN_GAP: i64 = 800;
const HOLD: i64 = 6000;
const FADE: i64 = 450;
const NAME_GAP: i64 = 15000;

pub struct Card {
    pub html: String,
    shown: i64,
}

impl Card {
    pub fn fading(&self, now: i64) -> bool { now - self.shown >= HOLD }
    fn visible(&self, now: i64) -> bool { now - self.shown < HOLD + FADE }
}

#[derive(Default)]
pub struct Notifications {
    joins: VecDeque<Card>,
    like: Option<Card>,
    pending: VecDeque<(String, usize)>,
    next_join: Option<i64>,
    last_join: i64,
    last_like: HashMap<String, i64>,
    totals: HashMap<String, f64>,
}

impl Notifications {
    pub fn joins(&self) -> &VecDeque<Card> { &self.joins }
    pub fn like(&self) -> Option<&Card> { self.like.as_ref() }

    fn show_join(&mut self, html: String, limit: usize, time: i64) {
        self.joins.push_front(Card { html, shown: time });
        self.joins.truncate(limit);
        self.last_join = time;
    }

    /// Memajukan jam renderer, termasuk saat tidak ada pesan masuk.
    pub fn advance(&mut self, now: i64) {
        while let Some(due) = self.next_join.filter(|t| *t <= now) {
            if let Some((html, limit)) = self.pending.pop_front() {
                self.show_join(html, limit, due);
            }
            self.next_join = (!self.pending.is_empty()).then_some(due + JOIN_GAP);
        }
        self.joins.retain(|c| c.visible(now));
        if self.like.as_ref().is_some_and(|c| !c.visible(now)) { self.like = None; }
    }

    pub fn receive(&mut self, now: i64, m: &Value, s: &Map<String, Value>, replay: bool) {
        self.advance(now);
        if replay || m["p"] != "tiktok" || (truthy(m.get("t")) && now as f64 - number(&m["t"]) > 15_000.0) { return; }
        match m["kind"].as_str() {
            Some("join") if truthy(s.get("ttJoin")) => {
                let html = notification_card(m, s, "join", "ttJoin");
                let limit = s.get("ttJoinMax").map(number).unwrap_or(1.0).round().clamp(1.0, 3.0) as usize;
                let elapsed = now - self.last_join;
                if self.next_join.is_none() && elapsed >= JOIN_GAP {
                    self.show_join(html, limit, now);
                } else {
                    self.pending.push_back((html, limit));
                    if self.pending.len() > 3 { self.pending.pop_front(); }
                    self.next_join.get_or_insert(now + (JOIN_GAP - elapsed).max(50));
                }
            }
            Some("like") if truthy(s.get("ttLike")) => self.receive_like(now, m, s),
            _ => {}
        }
    }

    fn receive_like(&mut self, now: i64, m: &Value, s: &Map<String, Value>) {
        if self.last_like.len() > 2000 { self.last_like.retain(|_, t| now - *t <= NAME_GAP); }
        if self.totals.len() > 5000 { self.totals.clear(); }
        let fallback = [json!([m["name"], m["n"], m["tot"]])];
        let rows = m["list"].as_array().filter(|l| !l.is_empty()).map(Vec::as_slice).unwrap_or(&fallback);
        let mut selected = None;
        for row in rows {
            let name = if truthy(row.get(0)) { s_of(row.get(0)) } else { "?".into() };
            let mut total = number(&row[2]);
            if row[2].is_null() {
                let entry = self.totals.entry(name.clone()).or_default();
                let n = number(&row[1]);
                *entry += if n == 0.0 { 1.0 } else { n };
                total = *entry;
            }
            if selected.is_none() && now - self.last_like.get(&name).copied().unwrap_or(0) >= NAME_GAP {
                selected = Some((name, if total == 0.0 { 1.0 } else { total }));
            }
        }
        if let Some((name, total)) = selected {
            self.last_like.insert(name.clone(), now);
            let mut card = m.clone();
            card["name"] = json!(name);
            card["n"] = json!(total);
            self.like = Some(Card { html: notification_card(&card, s, "like", "ttLike"), shown: now });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::cur_dock;

    #[test]
    fn burst_retains_three_latest_pending_joins() {
        let mut state = Notifications::default();
        let s = cur_dock(&json!({"ttJoinMax":3}));
        for (i, name) in ["A","B","C","D","E"].iter().enumerate() {
            state.receive(100_000 + i as i64, &json!({"p":"tiktok","kind":"join","name":name}), &s, false);
        }
        state.advance(102_400);
        assert_eq!(state.joins.len(), 3);
        for (c, name) in state.joins.iter().zip(["E","D","C"]) {
            assert!(c.html.contains(&format!("<b>{name}</b>")));
        }
        state.advance(108_400);
        assert!(state.joins.front().unwrap().fading(108_400));
        state.advance(108_850);
        assert!(state.joins.is_empty());
    }

    #[test]
    fn suppressed_likes_still_contribute_to_per_user_total() {
        let mut state = Notifications::default();
        let s = cur_dock(&json!({"ttLike":true}));
        let m = json!({"p":"tiktok","kind":"like","name":"A","n":3});
        for time in [100_000, 101_000, 115_000] { state.receive(time, &m, &s, false); }
        assert!(state.like().unwrap().html.contains("menyukai live ×9"));
    }
}
