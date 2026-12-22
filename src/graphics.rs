use super::*;
use std::collections::HashMap;
use windows::{
    Win32::{
        Foundation::RECT as Rect,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC as DC,
        },
    },
    core::{Result, w},
};

mod surface;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Regular,
    Medium,
    /// Right-aligned body text.
    Trailing,
    /// Centred Segoe MDL2 glyph.
    Icon,
}

fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 255) as f32 / 255.,
        g: ((rgb >> 8) & 255) as f32 / 255.,
        b: (rgb & 255) as f32 / 255.,
        a,
    }
}
fn rect([x, y, w, h]: [f32; 4]) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn rounded(area: [f32; 4], radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(area),
        radiusX: radius,
        radiusY: radius,
    }
}
pub struct Canvas {
    rt: ID2D1DCRenderTarget,
    write: IDWriteFactory,
    families: [windows::core::PCWSTR; 2],
    formats: HashMap<(u32, Face), IDWriteTextFormat>,
    brush: ID2D1SolidColorBrush,
    pub images: HashMap<String, Vec<u8>>,
    scale: f32,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    size: SIZE,
}

/// The optical sizes ship with Windows 11; older systems use Segoe UI.
fn families(write: &IDWriteFactory) -> [windows::core::PCWSTR; 2] {
    let installed = |name| unsafe {
        let mut fonts = None;
        let (mut index, mut exists) = (0, Default::default());
        write.GetSystemFontCollection(&mut fonts, false).is_ok()
            && fonts.is_some_and(|f| f.FindFamilyName(name, &mut index, &mut exists).is_ok())
            && exists.as_bool()
    };
    [
        w!("Segoe UI Variable Text"),
        w!("Segoe UI Variable Display"),
    ]
    .map(|name| {
        if installed(name) {
            name
        } else {
            w!("Segoe UI")
        }
    })
}

