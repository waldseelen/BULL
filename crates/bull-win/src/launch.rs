use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use bull_core::item::Target;
use bull_core::shutdown::ShutdownIntent;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
use windows::core::PCWSTR;

use crate::error::WinError;

/// Launches an indexed `Target` via `ShellExecuteW` with an explicit verb (`open` or `runas`).
///
/// # Errors
/// Returns `WinError::Launch` if the target does not exist or `ShellExecuteW` returns <= 32.
pub fn open_target(target: &Target, as_admin: bool) -> Result<(), WinError> {
    let verb = if as_admin { "runas" } else { "open" };
    match target {
        Target::App {
            aumid,
            exe_path,
            parsing_name,
        } => {
            if let Some(exe) = exe_path
                && exe.exists()
            {
                return shell_execute(verb, &exe.to_string_lossy(), None);
            }
            if let Some(id) = aumid {
                let shell_uri = format!("shell:AppsFolder\\{id}");
                return shell_execute(verb, &shell_uri, None);
            }
            let shell_uri = format!("shell:AppsFolder\\{parsing_name}");
            shell_execute(verb, &shell_uri, None)
        }
        Target::File(path) | Target::Folder(path) => {
            if !path.exists() {
                return Err(WinError::Launch {
                    target: path.display().to_string(),
                    message: "path no longer exists".to_owned(),
                });
            }
            shell_execute(verb, &path.to_string_lossy(), None)
        }
        Target::Command(_) => Err(WinError::Launch {
            target: "internal command".to_owned(),
            message: "internal commands are handled by the app layer".to_owned(),
        }),
    }
}

/// Opens a validated `http://` or `https://` URL in the user's default browser.
///
/// # Errors
/// Returns `WinError::Launch` if the URL scheme is not `http://` or `https://`, or if launch fails.
pub fn open_url(url: &str) -> Result<(), WinError> {
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(WinError::Launch {
            target: url.to_owned(),
            message: "only http:// and https:// URLs are allowed".to_owned(),
        });
    }
    shell_execute("open", url, None)
}

/// Reveals `path` in Windows Explorer via `explorer.exe /select,"<path>"`.
///
/// # Errors
/// Returns `WinError::Launch` if `ShellExecuteW` fails.
pub fn reveal_in_explorer(path: &Path) -> Result<(), WinError> {
    let args = format!("/select,\"{}\"", path.display());
    shell_execute("open", "explorer.exe", Some(&args))
}

/// Executes a validated Windows shutdown timer command (`shutdown.exe /s /t <secs>` or `/a`).
///
/// # Errors
/// Returns `WinError::Launch` if `ShellExecuteW` fails.
pub fn run_shutdown(intent: ShutdownIntent) -> Result<(), WinError> {
    let args = match intent {
        ShutdownIntent::Abort => "/a".to_owned(),
        ShutdownIntent::Schedule { seconds, .. } => format!("/s /t {seconds}"),
    };
    shell_execute_hidden("open", "shutdown.exe", Some(&args))
}

fn shell_execute(verb: &str, file: &str, params: Option<&str>) -> Result<(), WinError> {
    shell_execute_with_show(verb, file, params, SW_SHOWNORMAL)
}

fn shell_execute_hidden(verb: &str, file: &str, params: Option<&str>) -> Result<(), WinError> {
    shell_execute_with_show(verb, file, params, SW_HIDE)
}

fn shell_execute_with_show(
    verb: &str,
    file: &str,
    params: Option<&str>,
    show: windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD,
) -> Result<(), WinError> {
    let verb_w = to_wide(verb);
    let file_w = to_wide(file);
    let params_w = params.map(to_wide);
    let params_ptr = params_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));

    // SAFETY: All strings are valid null-terminated UTF-16 buffers alive across `ShellExecuteW`.
    let hinst = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(file_w.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            show,
        )
    };

    // Per Win32 docs, `ShellExecuteW` returns a value > 32 on success.
    let code = hinst.0 as isize;
    if code <= 32 {
        return Err(WinError::Launch {
            target: file.to_owned(),
            message: format!("ShellExecuteW error code {code}"),
        });
    }
    Ok(())
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}
