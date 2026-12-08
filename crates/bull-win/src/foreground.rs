use std::ffi::c_void;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, BringWindowToTop, EnumThreadWindows, GWL_EXSTYLE,
    GetForegroundWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, SW_HIDE,
    SW_SHOW, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use crate::error::WinError;

/// Finds the top-level `HWND` owned by the calling UI thread.
#[must_use]
pub fn find_current_thread_hwnd() -> isize {
    let mut found: isize = 0;
    let lparam = LPARAM((&raw mut found) as isize);
    // SAFETY: `enum_thread_cb` writes the first top-level window handle into `found`,
    // which lives on the stack for the synchronous duration of `EnumThreadWindows`.
    unsafe {
        let tid = GetCurrentThreadId();
        let _ = EnumThreadWindows(tid, Some(enum_thread_cb), lparam);
    }
    found
}

unsafe extern "system" fn enum_thread_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to `found: isize` in `find_current_thread_hwnd`.
    let out = unsafe { &mut *(lparam.0 as *mut isize) };
    if hwnd.0.is_null() {
        return BOOL(1);
    }
    let mut buf = [0_u16; 16];
    // SAFETY: `buf` is a valid writable UTF-16 buffer for `GetWindowTextW`.
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len == 4 && String::from_utf16_lossy(&buf[..4]) == "BULL" {
        *out = hwnd.0 as isize;
        return BOOL(0);
    }
    BOOL(1)
}

/// Reliably brings `hwnd` to the foreground, bypassing Windows foreground focus locks
/// (`MEMORY.md` #1) while guaranteeing `AttachThreadInput` is always detached.
///
/// # Errors
/// Returns `WinError::Api` if `hwnd` is null.
pub fn force_foreground(hwnd_raw: isize) -> Result<(), WinError> {
    if hwnd_raw == 0 {
        return Err(WinError::Api {
            operation: "force_foreground",
            message: "null HWND".to_owned(),
            source: None,
        });
    }

    let hwnd = HWND(hwnd_raw as *mut c_void);

    // SAFETY: Win32 windowing calls on a valid top-level `hwnd`. `AttachThreadInput` is always
    // paired with a matching detach call in the same scope before returning.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let fg = GetForegroundWindow();
        let fg_tid = if fg.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        let cur_tid = GetCurrentThreadId();
        let attached =
            fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(fg_tid, cur_tid, true).as_bool();

        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);

        if attached {
            let _ = AttachThreadInput(fg_tid, cur_tid, false);
        }
    }

    Ok(())
}

/// Hides a window via `ShowWindow(SW_HIDE)`.
pub fn hide_window(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    // SAFETY: `hwnd` is a valid non-null window handle.
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

/// Marks `hwnd` with `WS_EX_TOOLWINDOW` and removes `WS_EX_APPWINDOW` so BULL does not appear
/// in the Windows taskbar or Alt+Tab switcher.
pub fn apply_tool_window_style(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    // SAFETY: `ShowWindow` + `SetWindowLongPtrW` + `SetWindowPos` on a valid top-level `hwnd`.
    // Windows Shell only re-evaluates `WS_EX_TOOLWINDOW` for Alt+Tab on a hide -> show transition.
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let tool = isize::try_from(WS_EX_TOOLWINDOW.0).unwrap_or(0);
        let app = isize::try_from(WS_EX_APPWINDOW.0).unwrap_or(0);
        let next = (ex_style | tool) & !app;
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}
