use super::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

pub const fn rgb(hex: u32) -> u32 {
    ((hex & 0xff) << 16) | (hex & 0xff00) | ((hex >> 16) & 0xff)
}

pub fn is_light(c: &Config) -> bool {
    c.theme == "light" || c.theme == "system" && store::setting("AppsUseLightTheme")
}

pub fn accent_hex(name: &str, light: bool) -> u32 {
    match (name, light) {
        ("blue", true) => 0x0a84ff,
        ("blue", false) => 0x59aaff,
        ("orange", true) => 0xf97316,
        ("orange", false) => 0xffab58,
        ("violet", true) => 0x7c3aed,
        ("violet", false) => 0xb49bfa,
        ("pink", true) => 0xec4899,
        ("pink", false) => 0xff81af,
        (_, true) => 0x10b981,
        (_, false) => 0x34d399,
    }
}

pub const ACCENTS: &[(&str, &str)] = &[
    ("green", "Green"),
    ("blue", "Blue"),
    ("orange", "Orange"),
    ("pink", "Pink"),
    ("violet", "Violet"),
];

#[derive(Clone, Copy)]
pub struct Palette {
    pub light: bool,
    pub bg: u32,
    pub sidebar: u32,
    pub card: u32,
    pub card_alt: u32,
    pub border: u32,
    pub divider: u32,
    pub fg: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_fg: u32,
    pub danger: u32,
    pub danger_bg: u32,
    pub input_bg: u32,
    pub switch_off: u32,
    pub row_sel: u32,
    pub nav_sel: u32,
    pub btn_bg: u32,
    pub btn_border: u32,
}

impl Palette {
    pub fn from_config(c: &Config) -> Self {
        let light = is_light(c);
        let accent = rgb(accent_hex(&c.accent, light));
        if light {
            Self {
                light,
                bg: rgb(0xf2f2f7),
                sidebar: rgb(0xeaeaf0),
                card: rgb(0xffffff),
                card_alt: rgb(0xf7f7fa),
                border: rgb(0xd9d9e0),
                divider: rgb(0xe5e5ea),
                fg: rgb(0x1c1c1e),
                muted: rgb(0x6c6c70),
                accent,
                accent_fg: rgb(0xffffff),
                danger: rgb(0xd92d20),
                danger_bg: rgb(0xfee4e2),
                input_bg: rgb(0xffffff),
                switch_off: rgb(0xd1d1d6),
                row_sel: rgb(0xeef6f2),
                nav_sel: rgb(0xdcdce4),
                btn_bg: rgb(0xf5f5f7),
                btn_border: rgb(0xd1d1d6),
            }
        } else {
            Self {
                light,
                bg: rgb(0x16181d),
                sidebar: rgb(0x1d2027),
                card: rgb(0x23262f),
                card_alt: rgb(0x2a2e38),
                border: rgb(0x343844),
                divider: rgb(0x2e323d),
                fg: rgb(0xf4f5f7),
                muted: rgb(0x9ca3af),
                accent,
                accent_fg: rgb(0x101318),
                danger: rgb(0xff6b6b),
                danger_bg: rgb(0x3f2226),
                input_bg: rgb(0x1b1e25),
                switch_off: rgb(0x484d5b),
                row_sel: rgb(0x2a313c),
                nav_sel: rgb(0x313643),
                btn_bg: rgb(0x2c303a),
                btn_border: rgb(0x3d4250),
            }
        }
    }
}

pub fn apply_dwm(w: HWND, light: bool) {
    unsafe {
        let dark: i32 = i32::from(!light);
        let _ = DwmSetWindowAttribute(w, 20, (&dark as *const i32).cast(), 4);
        let corner: i32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(w, 33, (&corner as *const i32).cast(), 4);
    }
}

