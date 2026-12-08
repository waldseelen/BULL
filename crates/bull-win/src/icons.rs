use std::ffi::{OsStr, c_void};
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;

use bull_core::item::Target;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, ReleaseDC,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::core::PCWSTR;

use crate::error::WinError;

/// Extracts a `size x size` RGBA8 icon for `target` via `IShellItemImageFactory`.
///
/// # Errors
/// Returns `WinError::Api` if the shell item or bitmap cannot be extracted.
pub fn extract_icon_rgba(target: &Target, size: u32) -> Result<(u32, u32, Vec<u8>), WinError> {
    let parsing_path = match target {
        Target::App {
            aumid,
            exe_path,
            parsing_name,
        } => {
            if let Some(exe) = exe_path
                && exe.exists()
            {
                exe.to_string_lossy().into_owned()
            } else if let Some(id) = aumid {
                format!("shell:AppsFolder\\{id}")
            } else {
                format!("shell:AppsFolder\\{parsing_name}")
            }
        }
        Target::File(p) | Target::Folder(p) => p.to_string_lossy().into_owned(),
        Target::Command(_) => {
            return Err(WinError::Api {
                operation: "extract_icon_rgba",
                message: "internal commands do not have shell icons".to_owned(),
                source: None,
            });
        }
    };

    // SAFETY: Initialize COM STA for this worker call and uninitialize if we initialized it.
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let com_ok = hr.is_ok();

    let res = extract_from_parsing_name(&parsing_path, size);

    if com_ok {
        // SAFETY: Matches successful `CoInitializeEx`.
        unsafe { CoUninitialize() };
    }
    res
}

fn extract_from_parsing_name(
    parsing_path: &str,
    size: u32,
) -> Result<(u32, u32, Vec<u8>), WinError> {
    let wide = to_wide(parsing_path);
    // SAFETY: `wide` is a valid null-terminated UTF-16 string.
    let factory: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }
            .map_err(|e| WinError::from_windows("SHCreateItemFromParsingName", e))?;

    let dim = i32::try_from(size).unwrap_or(32);
    let sz = SIZE { cx: dim, cy: dim };
    // SAFETY: `factory` is a valid COM interface; returned `HBITMAP` is freed via `DeleteObject`.
    let hbitmap = unsafe { factory.GetImage(sz, SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT) }
        .map_err(|e| WinError::from_windows("IShellItemImageFactory::GetImage", e))?;

    let res = hbitmap_to_rgba(hbitmap);

    // SAFETY: `hbitmap` was returned by `GetImage` and must be freed with `DeleteObject`.
    unsafe {
        let _ = DeleteObject(hbitmap);
    }

    res
}

fn hbitmap_to_rgba(
    hbitmap: windows::Win32::Graphics::Gdi::HBITMAP,
) -> Result<(u32, u32, Vec<u8>), WinError> {
    let mut bmp = BITMAP::default();
    let bmp_size = i32::try_from(size_of::<BITMAP>()).unwrap_or(32);
    // SAFETY: `bmp` is a writable `BITMAP` struct of size `bmp_size`.
    let got = unsafe { GetObjectW(hbitmap, bmp_size, Some((&raw mut bmp).cast::<c_void>())) };
    if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
        return Err(WinError::Api {
            operation: "GetObjectW",
            message: "invalid HBITMAP dimensions".to_owned(),
            source: None,
        });
    }

    let w = u32::try_from(bmp.bmWidth).unwrap_or(0);
    let h = u32::try_from(bmp.bmHeight).unwrap_or(0);
    let pixel_count = usize::try_from(w)
        .unwrap_or(0)
        .saturating_mul(usize::try_from(h).unwrap_or(0));
    let mut buf = vec![0_u8; pixel_count.saturating_mul(4)];

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(40),
            biWidth: bmp.bmWidth,
            // Negative height requests top-down DIB so rows are already in UI order.
            biHeight: -bmp.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    // SAFETY: Acquire screen DC, read 32-bit BGRA pixels into `buf`, and release DC.
    let lines = unsafe {
        let hdc = GetDC(None);
        let n = GetDIBits(
            hdc,
            hbitmap,
            0,
            h,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &raw mut bmi,
            DIB_RGB_COLORS,
        );
        let _ = ReleaseDC(None, hdc);
        n
    };

    if lines == 0 {
        return Err(WinError::Api {
            operation: "GetDIBits",
            message: "failed to copy bitmap pixels".to_owned(),
            source: None,
        });
    }

    // Convert BGRA -> RGBA in place.
    for px in buf.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }

    Ok((w, h, buf))
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}
