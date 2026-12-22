use super::*;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Registry::*;
pub fn file(name: &str) -> PathBuf {
    let base = if let Some(p) = std::env::var_os("BULL_TEST_PROFILE") {
        PathBuf::from(p)
    } else {
        PathBuf::from(
            std::env::var_os(if name == "config.toml" {
                "APPDATA"
            } else {
                "LOCALAPPDATA"
            })
            .expect("Windows profile unavailable"),
        )
        .join("BULL")
    };
    base.join(name)
}
pub fn atomic(p: &Path, data: &str) -> Result<(), String> {
    let temp = p.with_extension(format!("{}.tmp", std::process::id()));
    let write = || -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(p.parent().unwrap())?;
        let mut f = std::fs::File::create(&temp)?;
        f.write_all(data.as_bytes())?;
        f.sync_all()?;
        drop(f);
        if unsafe {
            MoveFileExW(
                wide(&temp.to_string_lossy()).as_ptr(),
                wide(&p.to_string_lossy()).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    };
    write().map_err(|e| format!("Save failed: {e}"))
}
pub fn save(c: &Config) -> Result<(), String> {
    c.validate()?;
    let data = toml::to_string_pretty(c).map_err(|e| e.to_string())?;
    atomic(&file("config.toml"), &data)?;
    if atomic(&file("last-good.toml"), &data).is_err() {
        log("Could not write backup")
    }
    Ok(())
}
pub fn unchanged(active: &Config) -> Result<(), String> {
    let raw = std::fs::read_to_string(file("config.toml"))
        .map_err(|_| "Cannot read config. Restore it before saving.")?;
    let disk =
        Config::parse(&raw).map_err(|_| "Config contains errors. Fix them before saving.")?;
    if &disk != active {
        return Err("Config changed externally. Reopen Settings before saving.".into());
    }
    Ok(())
}
pub fn backup(c: &Config) {
    if let Ok(raw) = toml::to_string_pretty(c)
        && std::fs::read_to_string(file("last-good.toml"))
            .ok()
            .as_ref()
            != Some(&raw)
        && atomic(&file("last-good.toml"), &raw).is_err()
    {
        log("Could not write backup")
    }
}
pub fn load() -> Result<Config, String> {
    let path = file("config.toml");
    if !path.exists() {
        let c = Config::default();
        save(&c)?;
        return Ok(c);
    }
    Config::parse(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
}
pub fn log(msg: &str) {
    use std::io::Write;
    let p = file(&format!("logs/{}.log", now() / 86400));
    if std::fs::create_dir_all(p.parent().unwrap()).is_ok()
        && let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(p)
    {
        let _ = writeln!(f, "{} {msg}", now());
    }
}
pub fn startup(on: bool) -> Result<(), String> {
    if isolated() {
        return Ok(());
    }
    unsafe {
        let mut key = null_mut();
        let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            null(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        ) != 0
        {
            return Err("Startup registration unavailable".into());
        }
        let name = wide("BULL");
        let code = if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let data = wide(&format!("\"{}\" --hidden", exe.display()));
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(key, name.as_ptr())
        };
        RegCloseKey(key);
        if code == 0 || (!on && code == 2) {
            Ok(())
        } else {
            Err(format!("Startup registration failed ({code})"))
        }
    }
}
const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub fn setting(name: &str) -> bool {
    let mut n = 1u32;
    let mut len = 4;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(THEME).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut n as *mut u32).cast(),
            &mut len,
        );
    }
    n != 0
}
pub fn toggle() -> Result<bool, String> {
    let light = !setting("AppsUseLightTheme");
    if isolated() {
        return Ok(light);
    }
    unsafe {
        let mut key = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(THEME).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != 0
        {
            return Err("Cannot change Windows theme".into());
        }
        let mut ok = true;
        for n in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
            ok &= RegSetValueExW(
                key,
                wide(n).as_ptr(),
                0,
                REG_DWORD,
                (light as u32).to_le_bytes().as_ptr(),
                4,
            ) == 0
        }
        RegCloseKey(key);
        if !ok {
            return Err("Windows theme update failed".into());
        }
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            wide("ImmersiveColorSet").as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            100,
            null_mut(),
        );
    }
    Ok(light)
}
