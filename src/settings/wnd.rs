use super::appearance::{AppearanceState, Hit, Layout as AppLayout};
use super::theme::*;
use super::*;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT};

pub const APP_PREVIEW: usize = 800;
pub const BOOL_TOGGLE: usize = 801;
pub const APP_RESET: usize = 802;

pub struct WndState {
    pub old_proc: isize,
    pub k: f32,
    pub palette: Palette,
    pub bg_brush: HBRUSH,
    pub sidebar_brush: HBRUSH,
    pub card_brush: HBRUSH,
    pub input_brush: HBRUSH,
    pub font: HFONT,
    pub small: HFONT,
    pub bold: HFONT,
    pub list: Vec<Field>,
    pub appearance: AppearanceState,
    pub on_appearance: bool,
    pub detail_bool: Option<bool>,
    pub detail_switch: RECT,
    pub detail_card: RECT,
    pub app_layout: AppLayout,
    pub sidebar_w: i32,
}

impl WndState {
    pub unsafe fn rebuild_brushes(&mut self, p: Palette) {
        unsafe {
            for b in [
                self.bg_brush,
                self.sidebar_brush,
                self.card_brush,
                self.input_brush,
            ] {
                if !b.is_null() {
                    DeleteObject(b);
                }
            }
            self.palette = p;
            self.bg_brush = CreateSolidBrush(p.bg);
            self.sidebar_brush = CreateSolidBrush(p.sidebar);
            self.card_brush = CreateSolidBrush(p.card);
            self.input_brush = CreateSolidBrush(p.input_bg);
        }
    }
}

unsafe fn wnd_state(w: HWND) -> *mut WndState {
    unsafe { GetWindowLongPtrW(w, GWLP_USERDATA) as *mut WndState }
}

