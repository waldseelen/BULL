use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;

use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE, ShowWindow,
    WS_EX_TOOLWINDOW,
};
use windows::core::PWSTR;

use crate::error::WinError;
use crate::foreground::force_foreground;

/// Visible, non-cloaked top-level window matching an installed app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningWindow {
    /// Raw Win32 `HWND` value.
    pub hwnd: isize,
    /// Window title.
    pub title: String,
}

struct SearchCtx<'a> {
    target_aumid_lower: Option<String>,
    target_exe_lower: Option<String>,
    found: Option<RunningWindow>,
    _marker: std::marker::PhantomData<&'a ()>,
}

/// Finds the top-most Z-order visible, non-cloaked, non-tool, unowned window matching `aumid`
/// (via `IPropertyStore` first) or `exe_path` (via process image path).
#[must_use]
pub fn find_running_window(aumid: Option<&str>, exe_path: Option<&Path>) -> Option<RunningWindow> {
    let target_aumid_lower = aumid.map(str::to_ascii_lowercase);
    let target_exe_lower = exe_path.map(|p| p.to_string_lossy().to_ascii_lowercase());
    if target_aumid_lower.is_none() && target_exe_lower.is_none() {
        return None;
    }

    let mut ctx = SearchCtx {
        target_aumid_lower,
        target_exe_lower,
        found: None,
        _marker: std::marker::PhantomData,
    };

    let lparam = LPARAM((&raw mut ctx) as isize);
    // SAFETY: `enum_windows_cb` reads the `SearchCtx` pointer valid for the synchronous duration
    // of `EnumWindows`.
    unsafe {
        let _ = EnumWindows(Some(enum_windows_cb), lparam);
    }

    ctx.found
}

/// Restores `hwnd` if minimized (`IsIconic`) and brings it to the foreground.
///
/// # Errors
/// Returns `WinError::Api` if `hwnd` is null.
pub fn switch_to_window(hwnd_raw: isize) -> Result<(), WinError> {
    if hwnd_raw == 0 {
        return Err(WinError::Api {
            operation: "switch_to_window",
            message: "null HWND".to_owned(),
            source: None,
        });
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    // SAFETY: `hwnd` is a valid non-null window handle.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }
    force_foreground(hwnd_raw)
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to the stack-allocated `SearchCtx` in `find_running_window`.
    let ctx = unsafe { &mut *(lparam.0 as *mut SearchCtx<'_>) };

    if !is_candidate_window(hwnd) {
        return BOOL(1);
    }

    let mut matched = false;

    if let Some(ref want_aumid) = ctx.target_aumid_lower
        && let Some(win_aumid) = window_aumid(hwnd)
        && win_aumid.eq_ignore_ascii_case(want_aumid)
    {
        matched = true;
    }

    if !matched
        && let Some(ref want_exe) = ctx.target_exe_lower
        && let Some(proc_exe) = window_exe_path(hwnd)
        && proc_exe.eq_ignore_ascii_case(want_exe)
    {
        matched = true;
    }

    if matched {
        ctx.found = Some(RunningWindow {
            hwnd: hwnd.0 as isize,
            title: window_title(hwnd),
        });
        return BOOL(0); // Stop at top-most Z-order match.
    }

    BOOL(1)
}

fn is_candidate_window(hwnd: HWND) -> bool {
    // SAFETY: Read-only Win32 window attribute queries on an enumerated `HWND`.
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        if !GetWindow(hwnd, GW_OWNER).unwrap_or_default().0.is_null() {
            return false;
        }
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let tool = isize::try_from(WS_EX_TOOLWINDOW.0).unwrap_or(0);
        if (ex_style & tool) != 0 {
            return false;
        }
        let mut cloaked: u32 = 0;
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast::<c_void>(),
            u32::try_from(size_of::<u32>()).unwrap_or(4),
        );
        if hr.is_ok() && cloaked != 0 {
            return false;
        }
    }
    true
}

fn window_aumid(hwnd: HWND) -> Option<String> {
    // SAFETY: `SHGetPropertyStoreForWindow` queries COM `IPropertyStore` for `hwnd`.
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(hwnd) }.ok()?;
    // SAFETY: `PKEY_AppUserModel_ID` is a standard property key.
    let prop = unsafe { store.GetValue(&PKEY_AppUserModel_ID) }.ok()?;
    let text = prop.to_string();
    if text.is_empty() { None } else { Some(text) }
}

fn window_exe_path(hwnd: HWND) -> Option<String> {
    let mut pid: u32 = 0;
    // SAFETY: `pid` is a valid writable `u32`.
    unsafe {
        let _ = GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
    }
    if pid == 0 {
        return None;
    }
    // SAFETY: Open process with minimal query rights and close before returning.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = vec![0_u16; 512];
    let mut len = u32::try_from(buf.len()).unwrap_or(512);
    // SAFETY: `buf` is a writable UTF-16 buffer of length `len`.
    let res = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &raw mut len,
        )
    };
    // SAFETY: Close the process handle acquired by `OpenProcess`.
    unsafe {
        let _ = CloseHandle(handle);
    }
    res.ok()?;
    let n = usize::try_from(len).unwrap_or(0).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

fn window_title(hwnd: HWND) -> String {
    // SAFETY: Query title length and copy into an owned UTF-16 buffer.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let cap = usize::try_from(len).unwrap_or(0) + 1;
        let mut buf = vec![0_u16; cap];
        let written = GetWindowTextW(hwnd, &mut buf);
        let n = usize::try_from(written.max(0)).unwrap_or(0).min(buf.len());
        String::from_utf16_lossy(&buf[..n])
    }
}