impl Canvas {
    pub fn new() -> Result<Self> {
        unsafe {
            let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let rt = f.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                ..Default::default()
            })?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let brush = rt.CreateSolidColorBrush(&color(0, 1.), None)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self {
                rt,
                families: families(&write),
                write,
                formats: HashMap::new(),
                brush,
                images: HashMap::new(),
                scale: 1.,
                dc: CreateCompatibleDC(null_mut()),
                bitmap: null_mut(),
                old: null_mut(),
                size: SIZE::default(),
            })
        }
    }
    pub fn begin(&mut self, width: f32, height: f32, scale: f32) -> Result<()> {
        unsafe {
            self.scale = scale;
            let (w, h) = (
                (width * scale).ceil() as i32,
                (height * scale).ceil() as i32,
            );
            if self.size.cx != w || self.size.cy != h {
                let mut bits = null_mut();
                let bm = CreateDIBSection(
                    self.dc,
                    &bitmap_info(w, h),
                    DIB_RGB_COLORS,
                    &mut bits,
                    null_mut(),
                    0,
                );
                if bm.is_null() {
                    return Err(windows::core::Error::from_thread());
                }
                let old = SelectObject(self.dc, bm);
                if self.bitmap.is_null() {
                    self.old = old
                } else {
                    DeleteObject(self.bitmap);
                }
                self.bitmap = bm;
                self.size = SIZE { cx: w, cy: h };
                self.rt.BindDC(
                    DC(self.dc),
                    &Rect {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    },
                )?;
            }
            self.rt.SetDpi(96. * scale, 96. * scale);
            self.rt.BeginDraw();
            self.rt.Clear(None);
            Ok(())
        }
    }
    pub fn finish(&self, w: HWND, pos: POINT) -> Result<()> {
        unsafe {
            self.rt.EndDraw(None, None)?;
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                BlendFlags: 0,
            };
            if UpdateLayeredWindow(
                w,
                null_mut(),
                &pos,
                &self.size,
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(windows::core::Error::from_thread());
            }
            Ok(())
        }
    }
    pub fn fill(&self, area: [f32; 4], radius: f32, rgb: u32, alpha: f32) {
        unsafe {
            self.brush.SetColor(&color(rgb, alpha));
            self.rt
                .FillRoundedRectangle(&rounded(area, radius), &self.brush)
        }
    }
    /// A hairline of one physical pixel on the pixel grid.
    pub fn rule(&self, x: f32, y: f32, width: f32, rgb: u32, alpha: f32) {
        let y = (y * self.scale).round() / self.scale;
        self.fill([x, y, width, 1. / self.scale], 0., rgb, alpha)
    }
    fn format(&mut self, size: u32, face: Face) -> Option<IDWriteTextFormat> {
        if let Some(f) = self.formats.get(&(size, face)) {
            return Some(f.clone());
        }
        unsafe {
            let [text, display] = self.families;
            let f = self
                .write
                .CreateTextFormat(
                    if face == Face::Icon {
                        w!("Segoe MDL2 Assets")
                    } else if size >= 22 {
                        display
                    } else {
                        text
                    },
                    None,
                    if face == Face::Medium {
                        DWRITE_FONT_WEIGHT_MEDIUM
                    } else {
                        DWRITE_FONT_WEIGHT_NORMAL
                    },
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size as f32,
                    w!("en-US"),
                )
                .ok()?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            match face {
                Face::Icon => {
                    let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                }
                Face::Trailing => {
                    let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
                }
                _ => {
                    if let Ok(sign) = self.write.CreateEllipsisTrimmingSign(&f) {
                        let trimming = DWRITE_TRIMMING {
                            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                            ..Default::default()
                        };
                        let _ = f.SetTrimming(&trimming, &sign);
                    }
                }
            }
            self.formats.insert((size, face), f.clone());
            Some(f)
        }
    }
    pub fn text(&mut self, s: &str, area: [f32; 4], size: u32, face: Face, rgb: u32) {
        let Some(format) = self.format(size, face) else {
            return;
        };
        unsafe {
            self.brush.SetColor(&color(rgb, 1.));
            self.rt.DrawText(
                &s.encode_utf16().collect::<Vec<_>>(),
                &format,
                &rect(area),
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            )
        }
    }
    pub fn measure(&mut self, s: &str, size: u32) -> f32 {
        let Some(f) = self.format(size, Face::Regular) else {
            return 0.;
        };
        unsafe {
            let Ok(layout) = self.write.CreateTextLayout(
                &s.encode_utf16().collect::<Vec<_>>(),
                &f,
                20000.,
                100.,
            ) else {
                return 0.;
            };
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            m.widthIncludingTrailingWhitespace
        }
    }
    pub fn image(&self, key: &str, x: f32, y: f32, d: f32) -> bool {
        let Some(buf) = self.images.get(key) else {
            return false;
        };
        let mut side = ((buf.len() / 4) as f64).sqrt() as usize;
        let target = (d * self.scale).round().max(1.) as usize;
        let small;
        let pixels = if side > target {
            small = downscale(buf, side, target);
            side = target;
            &small
        } else {
            buf
        };
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.,
            dpiY: 96.,
        };
        let snap = |v: f32| (v * self.scale).round() / self.scale;
        unsafe {
            if let Ok(b) = self.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: side as u32,
                    height: side as u32,
                },
                Some(pixels.as_ptr().cast()),
                side as u32 * 4,
                &props,
            ) {
                let drawn = target as f32 / self.scale;
                self.rt.DrawBitmap(
                    &b,
                    Some(&rect([snap(x), snap(y), drawn, drawn])),
                    1.,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
                return true;
            }
        }
        false
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
impl Canvas {
    pub fn capture(&self, path: &std::path::Path) {
        let mut bm = BITMAP::default();
        unsafe {
            GetObjectW(
                self.bitmap,
                size_of::<BITMAP>() as i32,
                (&mut bm as *mut BITMAP).cast(),
            );
            let w = self.size.cx as u32;
            let h = self.size.cy as u32;
            let mut map = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
            let buf = map.data_mut();
            std::ptr::copy_nonoverlapping(bm.bmBits.cast(), buf.as_mut_ptr(), buf.len());
            for p in buf.as_chunks_mut::<4>().0 {
                p.swap(0, 2)
            }
            map.save_png(path).unwrap()
        }
    }
}
