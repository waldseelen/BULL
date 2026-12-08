use std::mem::size_of;

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::error::WinError;

/// Work-area rectangle of the active monitor in physical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRect {
    /// Work-area left edge in physical pixels.
    pub left: i32,
    /// Work-area top edge in physical pixels.
    pub top: i32,
    /// Work-area width in physical pixels.
    pub width: i32,
    /// Work-area height in physical pixels.
    pub height: i32,
}

/// Returns the work-area rectangle of the monitor currently under the mouse cursor.
///
/// # Errors
/// Returns `WinError::Api` if cursor position or monitor info cannot be queried.
pub fn monitor_under_cursor() -> Result<MonitorRect, WinError> {
    let mut pt = POINT::default();
    // SAFETY: `pt` is a valid writable `POINT` struct.
    unsafe { GetCursorPos(&raw mut pt) }.map_err(|e| WinError::from_windows("GetCursorPos", e))?;

    // SAFETY: `MonitorFromPoint` is safe for any `POINT` coordinate with `MONITOR_DEFAULTTONEAREST`.
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };

    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(40),
        ..Default::default()
    };
    // SAFETY: `hmon` is a valid monitor handle and `info.cbSize` is initialized.
    let ok = unsafe { GetMonitorInfoW(hmon, &raw mut info) };
    if !ok.as_bool() {
        return Err(WinError::Api {
            operation: "GetMonitorInfoW",
            message: "failed to query monitor work area".to_owned(),
            source: None,
        });
    }

    let work = info.rcWork;
    Ok(MonitorRect {
        left: work.left,
        top: work.top,
        width: work.right.saturating_sub(work.left),
        height: work.bottom.saturating_sub(work.top),
    })
}
