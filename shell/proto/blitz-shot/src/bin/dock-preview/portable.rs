// Backend minifb untuk sistem selain Windows.
use minifb::{Key, KeyRepeat, Window, WindowOptions};
pub const CLEAR_CSS: &str = "";
pub struct Display {
    window: Window,
    buffer: Vec<u32>,
    w: usize,
    h: usize,
    top: bool,
}
impl Display {
    pub fn new(title: &str, w: usize, h: usize) -> Result<Self, minifb::Error> {
        let mut window = Window::new(
            title,
            w,
            h,
            WindowOptions {
                resize: true,
                ..WindowOptions::default()
            },
        )?;
        window.set_target_fps(60);
        Ok(Self {
            window,
            buffer: vec![0; w * h],
            w,
            h,
            top: false,
        })
    }
    pub fn open(&self) -> bool {
        self.window.is_open() && !self.window.is_key_down(Key::Escape)
    }
    pub fn pump(&mut self) {
        let _ = self.window.update_with_buffer(&self.buffer, self.w, self.h);
        if self.window.is_key_pressed(Key::F6, KeyRepeat::No) {
            self.top = !self.top;
            self.window.topmost(self.top);
        }
    }
    pub fn clear(&self) -> bool {
        false
    }
    pub fn size(&self) -> (usize, usize) {
        self.window.get_size()
    }
    pub fn set_title(&mut self, s: &str) {
        self.window.set_title(s);
    }
    pub fn filter_key(&self) -> bool {
        self.window.is_key_pressed(Key::F8, KeyRepeat::No)
    }
    pub fn offset(&self, old: usize, max: usize, top: bool) -> usize {
        if self.window.is_key_down(Key::End) {
            return 0;
        }
        if self.window.is_key_down(Key::Home) {
            return max;
        }
        let d = self
            .window
            .get_scroll_wheel()
            .map_or(0, |(_, y)| y.round() as isize * 3);
        old.saturating_add_signed(if top { -d } else { d }).min(max)
    }
    pub fn present(&mut self, pixels: Vec<u32>, w: usize, h: usize) {
        self.buffer = pixels;
        self.w = w;
        self.h = h;
    }
}
