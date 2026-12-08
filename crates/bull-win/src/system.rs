use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, RegCloseKey, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SPI_GETCLIENTAREAANIMATION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SendMessageTimeoutW, SystemParametersInfoW,
    WM_SETTINGCHANGE,
};
use windows::core::PCWSTR;

use crate::error::WinError;

const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Returns `true` if Windows "Show animations in Windows" is enabled.
#[must_use]
pub fn animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    // SAFETY: `enabled` is a valid writable `BOOL` (`i32`) buffer for `SPI_GETCLIENTAREAANIMATION`.
    let res = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if res.is_ok() { enabled != 0 } else { true }
}

/// Returns `true` if Windows is currently using Light mode (`AppsUseLightTheme == 1`).
#[must_use]
pub fn is_system_light_theme() -> bool {
    let subkey = to_wide(PERSONALIZE_KEY);
    let val_name = to_wide("AppsUseLightTheme");
    let mut hkey = HKEY::default();
    // SAFETY: `subkey` is null-terminated UTF-16 and `hkey` is a valid out-pointer.
    let open = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &raw mut hkey,
        )
    };
    if open.is_err() {
        return false;
    }

    let mut data: u32 = 0;
    let mut size: u32 = 4;
    // SAFETY: `data` is a 4-byte writable buffer for `REG_DWORD`.
    let res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            None,
            Some((&raw mut data).cast::<u8>()),
            Some(&raw mut size),
        )
    };
    // SAFETY: `hkey` was opened by `RegOpenKeyExW`.
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    res.is_ok() && data != 0
}

/// Toggles Windows system & app theme between Dark and Light mode, broadcasting
/// `WM_SETTINGCHANGE` (`"ImmersiveColorSet"`). Returns the new `is_light` state.
///
/// # Errors
/// Returns `WinError::Api` if writing the registry values fails.
pub fn toggle_system_theme() -> Result<bool, WinError> {
    let next_light = !is_system_light_theme();
    let dword: u32 = u32::from(next_light);
    let bytes = dword.to_le_bytes();

    let subkey = to_wide(PERSONALIZE_KEY);
    let mut hkey = HKEY::default();
    // SAFETY: `subkey` is null-terminated UTF-16 and `hkey` is a valid out-pointer.
    let open = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &raw mut hkey,
        )
    };
    if open.is_err() {
        return Err(WinError::from_windows(
            "RegOpenKeyExW(Personalize)",
            open.into(),
        ));
    }

    let apps_name = to_wide("AppsUseLightTheme");
    let sys_name = to_wide("SystemUsesLightTheme");
    // SAFETY: `hkey` is open with `KEY_SET_VALUE` and `bytes` is a 4-byte `REG_DWORD`.
    let r1 =
        unsafe { RegSetValueExW(hkey, PCWSTR(apps_name.as_ptr()), 0, REG_DWORD, Some(&bytes)) };
    let r2 = unsafe { RegSetValueExW(hkey, PCWSTR(sys_name.as_ptr()), 0, REG_DWORD, Some(&bytes)) };
    // SAFETY: `hkey` was opened by `RegOpenKeyExW`.
    unsafe {
        let _ = RegCloseKey(hkey);
    }

    if r1.is_err() {
        return Err(WinError::from_windows(
            "RegSetValueExW(AppsUseLightTheme)",
            r1.into(),
        ));
    }
    if r2.is_err() {
        return Err(WinError::from_windows(
            "RegSetValueExW(SystemUsesLightTheme)",
            r2.into(),
        ));
    }

    let param = to_wide("ImmersiveColorSet");
    // SAFETY: Broadcast `WM_SETTINGCHANGE` with null-terminated `"ImmersiveColorSet"` and timeout.
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(param.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    }

    Ok(next_light)
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}
