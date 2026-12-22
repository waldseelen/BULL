use super::*;
pub const TRAY: u32 = WM_APP + 2;
pub const USER: u32 = WM_APP + 3;
pub const OPEN: u32 = WM_APP + 4;
pub const REDRAW: u32 = WM_APP + 5;
pub const BLUR: u32 = WM_APP + 6;
pub const TASKBAR: u32 = WM_APP + 7;
pub const RELOAD: u32 = WM_APP + 8;
// Explorer sends TRAY callbacks to the window procedure, bypassing the queue; re-post them as NOTIFY.
pub const NOTIFY: u32 = WM_APP + 9;
pub const CAPTURE_LOST: u32 = WM_APP + 10;
static RESTART: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
pub fn title(w: HWND) -> String {
    unsafe {
        let mut buf = vec![0; GetWindowTextLengthW(w) as usize + 1];
        GetWindowTextW(w, buf.as_mut_ptr(), buf.len() as i32);
        from_wide(&buf)
    }
}
pub fn set(w: HWND, s: &str) {
    unsafe {
        SetWindowTextW(w, wide(s).as_ptr());
    }
}
pub fn mods() -> u32 {
    unsafe {
        let down = |k: u16| GetKeyState(k as i32) < 0;
        u32::from(down(VK_MENU))
            | u32::from(down(VK_CONTROL)) << 1
            | u32::from(down(VK_SHIFT)) << 2
            | u32::from(down(VK_LWIN) || down(VK_RWIN)) << 3
    }
}
pub fn ask(w: HWND, s: &str) -> bool {
    unsafe {
        MessageBoxW(
            w,
            wide(s).as_ptr(),
            wide("BULL").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
    }
}
pub fn error(w: HWND, s: &str) {
    unsafe {
        MessageBoxW(
            w,
            wide(s).as_ptr(),
            wide("BULL").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
pub fn pop(w: HWND, items: &[String], checked: usize) -> usize {
    unsafe {
        let m = CreatePopupMenu();
        for (i, s) in items.iter().enumerate() {
            AppendMenuW(
                m,
                if i == checked { MF_CHECKED } else { MF_STRING },
                i + 1,
                wide(s).as_ptr(),
            );
        }
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        SetForegroundWindow(w);
        let id = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            w,
            null(),
        );
        DestroyMenu(m);
        // Required after TrackPopupMenu so a second tray click opens the menu again.
        PostMessageW(w, WM_NULL, 0, 0);
        id as usize
    }
}
pub fn icon() -> HICON {
    unsafe { LoadIconW(GetModuleHandleW(null()), std::ptr::without_provenance(1)) }
}
pub fn tray(w: HWND, action: u32, status: &str) {
    if isolated() {
        return;
    }
    unsafe {
        let mut n = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: w,
            uID: 1,
            uCallbackMessage: TRAY,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            hIcon: icon(),
            ..Default::default()
        };
        for (slot, ch) in n.szTip.iter_mut().take(127).zip(status.encode_utf16()) {
            *slot = ch
        }
        if status.contains("conflict") {
            n.uFlags |= NIF_INFO;
            for (to, ch) in n.szInfo.iter_mut().zip(status.encode_utf16()) {
                *to = ch
            }
            for (to, ch) in n.szInfoTitle.iter_mut().zip("BULL".encode_utf16()) {
                *to = ch
            }
        }
        Shell_NotifyIconW(action, &n);
    }
}
pub fn bind(w: HWND, s: &str) -> bool {
    if isolated() {
        return true;
    }
    let Some((m, k)) = chord(s) else { return false };
    if (m, k) == (8, 32) {
        return win_space::install(w, WM_HOTKEY);
    }
    unsafe { RegisterHotKey(w, 1, m | MOD_NOREPEAT, k) != 0 }
}
pub fn unbind(w: HWND) {
    if !isolated() {
        unsafe {
            win_space::remove();
            UnregisterHotKey(w, 1);
        }
    }
}
unsafe extern "system" fn callback(w: HWND, m: u32, a: usize, b: isize) -> isize {
    unsafe {
        let event = match m {
            TRAY => Some((NOTIFY, a, b)),
            WM_CLOSE => Some((USER, 0, 0)),
            WM_COMMAND => Some((USER, a, b)),
            WM_CAPTURECHANGED => Some((CAPTURE_LOST, 0, 0)),
            WM_ACTIVATE if a & 65535 == 0 => Some((BLUR, 0, 0)),
            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => Some((REDRAW, 0, 0)),
            WM_POWERBROADCAST if a == 18 => Some((RELOAD, 0, 0)),
            _ if RESTART.get() == Some(&m) => Some((TASKBAR, 0, 0)),
            _ => None,
        };
        if let Some((e, x, y)) = event {
            PostMessageW(w, e, x, y);
            if matches!(m, TRAY | WM_CLOSE | WM_COMMAND) {
                return 0;
            }
        }
        DefWindowProcW(w, m, a, b)
    }
}
pub fn class(name: &str) -> Vec<u16> {
    unsafe {
        RESTART.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let name = wide(name);
        let info = WNDCLASSW {
            hInstance: GetModuleHandleW(null()),
            hIcon: icon(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
            lpfnWndProc: Some(callback),
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&info);
        name
    }
}
pub fn child(parent: HWND, class: &str, text: &str, id: usize, style: u32, area: [i32; 4]) -> HWND {
    unsafe {
        let [x, y, w, h] = area;
        let control = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(text).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            x,
            y,
            w,
            h,
            parent,
            id as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        SendMessageW(
            control,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            1,
        );
        control
    }
}
pub fn bounds(w: HWND) -> (RECT, f32) {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut info);
        (info.rcWork, GetDpiForWindow(w).max(96) as f32 / 96.)
    }
}
pub fn selected(edit: HWND) -> (usize, usize) {
    unsafe {
        let mut a = 0u32;
        let mut b = 0u32;
        SendMessageW(
            edit,
            EM_GETSEL,
            (&mut a as *mut u32) as usize,
            (&mut b as *mut u32) as isize,
        );
        (a as usize, b as usize)
    }
}
pub fn select(w: HWND, a: usize, b: isize) {
    unsafe {
        SendMessageW(w, EM_SETSEL, a, b);
    }
}
use windows_sys::Win32::UI::Shell::*;
