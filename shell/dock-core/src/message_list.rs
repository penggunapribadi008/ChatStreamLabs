//! Antrean frame dan daftar yang tampil di Dock. Renderer memasok waktu monoton (ms).
use std::collections::VecDeque;

#[derive(Default)]
pub struct FrameQueue<T> {
    pending: VecDeque<T>,
    paused_until: Option<u64>,
    fallback_at: Option<u64>,
    window_start: u64,
    window_count: usize,
    suppress_until: Option<u64>,
}

impl<T> FrameQueue<T> {
    pub fn enqueue(&mut self, msg: T, now: u64) {
        self.pending.push_back(msg);
        if self.paused_until.is_none() { self.fallback_at.get_or_insert(now + 100); }
    }

    /// Saat Some, jadwalkan frame berikut dan timer cadangan; pemicu pertama menguras satu batch.
    pub fn fallback_at(&self) -> Option<u64> { self.fallback_at }
    pub fn resume_at(&self) -> Option<u64> { self.paused_until }
    pub fn suppress_animation(&self, now: u64) -> bool { self.suppress_until.is_some_and(|t| t > now) }

    /// Setelah melepas pause, pemanggil langsung menjalankan flush seperti window.__pause(false).
    pub fn pause(&mut self, now: u64, paused: bool) {
        self.paused_until = paused.then_some(now + 30000);
    }

    pub fn flush(&mut self, now: u64, all: bool, max: usize, booting: bool) -> Vec<T> {
        self.fallback_at = None;
        if self.paused_until.is_some_and(|t| now >= t) { self.paused_until = None; }
        if self.pending.is_empty() || (!all && self.paused_until.is_some()) { return Vec::new(); }
        let limit = if max == 0 {300} else {max};
        self.pending.drain(..self.pending.len().saturating_sub(limit));
        let n = if all {self.pending.len()} else {self.pending.len().min(40)};
        if !booting {
            if now.saturating_sub(self.window_start) > 1000 {
                self.window_start = now;
                self.window_count = 0;
            }
            self.window_count += n;
            if self.window_count >= 8 {self.suppress_until = Some(now + 2000);}
        }
        let batch = self.pending.drain(..n).collect();
        if !self.pending.is_empty() && self.paused_until.is_none() { self.fallback_at = Some(now + 100); }
        batch
    }
}

pub fn trim<T>(rows: &mut VecDeque<T>, top: bool, max: usize) {
    if top { rows.truncate(max); }
    else { rows.drain(..rows.len().saturating_sub(max)); }
}

pub fn put<T>(rows: &mut VecDeque<T>, row: T, top: bool, max: usize) {
    if top {rows.push_front(row);} else {rows.push_back(row);}
    trim(rows, top, max);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overflowing_backlog_keeps_latest_before_splitting_frames() {
        let mut q = FrameQueue::default();
        for id in 0..100 { q.enqueue(id, 10000); }
        assert_eq!(q.fallback_at(), Some(10100));
        assert_eq!(q.flush(10016,false,50,false),(50..90).collect::<Vec<_>>());
        assert_eq!(q.flush(10032,false,50,false),(90..100).collect::<Vec<_>>());
        assert_eq!(q.fallback_at(),None);
        assert!(q.suppress_animation(12031));
        assert!(!q.suppress_animation(12032));
    }
    #[test]
    fn pause_buffers_until_release_or_deadline_and_history_can_force_flush() {
        let mut q=FrameQueue::default();
        q.pause(5000,true);
        q.enqueue(1,5001);
        assert!(q.flush(34999,false,20,false).is_empty());
        assert_eq!(q.flush(35000,false,20,false),[1]);
        q.pause(40000,true);
        for i in 0..50 { q.enqueue(i,40000); }
        assert_eq!(q.flush(40001,true,100,true).len(),50);
        assert_eq!(q.resume_at(),Some(70000));
        assert!(!q.suppress_animation(40001));
    }
    #[test]
    fn top_and_bottom_keep_the_newest_rows() {
        for top in [true,false] {
            let mut rows=VecDeque::new();
            for id in 0..10 { put(&mut rows,id,top,3); }
            assert_eq!(rows,if top {[9,8,7]} else {[7,8,9]});
            trim(&mut rows,top,1);
            assert_eq!(rows,[9]);
            trim(&mut rows,top,0);
            assert!(rows.is_empty());
        }
    }
}
