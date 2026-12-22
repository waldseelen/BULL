use super::*;
use std::{os::windows::process::CommandExt, path::Path, process::Command};
use windows_sys::Win32::{
    System::{DataExchange::*, Memory::*},
    UI::Shell::*,
};
pub fn launch(w: HWND, target: &str, verb: &str) -> Result<(), String> {
    if isolated() {
        return Ok(());
    }
    if target.is_empty() || target.contains('\0') {
        return Err("Invalid target".into());
    }
    if !local_root(target)
        && !target.starts_with("\\\\")
        && !target.starts_with("shell:AppsFolder\\")
        && !target.starts_with("::{")
        && !(verb == "open" && web(target).is_some() && target.contains("://"))
    {
        return Err("Unsupported destination".into());
    }
    unsafe {
        let n = ShellExecuteW(
            w,
            wide(verb).as_ptr(),
            wide(target).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as isize;
        if n <= 32 {
            Err(format!("Windows could not open this item ({n})"))
        } else {
            Ok(())
        }
    }
}
pub fn clipboard(w: HWND, s: &str) -> Result<(), String> {
    if isolated() {
        return Ok(());
    }
    let data = wide(s);
    unsafe {
        if OpenClipboard(w) == 0 {
            return Err("Clipboard in use".into());
        }
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        let ptr = if mem.is_null() {
            null_mut()
        } else {
            GlobalLock(mem)
        };
        let mut done = false;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast(), data.len());
            GlobalUnlock(mem);
            done = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null()
        }
        if !done && !mem.is_null() {
            GlobalFree(mem);
        }
        CloseClipboard();
        if done {
            Ok(())
        } else {
            Err("Clipboard write failed".into())
        }
    }
}
pub fn is_text(p: &str) -> bool {
    Path::new(p).extension().and_then(|e|e.to_str()).is_some_and(|e|"md txt json toml yaml yml csv log ini env xml html css rs ts tsx js jsx py c cpp h hpp ps1 sh bat".split_whitespace().any(|v|v.eq_ignore_ascii_case(e)))
}
fn content(w: HWND, p: &str) -> Result<(), String> {
    use std::io::Read;
    if !is_text(p) {
        return Err("Not a supported text file".into());
    }
    let mut buf = vec![];
    std::fs::File::open(p)
        .map_err(|e| e.to_string())?
        .take(2097153)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() > 2097152 {
        return Err("Text files must be 2 MB or smaller".into());
    }
    clipboard(
        w,
        std::str::from_utf8(&buf).map_err(|_| "File is not valid UTF-8")?,
    )
}
fn system(exe: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join(exe)
}
pub fn shutdown_args(sec: Option<u32>) -> Vec<String> {
    if let Some(n) = sec {
        vec!["/s".into(), "/t".into(), n.to_string()]
    } else {
        vec!["/a".into()]
    }
}
pub fn power(w: HWND, s: &str, c: &Config) -> Result<(), String> {
    let sec = shutdown(s, &c.shutdown_prefix).ok_or("Invalid shutdown request")?;
    if sec == Some(0) && !native::ask(w, "Shut down Windows now? Unsaved work may be lost.") {
        return Err("Shutdown cancelled".into());
    }
    if isolated() {
        return Ok(());
    }
    let result = Command::new(system("System32\\shutdown.exe"))
        .args(shutdown_args(sec))
        .creation_flags(0x08000000)
        .status()
        .map_err(|e| e.to_string())?;
    if result.success() {
        Ok(())
    } else {
        Err(format!("Shutdown command failed ({result})"))
    }
}
pub fn execute(w: HWND, r: &Row, action: &str, run: usize, c: &Config) -> Result<(), String> {
    let p = if r.kind == Kind::App {
        &r.exe
    } else {
        &r.target
    };
    if action == "copy" {
        return clipboard(w, if p.is_empty() { &r.title } else { p });
    }
    if matches!(r.kind, Kind::Web | Kind::Url) {
        for url in r.target.lines() {
            if web(url).is_none() {
                return Err("Invalid URL".into());
            }
            launch(w, url, "open")?
        }
        return Ok(());
    }
    if r.kind == Kind::Calc {
        return clipboard(w, &r.target);
    }
    if action == "content" {
        return content(w, p);
    }
    if action == "reveal" || action == "terminal" {
        if p.is_empty() {
            return Err("Location unavailable".into());
        }
        if isolated() {
            return Ok(());
        }
        let mut cmd = if action == "terminal" {
            let mut cmd = Command::new(system("System32\\cmd.exe"));
            let path = Path::new(p);
            cmd.current_dir(if path.is_dir() {
                path
            } else {
                path.parent().ok_or("Missing folder")?
            })
            .arg("/d")
            .creation_flags(0x10);
            cmd
        } else {
            let mut cmd = Command::new(system("explorer.exe"));
            cmd.arg("/select,").arg(p);
            cmd
        };
        return cmd.spawn().map(|_| ()).map_err(|e| e.to_string());
    }
    if r.kind == Kind::App {
        if run != 0 && c.switch_running && action == "activate" && !isolated() {
            unsafe {
                let target = run as HWND;
                if IsWindow(target) != 0 {
                    if IsIconic(target) != 0 {
                        ShowWindowAsync(target, SW_RESTORE);
                    }
                    if SetForegroundWindow(target) != 0 {
                        return Ok(());
                    }
                    return Err("Windows blocked the window switch".into());
                }
            }
        }
        let verb = if action == "elevate" { "runas" } else { "open" };
        if !p.is_empty() && Path::new(p).exists() {
            return launch(w, p, verb);
        }
        if !r.aumid.is_empty() {
            return launch(w, &format!("shell:AppsFolder\\{}", r.aumid), verb);
        }
        return launch(w, &r.target, verb);
    }
    if !Path::new(p).exists() {
        return Err("Path unavailable or access denied".into());
    }
    launch(
        w,
        p,
        match action {
            "elevate" => "runas",
            "openas" => "openas",
            _ => "open",
        },
    )
}
pub fn browse(w: HWND) -> Option<String> {
    unsafe {
        let caption = wide("Choose a folder to index");
        let opt = BROWSEINFOW {
            hwndOwner: w,
            lpszTitle: caption.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            ..Default::default()
        };
        let p = SHBrowseForFolderW(&opt);
        if p.is_null() {
            return None;
        }
        let mut buf = [0u16; 260];
        let ok = SHGetPathFromIDListW(p, buf.as_mut_ptr());
        CoTaskMemFree(p.cast());
        (ok != 0).then(|| from_wide(&buf))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_shutdown() {
        assert_eq!(shutdown_args(None), ["/a"]);
        assert_eq!(shutdown_args(Some(3600)), ["/s", "/t", "3600"])
    }
    #[test]
    fn text_types() {
        assert!(is_text("hello.MD"));
        assert!(!is_text("secret.exe"))
    }
}
