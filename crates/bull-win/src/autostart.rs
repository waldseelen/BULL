use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::core::PCWSTR;

use crate::error::WinError;

const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "BULL";

/// Synchronizes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\BULL` with `enabled`.
///
/// # Errors
/// Returns `WinError::Api` if opening or updating the registry key fails.
pub fn sync_autostart(enabled: bool, exe_path: &Path) -> Result<(), WinError> {
    let subkey = to_wide(RUN_KEY_PATH);
    let value_name = to_wide(VALUE_NAME);
    let mut hkey = HKEY::default();

    // SAFETY: `subkey` is null-terminated UTF-16 and `hkey` is a valid out-pointer.
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &raw mut hkey,
        )
    };
    if open_status.is_err() {
        return Err(WinError::from_windows("RegOpenKeyExW", open_status.into()));
    }

    let result = if enabled {
        let cmd = format!("\"{}\" --hidden", exe_path.display());
        let data_wide = to_wide(&cmd);
        let byte_len = data_wide.len() * 2;
        // SAFETY: `data_wide` is a valid UTF-16 slice whose byte representation has length `byte_len`.
        let bytes =
            unsafe { std::slice::from_raw_parts(data_wide.as_ptr().cast::<u8>(), byte_len) };
        // SAFETY: `hkey` is an open registry key with `KEY_SET_VALUE`, `value_name` is null-terminated.
        let status =
            unsafe { RegSetValueExW(hkey, PCWSTR(value_name.as_ptr()), 0, REG_SZ, Some(bytes)) };
        if status.is_err() {
            Err(WinError::from_windows("RegSetValueExW", status.into()))
        } else {
            Ok(())
        }
    } else {
        // SAFETY: `hkey` is an open registry key with `KEY_SET_VALUE`, `value_name` is null-terminated.
        let status = unsafe { RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr())) };
        // Ignore ERROR_FILE_NOT_FOUND (2) when already absent.
        if status.is_err() && status.0 != 2 {
            Err(WinError::from_windows("RegDeleteValueW", status.into()))
        } else {
            Ok(())
        }
    };

    // SAFETY: `hkey` was opened by `RegOpenKeyExW`.
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    result
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}