pub unsafe extern "system" fn settings_proc(w: HWND, m: u32, a: usize, b: isize) -> isize {
    unsafe {
        let ptr = wnd_state(w);
        if ptr.is_null() {
            return DefWindowProcW(w, m, a, b);
        }
        let st = &mut *ptr;
        let old: Option<unsafe extern "system" fn(HWND, u32, usize, isize) -> isize> =
            if st.old_proc != 0 {
                Some(std::mem::transmute::<
                    isize,
                    unsafe extern "system" fn(HWND, u32, usize, isize) -> isize,
                >(st.old_proc))
            } else {
                None
            };
        match m {
            WM_MEASUREITEM if b != 0 => {
                controls::measure_item(&mut *(b as *mut MEASUREITEMSTRUCT), st.k)
            }
            WM_DRAWITEM if b != 0 => {
                controls::draw_item(&*(b as *mut DRAWITEMSTRUCT), st, PAGES, BTN_LABELS)
            }
            WM_CTLCOLORSTATIC => {
                let hdc = a as HDC;
                let id = GetDlgCtrlID(b as HWND);
                SetTextColor(
                    hdc,
                    if id == 16 || id == 17 {
                        st.palette.muted
                    } else {
                        st.palette.fg
                    },
                );
                if id == 10 {
                    SetBkColor(hdc, st.palette.sidebar);
                    st.sidebar_brush as isize
                } else if id == 13 || id == 16 || (30..35).contains(&id) {
                    SetBkColor(hdc, st.palette.card);
                    st.card_brush as isize
                } else {
                    SetBkColor(hdc, st.palette.bg);
                    st.bg_brush as isize
                }
            }
            WM_CTLCOLOREDIT => {
                let hdc = a as HDC;
                SetTextColor(hdc, st.palette.fg);
                SetBkColor(hdc, st.palette.input_bg);
                st.input_brush as isize
            }
            WM_CTLCOLORLISTBOX => {
                let hdc = a as HDC;
                let id = GetDlgCtrlID(b as HWND);
                if id == 12 {
                    SetBkColor(hdc, st.palette.sidebar);
                    st.sidebar_brush as isize
                } else {
                    SetBkColor(hdc, st.palette.card);
                    st.card_brush as isize
                }
            }
            WM_ERASEBKGND => {
                let hdc = a as HDC;
                let mut rc = RECT::default();
                GetClientRect(w, &mut rc);
                FillRect(
                    hdc,
                    &RECT {
                        right: st.sidebar_w,
                        ..rc
                    },
                    st.sidebar_brush,
                );
                FillRect(
                    hdc,
                    &RECT {
                        left: st.sidebar_w,
                        ..rc
                    },
                    st.bg_brush,
                );
                line(
                    hdc,
                    st.sidebar_w,
                    0,
                    st.sidebar_w,
                    rc.bottom,
                    st.palette.divider,
                );
                1
            }
            WM_PAINT => paint_window(w, st),
            WM_LBUTTONDOWN => {
                let x = ((b as i32) & 0xFFFF) as i16 as i32;
                let y = (((b as i32) >> 16) & 0xFFFF) as i16 as i32;
                if st.on_appearance {
                    let hit = appearance::hit_test(&st.app_layout, x, y, None);
                    if handle_appearance_hit(w, st, hit, true) {
                        return 0;
                    }
                    if st.appearance.focus.take().is_some() {
                        InvalidateRect(w, &st.app_layout.area, 0);
                    }
                } else if st.detail_bool.is_some() {
                    let r = st.detail_switch;
                    if x >= r.left && x <= r.right + 100 && y >= r.top - 4 && y <= r.bottom + 4 {
                        PostMessageW(w, USER, BOOL_TOGGLE, 0);
                        return 0;
                    }
                }
                old.map_or_else(|| DefWindowProcW(w, m, a, b), |f| f(w, m, a, b))
            }
            WM_MOUSEMOVE => {
                if st.on_appearance && st.appearance.dragging.is_some() {
                    let x = ((b as i32) & 0xFFFF) as i16 as i32;
                    let y = (((b as i32) >> 16) & 0xFFFF) as i16 as i32;
                    let hit = appearance::hit_test(&st.app_layout, x, y, st.appearance.dragging);
                    let _ = handle_appearance_hit(w, st, hit, false);
                    return 0;
                }
                old.map_or_else(|| DefWindowProcW(w, m, a, b), |f| f(w, m, a, b))
            }
            WM_CAPTURECHANGED if st.appearance.dragging.take().is_some() => {
                PostMessageW(w, USER, APP_PREVIEW, 0);
                0
            }
            WM_LBUTTONUP => {
                if st.on_appearance && st.appearance.dragging.take().is_some() {
                    ReleaseCapture();
                    PostMessageW(w, USER, APP_PREVIEW, 1);
                    return 0;
                }
                old.map_or_else(|| DefWindowProcW(w, m, a, b), |f| f(w, m, a, b))
            }
            _ => old.map_or_else(|| DefWindowProcW(w, m, a, b), |f| f(w, m, a, b)),
        }
    }
}

