use super::*;
use windows::{
    Win32::{
        Foundation::{PROPERTYKEY, SIZE},
        System::Com::CoTaskMemFree,
        UI::Shell::*,
    },
    core::{Interface, PCWSTR, PWSTR},
};
fn take(s: windows::core::Result<PWSTR>) -> String {
    let Ok(p) = s else { return String::new() };
    unsafe {
        let v = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        v
    }
}
pub fn discover(c: &Config) -> windows::core::Result<Vec<Row>> {
    let mut a = vec![];
    if !c.sources.apps.enabled {
        return Ok(a);
    }
    let mut ids = std::collections::HashSet::new();
    unsafe {
        let root: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = root.BindToHandler(None, &BHID_EnumItems)?;
        let key = |guid, pid| PROPERTYKEY {
            fmtid: windows::core::GUID::from_u128(guid),
            pid,
        };
        loop {
            let mut pair = [None];
            items.Next(&mut pair, None)?;
            let Some(item) = pair[0].take() else { break };
            let name = take(item.GetDisplayName(SIGDN_NORMALDISPLAY));
            if name.trim().is_empty() || c.sources.apps.exclude.iter().any(|p| glob(p, &name)) {
                continue;
            }
            let parsing = take(item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING));
            let mut row = Row::new(Kind::App, &name, &parsing);
            if let Ok(info) = item.cast::<IShellItem2>() {
                row.aumid = take(info.GetString(&key(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3, 5)));
                let exe = take(info.GetString(&key(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25, 2)));
                if exe.to_ascii_lowercase().ends_with(".exe")
                    && local_root(&exe)
                    && std::path::Path::new(&exe).is_file()
                {
                    row.exe = exe
                }
            }
            if !row.target.starts_with("shell:")
                && !row.target.starts_with("::{")
                && !local_root(&row.target)
            {
                row.target = format!("shell:AppsFolder\\{}", row.target)
            }
            if ids.insert(row.id()) {
                a.push(row)
            }
        }
    }
    Ok(a)
}
pub fn icon(target: &str) -> Option<Vec<u8>> {
    if target.starts_with("\\\\") {
        return None;
    }
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide(target).as_ptr()), None).ok()?;
        let bm = factory
            .GetImage(SIZE { cx: 48, cy: 48 }, SIIGBF_ICONONLY | SIIGBF_SCALEUP)
            .ok()?;
        let mut bmp: BITMAP = zeroed();
        GetObjectW(
            bm.0,
            size_of::<BITMAP>() as i32,
            (&mut bmp as *mut BITMAP).cast(),
        );
        let (w, h) = (bmp.bmWidth, bmp.bmHeight);
        let mut out = None;
        if w == h && w > 0 && w <= 256 {
            let mut info = bitmap_info(w, h);
            let dc = GetDC(null_mut());
            let mut bytes = vec![0; (w * h * 4) as usize];
            let n = GetDIBits(
                dc,
                bm.0,
                0,
                h as u32,
                bytes.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            ReleaseDC(null_mut(), dc);
            if n == h {
                out = Some(bytes)
            }
        }
        DeleteObject(bm.0);
        out
    }
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetApplicationUserModelId(process: HANDLE, size: *mut u32, id: *mut u16) -> i32;
}
unsafe extern "system" fn enumerate(w: HWND, ptr: isize) -> i32 {
    unsafe {
        if IsWindowVisible(w) == 0
            || !GetWindow(w, GW_OWNER).is_null()
            || GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
        {
            return 1;
        }
        let mut cloaked = 0u32;
        windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
            w,
            14,
            (&mut cloaked as *mut u32).cast(),
            4,
        );
        if cloaked != 0 {
            return 1;
        }
        let list = &mut *(ptr as *mut Vec<(usize, String, String)>);
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return 1;
        }
        let mut exe = [0; 2048];
        let mut len = 2048;
        let path = if QueryFullProcessImageNameW(p, 0, exe.as_mut_ptr(), &mut len) != 0 {
            String::from_utf16_lossy(&exe[..len as usize])
        } else {
            String::new()
        };
        let mut id = [0; 512];
        let mut n = 512;
        let app = if GetApplicationUserModelId(p, &mut n, id.as_mut_ptr()) == 0 {
            from_wide(&id)
        } else {
            String::new()
        };
        CloseHandle(p);
        list.push((w as usize, app, path));
        1
    }
}
pub fn running(rows: &[Row]) -> Vec<usize> {
    if !rows.iter().any(|r| r.kind == Kind::App) {
        return vec![0; rows.len()];
    }
    let mut v: Vec<(usize, String, String)> = vec![];
    unsafe {
        EnumWindows(Some(enumerate), (&mut v as *mut Vec<_>) as isize);
    }
    rows.iter()
        .map(|r| {
            v.iter()
                .find(|x| !r.aumid.is_empty() && x.1.eq_ignore_ascii_case(&r.aumid))
                .or_else(|| {
                    v.iter()
                        .find(|x| !r.exe.is_empty() && x.2.eq_ignore_ascii_case(&r.exe))
                })
                .map_or(0, |x| x.0)
        })
        .collect()
}
