use super::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

pub struct Palette {
    pub bg: u32,
    pub fg: u32,
    pub muted: u32,
    pub edge: u32,
    pub stroke: f32,
}

impl Palette {
    pub fn new(light: bool) -> Self {
        if light {
            Self {
                bg: 0xf7f9fc,
                fg: 0x171b23,
                muted: 0x525965,
                edge: 0x606979,
                stroke: 0.26,
            }
        } else {
            Self {
                bg: 0x191d24,
                fg: 0xf7f8fa,
                muted: 0xb7bfcc,
                edge: 0xffffff,
                stroke: 0.22,
            }
        }
    }
}

pub fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Calc => "\u{e8ef}",
        Kind::Folder => "\u{e838}",
        Kind::App => "\u{e74c}",
        Kind::Command => "\u{e756}",
        Kind::Shutdown => "\u{e7e8}",
        Kind::Error => "\u{e7ba}",
        Kind::Url | Kind::Web => "\u{e774}",
        _ => "\u{e8a5}",
    }
}

pub fn action_icon(kind: Kind, running: bool) -> &'static str {
    match kind {
        Kind::Calc => "\u{e8c8}",
        Kind::Shutdown | Kind::Error => kind_icon(kind),
        Kind::Web => "\u{e721}",
        Kind::Command => "\u{e768}",
        _ if running => "\u{e8ab}",
        _ => "\u{e8a7}",
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Shape {
    pub panels: [([f32; 4], f32); 2],
    scale: f32,
    height: f32,
}

impl Shape {
    pub fn new(p: &Placement, left: f32, count: usize) -> Self {
        Self {
            panels: [
                ([0., 0., WIDTH, p.panel_h], 21.),
                (
                    [left - 13., p.dock_y, count as f32 * 55. + 26., DOCK_H],
                    24.,
                ),
            ],
            scale: p.scale,
            height: p.total_h,
        }
    }
    fn region(self) -> HRGN {
        let px = |v: f32| (v * self.scale).round() as i32;
        unsafe {
            let [panel, dock] = self.panels.map(|([x, y, w, h], r)| {
                CreateRoundRectRgn(
                    px(x) + 1,
                    px(y) + 1,
                    px(x + w),
                    px(y + h),
                    px(r * 2.),
                    px(r * 2.),
                )
            });
            if panel.is_null() || dock.is_null() || CombineRgn(panel, panel, dock, RGN_OR) == 0 {
                DeleteObject(panel);
                DeleteObject(dock);
                return null_mut();
            }
            DeleteObject(dock);
            panel
        }
    }
}

// The launcher is per-pixel layered. Give DWM a separate, non-activating
// surface behind it so the desktop remains visible between panel and dock.
#[derive(Default)]
pub struct Backdrop {
    window: HWND,
    last: Option<(i32, i32, Shape, bool)>,
    unsupported: bool,
}

impl Backdrop {
    pub fn hide(&mut self) {
        if self.last.take().is_some() {
            unsafe {
                ShowWindow(self.window, SW_HIDE);
            }
        }
    }
    pub fn show(&mut self, launcher: HWND, pos: POINT, shape: Shape, light: bool) {
        let current = (pos.x, pos.y, shape, light);
        if self.unsupported || self.last == Some(current) {
            return;
        }
        unsafe {
            if self.window.is_null() {
                self.window = CreateWindowExW(
                    WS_EX_TOPMOST
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOOLWINDOW
                        | WS_EX_NOREDIRECTIONBITMAP
                        | WS_EX_TRANSPARENT,
                    wide("STATIC").as_ptr(),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    GetModuleHandleW(null()),
                    null(),
                );
                // DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW (desktop acrylic).
                let acrylic = 3i32;
                if self.window.is_null()
                    || DwmSetWindowAttribute(self.window, 38, (&acrylic as *const i32).cast(), 4)
                        < 0
                {
                    self.unsupported = true;
                    return;
                }
            }
            if self.last.is_none_or(|(_, _, _, l)| l != light) {
                let dark = i32::from(!light);
                DwmSetWindowAttribute(self.window, 20, (&dark as *const i32).cast(), 4);
            }
            if self.last.is_none_or(|(_, _, s, _)| s != shape) {
                let r = shape.region();
                if r.is_null() || SetWindowRgn(self.window, r, 0) == 0 {
                    DeleteObject(r);
                    self.hide();
                    return;
                }
            }
            if SetWindowPos(
                self.window,
                launcher,
                pos.x,
                pos.y,
                (WIDTH * shape.scale).ceil() as i32,
                (shape.height * shape.scale).ceil() as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) != 0
            {
                self.last = Some(current);
            } else {
                self.hide();
            }
        }
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        if !self.window.is_null() {
            unsafe {
                DestroyWindow(self.window);
            }
        }
    }
}
