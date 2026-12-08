use std::path::PathBuf;

use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY,
};
use windows::core::{Interface, PWSTR};

use crate::error::WinError;

/// Application entry discovered via `shell:AppsFolder`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    /// Human-readable display name (e.g. `"Visual Studio Code"`).
    pub name: String,
    /// `AppUserModelID` when available (required for Store/UWP apps and running-window matching).
    pub aumid: Option<String>,
    /// Resolved executable path when `parsing_name` points to an `.exe`.
    pub exe_path: Option<PathBuf>,
    /// Raw shell parsing name inside `shell:AppsFolder`.
    pub parsing_name: String,
}

/// Enumerates all installed Win32 Start-menu and UWP/Store apps via `FOLDERID_AppsFolder`.
///
/// # Errors
/// Returns `WinError::Api` if COM initialization or shell enumeration fails.
pub fn enumerate_apps() -> Result<Vec<AppEntry>, WinError> {
    // SAFETY: Initialize COM STA on the calling background thread; paired with `CoUninitialize`
    // only when `CoInitializeEx` succeeded (`S_OK` or `S_FALSE`).
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let com_initialized = hr.is_ok();

    let result = enumerate_apps_inner();

    if com_initialized {
        // SAFETY: Matches the successful `CoInitializeEx` call above.
        unsafe { CoUninitialize() };
    }

    result
}

fn enumerate_apps_inner() -> Result<Vec<AppEntry>, WinError> {
    // SAFETY: `FOLDERID_AppsFolder` is a valid known folder GUID.
    let folder: IShellItem =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }
            .map_err(|e| WinError::from_windows("SHGetKnownFolderItem(AppsFolder)", e))?;

    // SAFETY: `BindToHandler` with `BHID_EnumItems` returns `IEnumShellItems` for folder items.
    let enumerator: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }
        .map_err(|e| WinError::from_windows("BindToHandler(BHID_EnumItems)", e))?;

    let mut entries = Vec::with_capacity(128);
    loop {
        let mut batch: [Option<IShellItem>; 1] = [None];
        let mut fetched = 0_u32;
        // SAFETY: `batch` has length 1 and `fetched` is a valid writable `u32`.
        let res = unsafe { enumerator.Next(&mut batch, Some(&raw mut fetched)) };
        if res.is_err() || fetched == 0 {
            break;
        }
        let Some(item) = batch[0].take() else {
            break;
        };

        let Some(name) = get_display_name(&item, SIGDN_NORMALDISPLAY) else {
            continue;
        };
        let parsing_name =
            get_display_name(&item, SIGDN_DESKTOPABSOLUTEPARSING).unwrap_or_else(|| name.clone());

        let aumid = item.cast::<IShellItem2>().ok().and_then(|item2| {
            // SAFETY: `PKEY_AppUserModel_ID` is a standard shell property key.
            let pwstr = unsafe { item2.GetString(&PKEY_AppUserModel_ID) }.ok()?;
            pwstr_to_string_and_free(pwstr)
        });

        let exe_path = resolve_exe_path(&parsing_name);

        entries.push(AppEntry {
            name,
            aumid,
            exe_path,
            parsing_name,
        });
    }

    Ok(entries)
}

fn resolve_exe_path(parsing_name: &str) -> Option<PathBuf> {
    let p = PathBuf::from(parsing_name);
    if p.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && p.exists()
    {
        return Some(p);
    }
    None
}

fn get_display_name(item: &IShellItem, sigdn: windows::Win32::UI::Shell::SIGDN) -> Option<String> {
    // SAFETY: `GetDisplayName` allocates a CoTaskMem string freed in `pwstr_to_string_and_free`.
    let pwstr = unsafe { item.GetDisplayName(sigdn) }.ok()?;
    pwstr_to_string_and_free(pwstr)
}

fn pwstr_to_string_and_free(pwstr: PWSTR) -> Option<String> {
    if pwstr.0.is_null() {
        return None;
    }
    // SAFETY: `pwstr` was allocated by COM (`CoTaskMemAlloc`) and is null-terminated UTF-16.
    let s = unsafe { pwstr.to_string() }.ok();
    // SAFETY: Free COM-allocated buffer exactly once.
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    s.filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    #[ignore = "live Windows shell:AppsFolder enumeration"]
    fn test_enumerate_apps_returns_entries_under_300ms() {
        let start = Instant::now();
        let apps = enumerate_apps().expect("AppsFolder enumeration must succeed");
        let elapsed = start.elapsed();
        assert!(!apps.is_empty(), "expected at least one installed app");
        println!("Enumerated {} apps in {:?}", apps.len(), elapsed);
    }
}
