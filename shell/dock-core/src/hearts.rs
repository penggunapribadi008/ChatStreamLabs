//! Efek total like TikTok untuk renderer Dock. Jam memakai milidetik monoton.
const COLORS: [&str; 5] = ["#ff4d6d", "#ff6b8b", "#ff3b5c", "#ff8fa3", "#ff5c7a"];
pub const HEART_SVG: &str = r#"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/></svg>"#;

pub struct Heart {
    pub born_ms: u64,
    pub drift_px: i32,
    pub expires_ms: u64,
    pub style: String,
    pub size: f64,
    pub rgb: u32,
}

#[derive(Default)]
pub struct LikeEffect {
    active: Vec<Heart>,
    pending: usize,
    next_tick: Option<u64>,
    streak: u64,
    counter_text: String,
    reset_at: Option<u64>,
}

impl LikeEffect {
    pub fn hearts(&self) -> &[Heart] { &self.active }
    pub fn counter_visible(&self) -> bool { self.streak >= 2 }
    pub fn counter_text(&self) -> &str { &self.counter_text }

    /// Panggil setelah advance(now), saat menerima total like TikTok di Dock.
    pub fn receive(&mut self, now: u64, previous: Option<u64>, current: Option<u64>, preview: bool, enabled: bool) {
        let (Some(previous), Some(current)) = (previous, current) else { return };
        let delta = current.saturating_sub(previous);
        if preview || !enabled || delta == 0 || delta > 2000 || (previous == 0 && delta > 50) { return; }
        self.pending = (self.pending + delta.min(60) as usize).min(150);
        self.next_tick.get_or_insert(now + 70);
        self.streak += delta;
        self.reset_at = Some(now + 2000);
        self.counter_text.clear();
        self.counter_text.push('x');
        let digits = self.streak.to_string();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 { self.counter_text.push('.'); }
            self.counter_text.push(c);
        }
    }

    /// Majukan timer sebelum event atau frame. random() menghasilkan nilai di [0, 1).
    pub fn advance(&mut self, now: u64, mut random: impl FnMut() -> f64) {
        while let Some(at) = self.next_tick.filter(|&at| at <= now) {
            if self.pending == 0 {
                self.next_tick = None;
                break;
            }
            self.active.retain(|h| h.expires_ms > at);
            let batch = self.pending.div_ceil(14);
            self.pending -= batch;
            // #hrx juga dihitung dalam batas 90 anak elemen #hrt.
            for _ in 0..batch.min(89 - self.active.len()) {
                let duration = 1.8 + random() * 1.2;
                let size = 14.0 + random() * 10.0;
                let offset = (random() * 52.0 - 26.0 + 0.5).floor() as i32;
                let color = COLORS[(random() * 5.0) as usize];
                self.active.push(Heart {
                    born_ms: at,
                    size,
                    rgb: u32::from_str_radix(&color[1..], 16).expect("warna palet"),
                    drift_px: offset,
                    expires_ms: at + (duration * 1000.0 + 150.0) as u64,
                    style: format!("--hs:{size:.1}px;--hd:{duration:.2}s;--hx:{offset}px;--hc:{color}"),
                });
            }
            self.next_tick = Some(at + 70);
        }
        self.active.retain(|h| h.expires_ms > now);
        if self.reset_at.is_some_and(|at| at <= now) {
            self.streak = 0;
            self.reset_at = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_and_reconnect_do_not_start_effect() {
        let mut fx = LikeEffect::default();
        for (old,new) in [(None,Some(10)),(Some(0),Some(51)),(Some(100),Some(2101)),(Some(8),Some(7))] {
            fx.receive(0,old,new,false,true);
        }
        fx.advance(70, || 0.5);
        assert!(fx.hearts().is_empty());
        assert_eq!(fx.counter_text(),"");
    }

    #[test]
    fn queue_and_display_have_independent_limits() {
        let mut fx = LikeEffect::default();
        for _ in 0..3 { fx.receive(0,Some(1),Some(2001),false,true); }
        assert_eq!(fx.pending,150);
        assert_eq!(fx.counter_text(),"x6.000");
        fx.advance(1800, || 0.5);
        assert_eq!(fx.hearts().len(),89);
        fx.advance(2000, || 0.5);
        assert!(!fx.counter_visible());
        fx.advance(10000, || 0.5);
        assert!(fx.hearts().is_empty());
    }
}