pub unsafe fn round_fill(hdc: HDC, r: RECT, rad: i32, fill: u32, stroke: Option<u32>) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let old_b = SelectObject(hdc, brush);
        let pen = match stroke {
            Some(c) => CreatePen(PS_SOLID, 1, c),
            None => CreatePen(PS_NULL, 0, 0),
        };
        let old_p = SelectObject(hdc, pen);
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, rad, rad);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

pub unsafe fn line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: u32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, color);
        let old_p = SelectObject(hdc, pen);
        MoveToEx(hdc, x1, y1, null_mut());
        LineTo(hdc, x2, y2);
        SelectObject(hdc, old_p);
        DeleteObject(pen);
    }
}

pub unsafe fn text_rect(hdc: HDC, s: &str, mut r: RECT, color: u32, font: HFONT, flags: u32) {
    unsafe {
        let old_f = SelectObject(hdc, font);
        let old_c = SetTextColor(hdc, color);
        SetBkMode(hdc, TRANSPARENT as i32);
        let mut buf = wide(s);
        DrawTextW(
            hdc,
            buf.as_mut_ptr(),
            (buf.len() - 1) as i32,
            &mut r,
            flags | DT_NOPREFIX,
        );
        SetTextColor(hdc, old_c);
        SelectObject(hdc, old_f);
    }
}

pub unsafe fn draw_switch(hdc: HDC, x: i32, y: i32, w: i32, h: i32, on: bool, p: &Palette) {
    unsafe {
        let track = if on { p.accent } else { p.switch_off };
        round_fill(
            hdc,
            RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            h,
            track,
            None,
        );
        let pad = 2;
        let d = (h - pad * 2).max(6);
        let tx = if on { x + w - d - pad } else { x + pad };
        let thumb = if p.light || !on {
            rgb(0xffffff)
        } else {
            rgb(0xf4f5f7)
        };
        round_fill(
            hdc,
            RECT {
                left: tx,
                top: y + pad,
                right: tx + d,
                bottom: y + pad + d,
            },
            d,
            thumb,
            Some(if p.light {
                rgb(0xc8c8d0)
            } else {
                rgb(0x20232a)
            }),
        );
    }
}

pub fn page_badge_color(idx: usize) -> u32 {
    match idx {
        0 => rgb(0x6e7681), // General
        1 => rgb(0x0a84ff), // Behavior
        2 => rgb(0x30b0c7), // Search
        3 => rgb(0x34c759), // Folders & Index
        4 => rgb(0xff9f0a), // Shortcuts
        5 => rgb(0x5856d6), // Web & Dock
        6 => rgb(0x8e8e93), // Keybindings
        7 => rgb(0xff375f), // Appearance
        _ => rgb(0x10b981), // Privacy
    }
}

pub unsafe fn draw_sidebar_icon(hdc: HDC, idx: usize, x: i32, y: i32, size: i32, font: HFONT) {
    unsafe {
        let bg = page_badge_color(idx);
        let rad = (size / 3).max(6);
        round_fill(
            hdc,
            RECT {
                left: x,
                top: y,
                right: x + size,
                bottom: y + size,
            },
            rad,
            bg,
            None,
        );
        // Clean Segoe / Unicode single-glyph icons inside rounded Apple-style badges.
        let glyph = match idx {
            0 => "⚙",
            1 => "⇆",
            2 => "⌕",
            3 => "▤",
            4 => "↗",
            5 => "◎",
            6 => "⌨",
            7 => "◐",
            _ => "⛨",
        };
        text_rect(
            hdc,
            glyph,
            RECT {
                left: x,
                top: y - 1,
                right: x + size,
                bottom: y + size,
            },
            rgb(0xffffff),
            font,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

pub fn blend(bg: u32, fg: u32, pct: i32) -> u32 {
    let a = pct.clamp(0, 100) as u32;
    let ch = |shift: u32| {
        let b = (bg >> shift) & 255;
        let f = (fg >> shift) & 255;
        ((b * (100 - a) + f * a) / 100) << shift
    };
    ch(0) | ch(8) | ch(16)
}

pub unsafe fn make_font(px: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        )
    }
}
