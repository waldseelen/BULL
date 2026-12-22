//! Win32 side of the composition test: the patterned backdrop, screen capture and
//! driving one isolated launcher process.
use super::launcher::Launcher;
use std::{
    path::Path,
    ptr::{null, null_mut},
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount},
    UI::{
        HiDpi::*,
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::*,
    },
};

pub type Rect = RECT;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Saturated tiles with a fine checker, so blur, tint and leaks are all visible.
fn pattern(x: i32, y: i32) -> u32 {
    const TILES: [u32; 8] = [
        0x2563eb, 0xf59e0b, 0x10b981, 0xef4444, 0x8b5cf6, 0x06b6d4, 0xf1f5f9, 0x0f172a,
    ];
    let tile = TILES[((x / 96) * 3 + (y / 64) * 5) as usize % TILES.len()];
    if ((x / 3) + (y / 3)) % 2 == 0 {
        tile
    } else {
        (tile >> 1) & 0x7f7f7f
    }
}

unsafe fn dib(w: i32, h: i32) -> BITMAPINFO {
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info
}

unsafe extern "system" fn paint(w: HWND, m: u32, a: usize, b: isize) -> isize {
    unsafe {
        if m != WM_PAINT {
            return DefWindowProcW(w, m, a, b);
        }
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(w, &mut ps);
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(w, &mut client);
        let (cw, ch) = (client.right, client.bottom);
        let pixels: Vec<u32> = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| pattern(x, y)))
            .collect();
        SetDIBitsToDevice(
            dc,
            0,
            0,
            cw as u32,
            ch as u32,
            0,
            0,
            0,
            ch as u32,
            pixels.as_ptr().cast(),
            &dib(cw, ch),
            DIB_RGB_COLORS,
        );
        EndPaint(w, &ps);
        0
    }
}

/// How the launcher surface is configured for a scenario.
#[derive(Clone, Copy)]
pub enum Glass {
    Blur,
    Solid,
    /// Transparency on a system where background blur cannot be created.
    NoBlur,
}

/// Tick of the last real keyboard or mouse input. Posted messages do not count.
fn last_input() -> u32 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        GetLastInputInfo(&mut info);
    }
    info.dwTime
}

pub fn wait_until_quiet(seconds: u32) {
    while unsafe { GetTickCount() }.wrapping_sub(last_input()) < seconds * 1000 {
        sleep(Duration::from_millis(500));
    }
}

pub fn pump(ms: u64) {
    let start = Instant::now();
    loop {
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if start.elapsed() >= Duration::from_millis(ms) {
            break;
        }
        sleep(Duration::from_millis(8));
    }
}

pub struct Frame {
    origin: (i32, i32),
    pub w: i32,
    pub h: i32,
    px: Vec<u32>,
}

impl Frame {
    /// Pixel at a screen position.
    pub fn at(&self, x: i32, y: i32) -> u32 {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return 0;
        }
        self.px[(y * self.w + x) as usize] & 0xffffff
    }
    pub fn differences(&self, other: &Frame) -> usize {
        self.px
            .iter()
            .zip(&other.px)
            .filter(|(a, b)| (**a ^ **b) & 0xffffff != 0)
            .count()
    }
    pub fn save(&self, path: &Path, around: Rect, margin: i32) {
        let (l, t) = ((around.left - margin).max(0), (around.top - margin).max(0));
        let r = (around.right + margin).min(self.w);
        let b = (around.bottom + margin).min(self.h);
        let mut map = resvg::tiny_skia::Pixmap::new((r - l) as u32, (b - t) as u32).unwrap();
        for (i, out) in map.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let i = i as i32;
            let p = self.at(l + i % (r - l), t + i / (r - l));
            *out = [(p >> 16) as u8, (p >> 8) as u8, p as u8, 255];
        }
        map.save_png(path).unwrap();
    }
}

pub struct Desktop {
    window: HWND,
    input: u32,
}

impl Desktop {
    pub fn new() -> Self {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let class = wide("Bull.CompositionPattern");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.hInstance = GetModuleHandleW(null());
            wc.lpfnWndProc = Some(paint);
            wc.lpszClassName = class.as_ptr();
            wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            RegisterClassW(&wc);
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
                null_mut(),
                null_mut(),
                wc.hInstance,
                null(),
            );
            assert!(!window.is_null());
            SetForegroundWindow(window);
            UpdateWindow(window);
            Self {
                window,
                input: last_input(),
            }
        }
    }
    /// Places the pattern directly beneath the launcher's lowest visible window.
    pub fn behind(&self, launcher: &Launcher) {
        if let Some(&lowest) = launcher.windows().last() {
            unsafe {
                SetWindowPos(
                    self.window,
                    lowest,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        pump(100);
    }
    /// Whether a pointer at this screen position would hit the pattern.
    pub fn receives(&self, x: i32, y: i32) -> bool {
        unsafe { WindowFromPoint(POINT { x, y }) == self.window }
    }
    /// `None` once anyone has used the computer since the pattern appeared.
    pub fn capture(&self) -> Option<Frame> {
        pump(20);
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        self.grab((0, 0), w, h)
    }
    /// One screen region, without waiting for anything to settle.
    pub fn grab(&self, origin: (i32, i32), w: i32, h: i32) -> Option<Frame> {
        pump(0);
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut bits = null_mut();
            let bm = CreateDIBSection(dc, &dib(w, h), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, bm);
            assert_ne!(
                BitBlt(
                    dc,
                    0,
                    0,
                    w,
                    h,
                    screen,
                    origin.0,
                    origin.1,
                    SRCCOPY | CAPTUREBLT
                ),
                0,
                "screen capture failed; the desktop may be locked"
            );
            GdiFlush();
            let px = std::slice::from_raw_parts(bits.cast::<u32>(), (w * h) as usize).to_vec();
            SelectObject(dc, old);
            DeleteObject(bm);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
            (last_input() == self.input).then_some(Frame { origin, w, h, px })
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
        }
    }
}
