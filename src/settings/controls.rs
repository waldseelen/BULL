use super::theme::*;
use super::*;
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_FOCUS, ODS_SELECTED,
};

pub const NAV_ID: u32 = 12;
pub const ROWS_ID: u32 = 14;

pub unsafe fn measure_item(m: &mut MEASUREITEMSTRUCT, k: f32) -> isize {
    let u = |v: i32| (v as f32 * k) as u32;
    match m.CtlID {
        NAV_ID => {
            m.itemHeight = u(36);
            1
        }
        ROWS_ID => {
            m.itemHeight = u(46);
            1
        }
        _ => 0,
    }
}

pub unsafe fn draw_item(
    dis: &DRAWITEMSTRUCT,
    st: &super::wnd::WndState,
    pages: &[&str],
    btn_labels: &[&str],
) -> isize {
    if dis.itemID == u32::MAX {
        return 1;
    }
    let (p, k, font, small, bold, list) = (
        &st.palette,
        st.k,
        st.font,
        st.small,
        st.bold,
        st.list.as_slice(),
    );
    unsafe {
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let sel = (dis.itemState & ODS_SELECTED) != 0;
        let focus = (dis.itemState & ODS_FOCUS != 0).then_some(p.accent);
        let u = |v: i32| (v as f32 * k) as i32;

        match dis.CtlID {
            NAV_ID => {
                let bg = CreateSolidBrush(p.sidebar);
                FillRect(hdc, &rc, bg);
                DeleteObject(bg);
                let idx = dis.itemID as usize;
                let inner = RECT {
                    left: rc.left + u(8),
                    top: rc.top + u(2),
                    right: rc.right - u(8),
                    bottom: rc.bottom - u(2),
                };
                if sel {
                    round_fill(hdc, inner, u(8), p.nav_sel, focus);
                }
                let icon_sz = u(22);
                let iy = rc.top + (rc.bottom - rc.top - icon_sz) / 2;
                draw_sidebar_icon(hdc, idx, inner.left + u(8), iy, icon_sz, small);
                let label = pages.get(idx).copied().unwrap_or("");
                text_rect(
                    hdc,
                    label,
                    RECT {
                        left: inner.left + u(38),
                        top: inner.top,
                        right: inner.right - u(6),
                        bottom: inner.bottom,
                    },
                    if sel { p.fg } else { p.muted },
                    if sel { bold } else { font },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                1
            }
            ROWS_ID => {
                let bg = CreateSolidBrush(p.card);
                FillRect(hdc, &rc, bg);
                DeleteObject(bg);
                let idx = dis.itemID as usize;
                let Some(f) = list.get(idx) else {
                    return 1;
                };
                let inner = RECT {
                    left: rc.left + u(6),
                    top: rc.top + u(3),
                    right: rc.right - u(6),
                    bottom: rc.bottom - u(3),
                };
                if sel {
                    round_fill(
                        hdc,
                        inner,
                        u(9),
                        p.row_sel,
                        focus.or(Some(if p.light { p.border } else { p.divider })),
                    );
                    round_fill(
                        hdc,
                        RECT {
                            left: inner.left + u(2),
                            top: inner.top + u(9),
                            right: inner.left + u(5),
                            bottom: inner.bottom - u(9),
                        },
                        u(3),
                        p.accent,
                        None,
                    );
                } else {
                    line(
                        hdc,
                        rc.left + u(14),
                        rc.bottom - 1,
                        rc.right - u(14),
                        rc.bottom - 1,
                        p.divider,
                    );
                }
                let right_pad = if f.is_bool { u(58) } else { u(24) };
                text_rect(
                    hdc,
                    &f.label,
                    RECT {
                        left: inner.left + u(12),
                        top: inner.top + u(3),
                        right: inner.right - right_pad,
                        bottom: inner.top + u(22),
                    },
                    p.fg,
                    if sel { bold } else { font },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                if f.is_bool {
                    let on = matches!(
                        f.values.first().map(String::as_str),
                        Some("true" | "on" | "1")
                    );
                    let sw = u(40);
                    let sh = u(22);
                    let sx = inner.right - sw - u(10);
                    let sy = rc.top + (rc.bottom - rc.top - sh) / 2;
                    draw_switch(hdc, sx, sy, sw, sh, on, p);
                    text_rect(
                        hdc,
                        if on { "On" } else { "Off" },
                        RECT {
                            left: inner.left + u(12),
                            top: inner.top + u(21),
                            right: sx - u(8),
                            bottom: inner.bottom - u(2),
                        },
                        if on { p.accent } else { p.muted },
                        small,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                } else {
                    let val = f.values.first().map(String::as_str).unwrap_or("");
                    let summary = if val.is_empty() { "Not set" } else { val };
                    text_rect(
                        hdc,
                        summary,
                        RECT {
                            left: inner.left + u(12),
                            top: inner.top + u(21),
                            right: inner.right - u(22),
                            bottom: inner.bottom - u(2),
                        },
                        p.muted,
                        small,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                    text_rect(
                        hdc,
                        "›",
                        RECT {
                            left: inner.right - u(18),
                            top: inner.top,
                            right: inner.right - u(6),
                            bottom: inner.bottom,
                        },
                        p.muted,
                        font,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                1
            }
            id if (60..75).contains(&id) => {
                let idx = (id - 60) as usize;
                let parent_bg = if matches!(idx, 7 | 8) {
                    p.sidebar
                } else {
                    p.bg
                };
                let clear = CreateSolidBrush(parent_bg);
                FillRect(hdc, &rc, clear);
                DeleteObject(clear);
                let (fill, border, fg) = match id {
                    60 => (p.accent, None, p.accent_fg),
                    62 => (p.danger_bg, Some(p.danger), p.danger),
                    _ => (
                        if sel { p.nav_sel } else { p.btn_bg },
                        Some(p.btn_border),
                        p.fg,
                    ),
                };
                let border = focus.or(border);
                round_fill(hdc, rc, u(9), fill, border);
                let label = btn_labels.get(idx).copied().unwrap_or("");
                text_rect(
                    hdc,
                    label,
                    rc,
                    fg,
                    if id == 60 { bold } else { small },
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                1
            }
            _ => 0,
        }
    }
}
