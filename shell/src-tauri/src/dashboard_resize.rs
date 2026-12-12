//! Windows Dashboard only. Keep WebView2 at a stable size throughout a mouse drag.
use super::{
    GetAsyncKeyState, GetCursorPos, GetWindowRect, Pt, Rect, SetWindowPos, SWP_NOACTIVATE,
    SWP_NOZORDER,
};
use std::cell::Cell;

type Proc = unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;
#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(h: isize, f: Proc, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(h: isize, f: Proc, id: usize) -> i32;
    fn DefSubclassProc(h: isize, msg: u32, w: usize, l: isize) -> isize;
}
#[link(name = "user32")]
extern "system" {
    fn SetCapture(h: isize) -> isize;
    fn ReleaseCapture() -> i32;
    fn GetCapture() -> isize;
    fn GetDpiForWindow(h: isize) -> u32;
    fn IsZoomed(h: isize) -> i32;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        owner: isize,
        menu: isize,
        instance: isize,
        param: *const std::ffi::c_void,
    ) -> isize;
    fn DestroyWindow(h: isize) -> i32;
}
const WM_NCLBUTTONDOWN: u32 = 0xa1;
const WM_MOUSEMOVE: u32 = 0x200;
const WM_LBUTTONUP: u32 = 0x202;
const WM_CAPTURECHANGED: u32 = 0x215;
const WM_CANCELMODE: u32 = 0x1f;
const WM_NCDESTROY: u32 = 0x82;
const WM_KEYDOWN: u32 = 0x100;
const WM_SHOWWINDOW: u32 = 0x18;

