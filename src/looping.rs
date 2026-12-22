use super::*;
use native::*;
use state::App;
fn point(b: isize) -> (i32, i32) {
    (
        (b & 0xffff) as i16 as i32,
        ((b >> 16) & 0xffff) as i16 as i32,
    )
}
impl App {
    fn process(&mut self, msg: &MSG) -> bool {
        let (w, m, a, b) = (msg.hwnd, msg.message, msg.wParam, msg.lParam);
        let settings = self.settings.as_ref().map_or(null_mut(), |s| s.w);
        unsafe {
            if !settings.is_null() && (w == settings || IsChild(settings, w) != 0) {
                match m {
                    win_space::RECORD => {
                        if self.settings.as_ref().is_some_and(|s| s.recording) {
                            self.setting_key(VK_SPACE as u32, 8);
                        }
                        return true;
                    }
                    USER => {
                        self.setting_message(a, b);
                        return true;
                    }
                    BLUR => {
                        self.end_capture();
                        if self.settings.as_ref().is_some_and(|s| s.dirty)
                            && IsWindowVisible(settings) != 0
                            && IsWindowEnabled(settings) != 0
                        {
                            self.setting_message(60, 0);
                        }
                        return true;
                    }
                    WM_KEYDOWN | WM_SYSKEYDOWN if self.setting_key(a as u32, mods()) => {
                        return true;
                    }
                    _ => (),
                }
                return IsDialogMessageW(settings, msg) != 0;
            }
            if w != self.w && w != self.edit {
                return false;
            }
            match m {
                WM_HOTKEY => self.toggle(),
                OPEN => self.show(),
                NOTIFY => match b as u32 {
                    WM_LBUTTONUP => self.toggle(),
                    WM_RBUTTONUP => self.menu(),
                    _ => (),
                },
                TASKBAR => self.tray(NIM_ADD),
                BLUR => {
                    if self.visible && self.c.hide_on_blur && self.drag.is_none() {
                        SetTimer(
                            self.w,
                            2,
                            350u32
                                .saturating_sub(self.shown.elapsed().as_millis() as u32)
                                .max(1),
                            None,
                        );
                    }
                }
                CAPTURE_LOST => self.cancel_drag(),
                WM_LBUTTONDOWN => {
                    let (_, y) = point(b);
                    self.pointer_down(y);
                }
                WM_MOUSEMOVE => {
                    if self.drag.is_some() {
                        self.pointer_move();
                    }
                }
                WM_LBUTTONUP => {
                    let (x, y) = point(b);
                    self.pointer_up(x, y);
                }
                REDRAW => {
                    self.assets();
                    self.draw()
                }
                RELOAD => {
                    unbind(self.w);
                    self.conflict = !bind(self.w, &self.c.hotkey);
                    self.tray(NIM_MODIFY);
                    self.reindex()
                }
                WAKE => self.responses(),
                USER => match a & 65535 {
                    0 => self.hide(true),
                    i if (200..200 + self.dock.len()).contains(&i) => self.engine(i - 200),
                    101 if a >> 16 == EN_CHANGE as usize => self.input(),
                    _ => (),
                },
                WM_TIMER => {
                    KillTimer(self.w, a);
                    match a {
                        2 if GetForegroundWindow() != self.w => self.hide(false),
                        3 => {
                            self.notice.clear();
                            self.draw()
                        }
                        4 => self.flush(),
                        5 if !self.fresh => self.draw(),
                        _ => (),
                    }
                }
                WM_KEYDOWN | WM_SYSKEYDOWN if self.visible => {
                    if title(self.edit) != self.q {
                        self.input()
                    }
                    if a == 32 && mods() == 1 && self.c.hotkey == "Alt+Space" {
                        return true;
                    }
                    if !self.key(a as u32, mods()) {
                        return false;
                    }
                }
                WM_SYSKEYUP | WM_KEYUP if self.visible => {
                    if self.alt || matches!(a, 35..=40 | 65) {
                        self.alt = false;
                        self.draw();
                    }
                    return false;
                }
                _ => return false,
            }
            true
        }
    }
}
pub fn run() -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let name = if isolated() {
            format!("BULL.Test.{}", std::env::var("BULL_TEST_PROFILE").unwrap())
        } else {
            "Bull.Launcher.1".into()
        };
        let mutex = CreateMutexW(
            null(),
            0,
            wide(&format!("Local\\{}", name.replace(['\\', ':'], "_"))).as_ptr(),
        );
        if mutex.is_null() {
            return Err("Cannot create the instance guard".into());
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            for _ in 0..40 {
                let old = FindWindowW(wide(&name).as_ptr(), null());
                if !old.is_null() {
                    let mut pid = 0;
                    GetWindowThreadProcessId(old, &mut pid);
                    AllowSetForegroundWindow(pid);
                    PostMessageW(old, OPEN, 0, 0);
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(50))
            }
            return Err("An existing instance did not respond".into());
        }
        let cls = class(&name);
        let w = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
            cls.as_ptr(),
            wide("BULL").as_ptr(),
            WS_POPUP,
            0,
            0,
            600,
            220,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if w.is_null() {
            return Err("Cannot create launcher window".into());
        }
        let mut app = App::new(w).map_err(|e| e.to_string())?;
        if !std::env::args().any(|x| x == "--hidden") {
            app.show()
        }
        let mut msg = MSG::default();
        loop {
            let n = GetMessageW(&mut msg, null_mut(), 0, 0);
            if n <= 0 {
                break;
            }
            if !app.process(&msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        app.flush();
        app.tray(NIM_DELETE);
        unbind(w);
        drop(app);
        DestroyWindow(w);
        CloseHandle(mutex);
        CoUninitialize();
        Ok(())
    }
}