unsafe fn paint_window(w: HWND, st: &WndState) -> isize {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(w, &mut ps);
        let u = |v: i32| (v as f32 * st.k) as i32;
        if st.on_appearance {
            let a = &st.app_layout.area;
            let aw = (a.right - a.left).max(1);
            let ah = (a.bottom - a.top).max(1);
            let mem = CreateCompatibleDC(hdc);
            let bm = CreateCompatibleBitmap(hdc, aw, ah);
            let old_bm = SelectObject(mem, bm);
            let local_r = RECT {
                left: 0,
                top: 0,
                right: aw,
                bottom: ah,
            };
            FillRect(mem, &local_r, st.bg_brush);
            let local_l = AppLayout {
                area: local_r,
                k: st.k,
            };
            IntersectClipRect(
                mem,
                ps.rcPaint.left - a.left,
                ps.rcPaint.top - a.top,
                ps.rcPaint.right - a.left,
                ps.rcPaint.bottom - a.top,
            );
            preview::paint(
                mem,
                &local_l,
                &st.appearance,
                &st.palette,
                st.font,
                st.small,
                st.bold,
            );
            BitBlt(hdc, a.left, a.top, aw, ah, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old_bm);
            DeleteObject(bm);
            DeleteDC(mem);
        } else {
            round_fill(
                hdc,
                st.detail_card,
                u(14),
                st.palette.card,
                Some(st.palette.border),
            );
            let list_bg = RECT {
                left: u(212),
                top: u(60),
                right: u(486),
                bottom: u(456),
            };
            round_fill(
                hdc,
                list_bg,
                u(12),
                st.palette.card,
                Some(st.palette.border),
            );
            if let Some(on) = st.detail_bool {
                let sw = st.detail_switch;
                draw_switch(
                    hdc,
                    sw.left,
                    sw.top,
                    sw.right - sw.left,
                    sw.bottom - sw.top,
                    on,
                    &st.palette,
                );
                text_rect(
                    hdc,
                    if on { "Enabled" } else { "Disabled" },
                    RECT {
                        left: sw.right + u(12),
                        top: sw.top,
                        right: sw.right + u(110),
                        bottom: sw.bottom,
                    },
                    if on {
                        st.palette.accent
                    } else {
                        st.palette.muted
                    },
                    st.bold,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }
        EndPaint(w, &ps);
        0
    }
}

unsafe fn handle_appearance_hit(w: HWND, st: &mut WndState, hit: Hit, down: bool) -> bool {
    unsafe {
        if down && let Some(focus) = AppearanceState::focus_from_hit(hit) {
            st.appearance.focus = Some(focus);
            SetFocus(w);
        }
        match hit {
            Hit::None => false,
            Hit::Slider(kind, val) => {
                if down {
                    st.appearance.dragging = Some(kind);
                    SetCapture(w);
                }
                let a = &mut st.appearance;
                let before = (a.scale_pct, a.opacity, a.pos_x, a.pos_y);
                a.set_slider(kind, val);
                if down {
                    InvalidateRect(w, &st.app_layout.area, 0);
                } else if before != (a.scale_pct, a.opacity, a.pos_x, a.pos_y) {
                    let l = &st.app_layout;
                    InvalidateRect(w, &l.r(0, 0, 646, 174), 0);
                    let r = l.slider_rect(kind);
                    let mut row = RECT {
                        left: l.area.left,
                        right: l.area.right,
                        top: r.top - l.u(6),
                        bottom: r.bottom + l.u(6),
                    };
                    if matches!(
                        kind,
                        appearance::SliderKind::PosX | appearance::SliderKind::PosY
                    ) {
                        row = l.r(0, 290, 646, 114);
                    }
                    InvalidateRect(w, &row, 0);
                }

                true
            }
            Hit::Preset(idx) if down => {
                st.appearance.set_preset(idx);
                InvalidateRect(w, &st.app_layout.area, 0);
                PostMessageW(w, USER, APP_PREVIEW, 1);
                true
            }
            Hit::Theme(t) if down => {
                st.appearance.theme = t.into();
                InvalidateRect(w, &st.app_layout.area, 0);
                PostMessageW(w, USER, APP_PREVIEW, 1);
                true
            }
            Hit::Accent(acc) if down => {
                st.appearance.accent = acc.into();
                InvalidateRect(w, &st.app_layout.area, 0);
                PostMessageW(w, USER, APP_PREVIEW, 1);
                true
            }
            Hit::Motion(mo) if down => {
                st.appearance.reduced_motion = mo.into();
                InvalidateRect(w, &st.app_layout.area, 0);
                PostMessageW(w, USER, APP_PREVIEW, 1);
                true
            }
            Hit::Transparency if down => {
                st.appearance.transparency = !st.appearance.transparency;
                InvalidateRect(w, &st.app_layout.area, 0);
                PostMessageW(w, USER, APP_PREVIEW, 1);
                true
            }
            Hit::Reset if down => {
                st.appearance.reset_defaults();
                InvalidateRect(w, &st.app_layout.area, 0);
                PostMessageW(w, USER, APP_RESET, 0);
                true
            }
            _ => false,
        }
    }
}
