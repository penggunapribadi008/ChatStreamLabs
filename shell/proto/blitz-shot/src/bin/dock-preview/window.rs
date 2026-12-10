use std::{io, mem, ptr};
use winapi::shared::minwindef::*;
use winapi::shared::windef::*;
use winapi::um::{libloaderapi::GetModuleHandleW, wingdi::*, winuser::*};

const KEY_COLOR: u32 = 0x010002; // buffer 0x00RRGGBB
const HOTKEY: i32 = 17;
pub const CLEAR_CSS:&str="html,body.dock,body.dock #app,body.dock #top{background:#010002!important;border:0!important;box-shadow:none!important}";

#[derive(Default)]
struct State {
    open: bool,
    pixels: Vec<u32>,
    width: usize,
    height: usize,
    title: String,
    scroll: i32,
    end: bool,
    oldest: bool,
    filter: bool,
    top: bool,
    clear: bool,
    passthrough: bool,
    opacity: usize,
    hotkey: bool,
    submit: bool,
    composer_visible: bool,
}
const OPACITY: [u8; 4] = [255, 217, 166, 115];
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
unsafe fn label(hwnd: HWND, s: &State) {
    let mut title = s.title.clone();
    if s.top {
        title.push_str(" • di atas");
    }
    if s.passthrough {
        title.push_str(" • klik-tembus (Ctrl+Alt+F10 untuk kembali)");
    }
    SetWindowTextW(hwnd, wide(&title).as_ptr());
}
unsafe fn appearance(hwnd: HWND, s: &State) -> bool {
    let mut style = GetWindowLongW(hwnd, GWL_EXSTYLE);
    if s.passthrough {
        style |= WS_EX_TRANSPARENT as i32;
    } else {
        style &= !(WS_EX_TRANSPARENT as i32);
    }
    SetWindowLongW(hwnd, GWL_EXSTYLE, style);
    let key = ((KEY_COLOR & 0xff) << 16) | (KEY_COLOR & 0xff00) | (KEY_COLOR >> 16);
    SetLayeredWindowAttributes(
        hwnd,
        key,
        OPACITY[s.opacity],
        LWA_ALPHA | if s.clear { LWA_COLORKEY } else { 0 },
    ) != 0
}