pub fn install(hwnd: isize) -> bool {
    unsafe { SetWindowSubclass(hwnd, procedure, 1, 0) != 0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds(i32, i32, i32, i32);
impl Bounds {
    // HTLEFT through HTBOTTOMRIGHT. Anchor the opposite side at minimum size.
    fn resize(self, hit: usize, dx: i32, dy: i32, dpi: i32) -> Self {
        let Self(mut l, mut t, mut r, mut b) = self;
        let min_w = (860 * dpi + 95) / 96;
        let min_h = (540 * dpi + 95) / 96;
        match hit {
            10 | 13 | 16 => l = (l + dx).min(r - min_w),
            11 | 14 | 17 => r = (r + dx).max(l + min_w),
            _ => {}
        }
        match hit {
            12..=14 => t = (t + dy).min(b - min_h),
            15..=17 => b = (b + dy).max(t + min_h),
            _ => {}
        }
        Self(l, t, r, b)
    }
}
#[derive(Clone, Copy)]
struct Drag {
    owner: isize,
    hit: usize,
    origin: Bounds,
    last: Bounds,
    x: i32,
    y: i32,
    dpi: i32,
    lines: [isize; 4],
}
// One Dashboard per UI thread. Never hold a borrow across reentrant Win32 calls.
thread_local! {static ACTIVE:Cell<Option<Drag>>=const {Cell::new(None)};}

unsafe fn clear(lines: [isize; 4]) {
    for line in lines {
        if line != 0 {
            DestroyWindow(line);
        }
    }
}

unsafe fn begin(h: isize, hit: usize) -> bool {
    let mut p = Pt { x: 0, y: 0 };
    GetCursorPos(&mut p) != 0 && begin_at(h, hit, p)
}
unsafe fn begin_at(h: isize, hit: usize, p: Pt) -> bool {
    let mut r = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if IsZoomed(h) != 0 || GetWindowRect(h, &mut r) == 0 {
        return false;
    }
    let origin = Bounds(r.left, r.top, r.right, r.bottom);
    let dpi = GetDpiForWindow(h).max(96) as i32;
    let mut lines = [0; 4];
    let class = [83u16, 84, 65, 84, 73, 67, 0]; // STATIC
    for i in 0..4 {
        // Owned, non-activating tool windows. WS_POPUP | SS_WHITERECT.
        lines[i] = CreateWindowExW(
            0x08000080,
            class.as_ptr(),
            std::ptr::null(),
            0x80000006,
            0,
            0,
            0,
            0,
            h,
            0,
            0,
            std::ptr::null(),
        );
        if lines[i] == 0 {
            clear(lines);
            return false;
        }
    }
    SetCapture(h);
    if GetCapture() != h {
        clear(lines);
        return false;
    }
    ACTIVE.set(Some(Drag {
        owner: h,
        origin,
        last: origin,
        hit,
        x: p.x,
        y: p.y,
        dpi,
        lines,
    }));
    true
}
unsafe fn finish(d: Drag, commit: bool) {
    ACTIVE.set(None);
    if GetCapture() == d.owner {
        ReleaseCapture();
    }
    clear(d.lines);
    if commit && d.last != d.origin {
        let Bounds(l, t, r, b) = d.last;
        SetWindowPos(
            d.owner,
            0,
            l,
            t,
            r - l,
            b - t,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

unsafe extern "system" fn procedure(
    h: isize,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    _: usize,
) -> isize {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(h, procedure, id);
    }
    if let Some(mut d) = ACTIVE.get().filter(|d| d.owner == h) {
        match msg {
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                let mut p = Pt { x: 0, y: 0 };
                let prev = d.last;
                if GetCursorPos(&mut p) != 0 {
                    d.last = d.origin.resize(d.hit, p.x - d.x, p.y - d.y, d.dpi);
                }
                if msg == WM_LBUTTONUP || w & 1 == 0 {
                    finish(d, true);
                } else if prev != d.last {
                    ACTIVE.set(Some(d));
                    let Bounds(x, y, r, b) = d.last;
                    let n = (2 * d.dpi + 48) / 96;
                    let sides = [
                        (x, y, r - x, n),
                        (x, b - n, r - x, n),
                        (x, y, n, b - y),
                        (r - n, y, n, b - y),
                    ];
                    for (line, (a, c, width, height)) in d.lines.into_iter().zip(sides) {
                        SetWindowPos(
                            line,
                            0,
                            a,
                            c,
                            width,
                            height,
                            SWP_NOACTIVATE | SWP_NOZORDER | 0x40,
                        );
                    }
                }
                return 0;
            }
            WM_KEYDOWN if w == 27 => {
                finish(d, false);
                return 0;
            }
            WM_CAPTURECHANGED | WM_CANCELMODE | WM_NCDESTROY => finish(d, false),
            WM_SHOWWINDOW if w == 0 => finish(d, false),
            _ => {}
        }
    } else if msg == WM_NCLBUTTONDOWN
        && (10..=17).contains(&w)
        && ACTIVE.get().is_none()
        && GetAsyncKeyState(1) < 0
        && begin(h, w)
    {
        return 0;
    }
    DefSubclassProc(h, msg, w, l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_edges_and_corners() {
        let start = Bounds(-1200, 20, -100, 720);
        for (hit, expected) in (10..=17).zip([
            Bounds(-1190, 20, -100, 720),
            Bounds(-1200, 20, -90, 720),
            Bounds(-1200, 40, -100, 720),
            Bounds(-1190, 40, -100, 720),
            Bounds(-1200, 40, -90, 720),
            Bounds(-1200, 20, -100, 740),
            Bounds(-1190, 20, -100, 740),
            Bounds(-1200, 20, -90, 740),
        ]) {
            assert_eq!(start.resize(hit, 10, 20, 96), expected);
        }
    }
    #[test]
    fn scaled_minimum() {
        let start = Bounds(0, 0, 1800, 1000);
        assert_eq!(
            start.resize(13, 2000, 2000, 144),
            Bounds(510, 190, 1800, 1000)
        );
        assert_eq!(start.resize(17, -2000, -2000, 120), Bounds(0, 0, 1075, 675));
    }

    #[test]
    fn hidden_window_cancel_and_commit() {
        extern "system" {
            fn SendMessageW(hwnd: isize, msg: u32, w: usize, l: isize) -> isize;
            fn IsWindow(hwnd: isize) -> i32;
        }
        unsafe {
            let class = [83u16, 84, 65, 84, 73, 67, 0];
            let h = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0x80000000,
                0,
                0,
                1100,
                700,
                0,
                0,
                0,
                std::ptr::null(),
            );
            assert_ne!(h, 0);
            assert!(install(h));
            let mut rect = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            for cancel in [true, false] {
                assert!(begin_at(h, 12, Pt { x: 500, y: 0 }));
                let mut d = ACTIVE.get().unwrap();
                d.last = Bounds(0, -50, 1100, 700);
                ACTIVE.set(Some(d));
                if cancel {
                    SendMessageW(h, WM_CANCELMODE, 0, 0);
                } else {
                    finish(d, true);
                }
                assert!(ACTIVE.get().is_none());
                assert_ne!(GetCapture(), h);
                assert!(d.lines.iter().all(|line| IsWindow(*line) == 0));
                assert_ne!(GetWindowRect(h, &mut rect), 0);
                assert_eq!(rect.top, if cancel { 0 } else { -50 });
                assert_eq!(rect.bottom, 700);
            }
            DestroyWindow(h);
        }
    }
}
