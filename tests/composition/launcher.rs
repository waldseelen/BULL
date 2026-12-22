//! Drives one isolated launcher process for the composition test.
use super::desktop::*;
use std::{
    path::PathBuf,
    process::{Child, Command},
    ptr::null,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
struct Found {
    pid: u32,
    windows: Vec<HWND>,
}

unsafe extern "system" fn collect(w: HWND, out: LPARAM) -> i32 {
    unsafe {
        let found = &mut *(out as *mut Found);
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if pid == found.pid && IsWindowVisible(w) != 0 {
            found.windows.push(w);
        }
        1
    }
}

/// Generic fixture content, outside the user profile so captures name nobody.
fn fixture() -> PathBuf {
    let dir = PathBuf::from(std::env::var_os("PUBLIC").unwrap()).join("bull-fixture");
    std::fs::create_dir_all(&dir).unwrap();
    for name in [
        "Agenda",
        "Budget",
        "Changelog",
        "Design notes",
        "Glossary",
        "Ideas",
        "Journal",
        "Kickoff",
        "Meeting",
        "Outline",
    ] {
        std::fs::write(dir.join(format!("{name}.md")), name).unwrap();
    }
    dir
}

pub struct Launcher {
    child: Child,
    exe: PathBuf,
    profile: PathBuf,
    main: HWND,
}

impl Launcher {
    pub fn start(name: &str, theme: &str, scale: f32, surface: Glass) -> Self {
        let exe = std::env::var_os("BULL_EXE")
            .map_or_else(|| env!("CARGO_BIN_EXE_bull-native").into(), PathBuf::from);
        let profile = std::env::current_dir()
            .unwrap()
            .join(format!("target/composition-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(
            profile.join("config.toml"),
            format!(
                "theme = '{theme}'\nui_scale = {scale}\nposition = 'custom'\nposition_x = 50\n\
                 position_y = 6\nopacity = 72\ntransparency = {}\n\
                 hide_on_blur = false\nlaunch_at_startup = false\n\
                 [sources.apps]\nenabled = false\n[sources.files]\nroots = ['{}']\n",
                !matches!(surface, Glass::Solid),
                fixture().display()
            ),
        )
        .unwrap();
        let mut command = Command::new(&exe);
        command.env("BULL_TEST_PROFILE", &profile);
        if matches!(surface, Glass::NoBlur) {
            command.env("BULL_TEST_NO_BLUR", "1");
        }
        let child = command.spawn().unwrap();
        let class = wide(&format!("BULL.Test.{}", profile.display()));
        let start = Instant::now();
        let main = loop {
            let w = unsafe { FindWindowW(class.as_ptr(), null()) };
            if !w.is_null() && unsafe { IsWindowVisible(w) } != 0 {
                break w;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{name}: no window"
            );
            pump(20);
        };
        Self {
            child,
            exe,
            profile,
            main,
        }
    }
    /// Visible top-level windows of the launcher process, front to back.
    pub fn windows(&self) -> Vec<HWND> {
        let mut found = Found {
            pid: self.child.id(),
            windows: vec![],
        };
        unsafe {
            EnumWindows(Some(collect), (&mut found as *mut Found) as LPARAM);
        }
        found.windows
    }
    pub fn visible_windows(&self) -> usize {
        self.windows().len()
    }
    pub fn rect(&self) -> Rect {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(self.main, &mut r);
            r
        }
    }
    fn edit(&self) -> HWND {
        unsafe { GetDlgItem(self.main, 101) }
    }
    pub fn type_text(&mut self, s: &str) {
        for c in s.encode_utf16() {
            unsafe {
                PostMessageW(self.edit(), WM_CHAR, c as usize, 0);
            }
        }
        pump(30);
    }
    pub fn key(&mut self, vk: u16) {
        unsafe {
            PostMessageW(self.edit(), WM_KEYDOWN, vk as usize, 0);
        }
        pump(60);
    }
    pub fn alt(&mut self, down: bool) {
        let message = if down { WM_SYSKEYDOWN } else { WM_SYSKEYUP };
        unsafe {
            PostMessageW(self.edit(), message, 18, 0);
        }
        pump(60);
    }
    /// Dismisses the launcher without clearing what was typed.
    pub fn close(&self) {
        unsafe {
            PostMessageW(self.main, WM_CLOSE, 0, 0);
        }
    }
    /// Asks for the window without waiting for it, to watch its first frames.
    pub fn open(&self) {
        unsafe {
            PostMessageW(self.main, WM_APP + 4, 0, 0);
        }
    }
    pub fn saved_config(&self) -> String {
        std::fs::read_to_string(self.profile.join("config.toml")).unwrap()
    }
    /// Drags the header. The cursor is moved because the launcher reads its
    /// position; it is put back afterwards.
    pub fn drag(&self, win: &Rect, (dx, dy): (i32, i32)) {
        let (w, h) = (win.right - win.left, win.bottom - win.top);
        // A bare spot of the header, in client pixels.
        let (cx, cy) = (w / 2, h / 8);
        let at = |x: i32, y: i32| ((x & 0xffff) | (y << 16)) as isize;
        unsafe {
            let mut home = POINT { x: 0, y: 0 };
            GetCursorPos(&mut home);
            SetCursorPos(win.left + cx, win.top + cy);
            PostMessageW(self.main, WM_LBUTTONDOWN, 1, at(cx, cy));
            pump(80);
            SetCursorPos(win.left + cx + dx, win.top + cy + dy);
            PostMessageW(self.main, WM_MOUSEMOVE, 1, at(cx, cy));
            pump(120);
            PostMessageW(self.main, WM_LBUTTONUP, 0, at(cx, cy));
            pump(120);
            SetCursorPos(home.x, home.y);
        }
    }
    /// A second launch asks the running instance to show itself.
    pub fn reopen(&self) {
        let status = Command::new(&self.exe)
            .env("BULL_TEST_PROFILE", &self.profile)
            .status()
            .unwrap();
        assert!(status.success());
        let start = Instant::now();
        while unsafe { IsWindowVisible(self.main) } == 0 {
            assert!(start.elapsed() < Duration::from_secs(10), "did not reopen");
            pump(20);
        }
    }
}

impl Drop for Launcher {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