unsafe fn paint(hwnd: HWND, dc: HDC, s: &State) {
    if !s.pixels.is_empty() {
        let mut info: BITMAPINFO = mem::zeroed();
        info.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = s.width as i32;
        info.bmiHeader.biHeight = -(s.height as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut r = mem::zeroed();
        GetClientRect(hwnd, &mut r);
        StretchDIBits(
            dc,
            0,
            0,
            r.right,
            (r.bottom - if s.composer_visible { 52 } else { 0 }).max(1),
            0,
            0,
            s.width as i32,
            s.height as i32,
            s.pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = &*(lp as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
    }
    let data = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    if data.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    match msg {
        WM_COMMAND if wp & 0xffff == 102 && wp >> 16 == BN_CLICKED as usize => {
            (*data).submit = true;
            return 0;
        }
        WM_CLOSE => {
            (*data).open = false;
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PRINTCLIENT => {
            paint(hwnd, wp as HDC, &*data);
            return 0;
        }
        WM_PAINT => {
            let mut ps = mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, dc, &*data);
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_MOUSEWHEEL => {
            (*data).scroll += ((wp >> 16) as i16) as i32;
            return 0;
        }
        WM_HOTKEY if (*data).hotkey && wp == HOTKEY as usize => {
            (*data).passthrough = !(*data).passthrough;
            if !appearance(hwnd, &*data) {
                (*data).passthrough = false;
                appearance(hwnd, &*data);
            }
            label(hwnd, &*data);
            return 0;
        }
        WM_KEYDOWN if lp & (1 << 30) == 0 => {
            match wp as i32 {
                VK_ESCAPE => (*data).open = false,
                VK_HOME => (*data).oldest = true,
                VK_END => (*data).end = true,
                VK_F8 => (*data).filter = true,
                VK_F6 => {
                    (*data).top = !(*data).top;
                    SetWindowPos(
                        hwnd,
                        if (*data).top {
                            HWND_TOPMOST
                        } else {
                            HWND_NOTOPMOST
                        },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE,
                    );
                    label(hwnd, &*data);
                }
                VK_F7 => {
                    (*data).opacity = ((*data).opacity + 1) % OPACITY.len();
                    appearance(hwnd, &*data);
                }
                VK_F9 => {
                    (*data).clear = !(*data).clear;
                    appearance(hwnd, &*data);
                }
                _ => return DefWindowProcW(hwnd, msg, wp, lp),
            }
            return 0;
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

struct Composer {
    edit: HWND,
    button: HWND,
    status: HWND,
    last: Option<(i32, i32, bool, bool, String)>,
}
impl Composer {
    unsafe fn new(parent: HWND) -> io::Result<Self> {
        let child = |class: &str, text: &str, id: usize, style: u32| {
            let hwnd = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | style,
                0,
                0,
                1,
                1,
                parent,
                id as HMENU,
                GetModuleHandleW(ptr::null()),
                ptr::null_mut(),
            );
            if hwnd.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(hwnd)
            }
        };
        let edit = child("EDIT", "", 101, WS_BORDER | ES_AUTOHSCROLL as u32)?;
        SendMessageW(edit, EM_SETLIMITTEXT.into(), 380, 0);
        Ok(Self {
            edit,
            button: child("BUTTON", "Kirim", 102, 0)?,
            status: child("STATIC", "", 103, SS_NOPREFIX as u32)?,
            last: None,
        })
    }
    fn layout(&mut self, parent: HWND, visible: bool, busy: bool, label: &str) {
        unsafe {
            let mut r = mem::zeroed();
            GetClientRect(parent, &mut r);
            let layout = (r.right, r.bottom, visible, busy, label.to_owned());
            if self.last.as_ref() == Some(&layout) {
                return;
            }
            self.last = Some(layout);
            let w = r.right.max(1);
            MoveWindow(self.edit, 0, (r.bottom - 52).max(0), (w - 76).max(1), 28, 1);
            MoveWindow(
                self.button,
                (w - 76).max(0),
                (r.bottom - 52).max(0),
                76,
                28,
                1,
            );
            MoveWindow(self.status, 0, (r.bottom - 24).max(0), w, 24, 1);
            SetWindowTextW(self.status, wide(label).as_ptr());
            SendMessageW(self.edit, EM_SETREADONLY.into(), busy as usize, 0);
            EnableWindow(self.button, (!busy) as i32);
            for h in [self.edit, self.button, self.status] {
                ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE });
            }
            InvalidateRect(parent, ptr::null(), 0);
        }
    }
}

pub struct Display {
    hwnd: HWND,
    state: Box<State>,
    shown: bool,
    composer: Composer,
}
impl Display {
    pub fn new(title: &str, w: usize, h: usize) -> io::Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let class = wide("CSLBlitzPreviewWindow");
            let mut wc: WNDCLASSW = mem::zeroed();
            wc.lpfnWndProc = Some(procedure);
            wc.hInstance = instance;
            wc.lpszClassName = class.as_ptr();
            wc.hCursor = LoadCursorW(ptr::null_mut(), IDC_ARROW);
            if RegisterClassW(&wc) == 0 && io::Error::last_os_error().raw_os_error() != Some(1410) {
                return Err(io::Error::last_os_error());
            }
            let mut s = Box::new(State {
                open: true,
                title: title.into(),
                ..State::default()
            });
            let mut r = RECT {
                left: 0,
                top: 0,
                right: w as i32,
                bottom: h as i32,
            };
            AdjustWindowRectEx(&mut r, WS_OVERLAPPEDWINDOW, 0, WS_EX_LAYERED);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED,
                class.as_ptr(),
                wide(title).as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                r.right - r.left,
                r.bottom - r.top,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                (&mut *s as *mut State).cast(),
            );
            if hwnd.is_null() {
                return Err(io::Error::last_os_error());
            }
            if !appearance(hwnd, &s) {
                let e = io::Error::last_os_error();
                DestroyWindow(hwnd);
                return Err(e);
            }
            s.hotkey = RegisterHotKey(
                hwnd,
                HOTKEY,
                (MOD_CONTROL | MOD_ALT | MOD_NOREPEAT) as u32,
                VK_F10 as u32,
            ) != 0;
            if !s.hotkey {
                eprintln!("Ctrl+Alt+F10 sedang digunakan. Klik-tembus tidak diaktifkan.");
            }
            let composer = match Composer::new(hwnd) {
                Ok(c) => c,
                Err(e) => {
                    DestroyWindow(hwnd);
                    return Err(e);
                }
            };
            Ok(Self {
                composer,
                hwnd,
                state: s,
                shown: false,
            })
        }
    }
    pub fn set_title(&mut self, title: &str) {
        self.state.title = title.into();
        unsafe {
            label(self.hwnd, &self.state);
        }
    }
    pub fn open(&self) -> bool {
        self.state.open
    }
    pub fn pump(&mut self) {
        unsafe {
            let mut msg = mem::zeroed();
            while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_KEYDOWN && IsChild(self.hwnd, msg.hwnd) != 0 {
                    match msg.wParam as i32 {
                        VK_RETURN => {
                            if msg.lParam & (1 << 30) == 0 {
                                self.state.submit = true;
                            }
                            continue;
                        }
                        VK_ESCAPE => {
                            SetFocus(self.hwnd);
                            continue;
                        }
                        VK_F6 | VK_F7 | VK_F8 | VK_F9 => {
                            SendMessageW(self.hwnd, msg.message, msg.wParam, msg.lParam);
                            continue;
                        }
                        _ => {}
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    pub fn size(&self) -> (usize, usize) {
        unsafe {
            let mut r = mem::zeroed();
            GetClientRect(self.hwnd, &mut r);
            (
                r.right.max(1) as usize,
                (r.bottom - if self.state.composer_visible { 52 } else { 0 }).max(1) as usize,
            )
        }
    }
    pub fn composer(&mut self, enabled: bool, busy: bool, label: &str) {
        let visible = enabled && !self.state.passthrough;
        self.state.composer_visible = visible;
        self.composer.layout(self.hwnd, visible, busy, label);
    }
    pub fn submission(&mut self) -> Option<String> {
        if !mem::take(&mut self.state.submit) || !self.state.composer_visible {
            return None;
        }
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(self.composer.edit, buf.as_mut_ptr(), buf.len() as i32) };
        Some(String::from_utf16_lossy(&buf[..n as usize]).trim().into())
    }
    pub fn clear_sent(&self) {
        unsafe {
            SetWindowTextW(self.composer.edit, wide("").as_ptr());
        }
    }
    pub fn clear(&self) -> bool {
        self.state.clear
    }
    pub fn filter_key(&mut self) -> bool {
        mem::take(&mut self.state.filter)
    }
    pub fn offset(&mut self, old: usize, max: usize, top: bool) -> usize {
        let ticks = self.state.scroll / 120;
        self.state.scroll %= 120;
        let d = if top { -ticks } else { ticks };
        let v = old.saturating_add_signed(d as isize * 3).min(max);
        if mem::take(&mut self.state.end) {
            0
        } else if mem::take(&mut self.state.oldest) {
            max
        } else {
            v
        }
    }
    pub fn present(&mut self, pixels: Vec<u32>, w: usize, h: usize) {
        self.state.pixels = pixels;
        self.state.width = w;
        self.state.height = h;
        unsafe {
            if !self.shown {
                self.shown = true;
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            InvalidateRect(self.hwnd, ptr::null(), 0);
            UpdateWindow(self.hwnd);
        }
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        unsafe {
            if self.state.hotkey {
                UnregisterHotKey(self.hwnd, HOTKEY);
            }
            DestroyWindow(self.hwnd);
        }
    }
}
