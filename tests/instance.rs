use std::{
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[track_caller]
fn wait_for(f: impl Fn() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "Native instance timeout"
        );
        sleep(Duration::from_millis(10));
    }
}
struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
#[test]
#[ignore]
fn instance() {
    let profile = std::env::current_dir()
        .unwrap()
        .join(format!("target/instance-{}", std::process::id()));
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bull-native"));
    cmd.env("BULL_TEST_PROFILE", &profile).arg("--hidden");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::write(profile.join("config.toml"), "hide_on_blur=false").unwrap();
    let mut first = ChildGuard(cmd.spawn().unwrap());
    let class = wide(&format!("BULL.Test.{}", profile.display()));
    unsafe {
        let find = || FindWindowW(class.as_ptr(), std::ptr::null());
        wait_for(|| !find().is_null());
        let w = find();
        assert_eq!(IsWindowVisible(w), 0);
        let mut second = ChildGuard(cmd.spawn().unwrap());
        assert!(second.0.wait().unwrap().success());
        wait_for(|| IsWindowVisible(w) != 0);
        println!("Second activation visible");
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        assert_eq!(pid, first.0.id());
        let edit = GetDlgItem(w, 101);
        assert!(!edit.is_null());
        SendMessageW(edit, WM_CHAR, 'P' as usize, 0);
        wait_for(|| SendMessageW(edit, WM_GETTEXTLENGTH, 0, 0) == 1);
        println!("First character received");
        PostMessageW(edit, WM_KEYDOWN, 27, 0);
        wait_for(|| SendMessageW(edit, WM_GETTEXTLENGTH, 0, 0) == 0);
        PostMessageW(edit, WM_KEYDOWN, 27, 0);
        wait_for(|| IsWindowVisible(w) == 0);
        // Explorer delivers tray callbacks as sent (non-queued) messages.
        const TRAY: u32 = WM_APP + 2;
        SendNotifyMessageW(w, TRAY, 1, WM_LBUTTONUP as isize);
        wait_for(|| IsWindowVisible(w) != 0);
        PostMessageW(edit, WM_KEYDOWN, 27, 0);
        wait_for(|| IsWindowVisible(w) == 0);
        let menu = wide("#32768");
        SendNotifyMessageW(w, TRAY, 1, WM_RBUTTONUP as isize);
        wait_for(|| !FindWindowW(menu.as_ptr(), std::ptr::null()).is_null());
        println!("Tray menu opened");
        PostMessageW(w, WM_CANCELMODE, 0, 0);
        wait_for(|| FindWindowW(menu.as_ptr(), std::ptr::null()).is_null());
        for _ in 0..100 {
            PostMessageW(w, WM_HOTKEY, 1, 0);
            PostMessageW(w, WM_HOTKEY, 1, 0);
        }
        PostMessageW(w, WM_APP + 4, 0, 0);
        PostMessageW(w, WM_CLOSE, 0, 0);
        sleep(Duration::from_millis(1500));
        wait_for(|| IsWindowVisible(w) == 0);
        assert_eq!(find(), w);
        PostMessageW(w, WM_QUIT, 0, 0);
        assert!(first.0.wait().unwrap().success());
    }
}
