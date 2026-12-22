use super::appearance::{AppFocus, Hit, MOTIONS, SliderKind, THEMES};
use super::*;

pub struct Layout {
    pub area: RECT,
    pub k: f32,
}

impl Layout {
    pub fn u(&self, v: i32) -> i32 {
        (v as f32 * self.k) as i32
    }
    pub fn r(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: self.area.left + self.u(x),
            top: self.area.top + self.u(y),
            right: self.area.left + self.u(x + w),
            bottom: self.area.top + self.u(y + h),
        }
    }
    pub fn slider_rect(&self, kind: SliderKind) -> RECT {
        match kind {
            SliderKind::Scale => self.r(190, 206, 220, 22),
            SliderKind::Opacity => self.r(190, 244, 220, 22),
            SliderKind::PosX => self.r(190, 326, 220, 22),
            SliderKind::PosY => self.r(190, 364, 220, 22),
        }
    }
    pub fn preset_rect(&self, i: usize) -> RECT {
        let (col, row) = ((i % 3) as i32, (i / 3) as i32);
        self.r(504 + col * 42, 298 + row * 30, 36, 24)
    }
    pub fn theme_rect(&self, i: usize) -> RECT {
        self.r(110 + i as i32 * 76, 428, 70, 28)
    }
    pub fn accent_rect(&self, i: usize) -> RECT {
        self.r(386 + i as i32 * 30, 430, 24, 24)
    }
    pub fn motion_rect(&self, i: usize) -> RECT {
        self.r(132 + i as i32 * 64, 468, 58, 26)
    }
    pub fn transparency_rect(&self) -> RECT {
        self.r(576, 206, 46, 24)
    }
    pub fn reset_rect(&self) -> RECT {
        self.r(508, 466, 114, 30)
    }
    pub fn focus_rect(&self, target: AppFocus) -> RECT {
        let pad = |r: RECT, px: i32, py: i32| RECT {
            left: r.left - self.u(px),
            top: r.top - self.u(py),
            right: r.right + self.u(px),
            bottom: r.bottom + self.u(py),
        };
        match target {
            AppFocus::Scale => pad(self.slider_rect(SliderKind::Scale), 8, 4),
            AppFocus::Opacity => pad(self.slider_rect(SliderKind::Opacity), 8, 4),
            AppFocus::PosX => pad(self.slider_rect(SliderKind::PosX), 8, 4),
            AppFocus::PosY => pad(self.slider_rect(SliderKind::PosY), 8, 4),
            AppFocus::Transparency => pad(self.transparency_rect(), 4, 4),
            AppFocus::Preset(i) => pad(self.preset_rect(i), 4, 4),
            AppFocus::Theme(i) => pad(self.theme_rect(i), 4, 4),
            AppFocus::Accent(i) => pad(self.accent_rect(i), 5, 5),
            AppFocus::Motion(i) => pad(self.motion_rect(i), 4, 4),
            AppFocus::Reset => pad(self.reset_rect(), 4, 4),
        }
    }
}

fn slider_value(kind: SliderKind, x: i32, rect: RECT) -> i32 {
    let w = (rect.right - rect.left).max(1);
    let t = ((x - rect.left) as f32 / w as f32).clamp(0.0, 1.0);
    match kind {
        SliderKind::Scale => (50.0 + t * 100.0).round() as i32,
        SliderKind::Opacity => (50.0 + t * 50.0).round() as i32,
        SliderKind::PosX | SliderKind::PosY => (t * 100.0).round() as i32,
    }
}

fn in_rect(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

pub fn hit_test(l: &Layout, x: i32, y: i32, dragging: Option<SliderKind>) -> Hit {
    if let Some(kind) = dragging {
        return Hit::Slider(kind, slider_value(kind, x, l.slider_rect(kind)));
    }
    for kind in [
        SliderKind::Scale,
        SliderKind::Opacity,
        SliderKind::PosX,
        SliderKind::PosY,
    ] {
        let mut r = l.slider_rect(kind);
        r.left -= l.u(8);
        r.right += l.u(8);
        r.top -= l.u(4);
        r.bottom += l.u(4);
        if in_rect(r, x, y) {
            return Hit::Slider(kind, slider_value(kind, x, l.slider_rect(kind)));
        }
    }
    for i in 0..POSITION_PRESETS.len() {
        if in_rect(l.preset_rect(i), x, y) {
            return Hit::Preset(i);
        }
    }
    for (i, (id, _)) in THEMES.iter().enumerate() {
        if in_rect(l.theme_rect(i), x, y) {
            return Hit::Theme(id);
        }
    }
    for (i, (id, _)) in ACCENTS.iter().enumerate() {
        if in_rect(l.accent_rect(i), x, y) {
            return Hit::Accent(id);
        }
    }
    for (i, (id, _)) in MOTIONS.iter().enumerate() {
        if in_rect(l.motion_rect(i), x, y) {
            return Hit::Motion(id);
        }
    }
    if in_rect(l.transparency_rect(), x, y) {
        return Hit::Transparency;
    }
    if in_rect(l.reset_rect(), x, y) {
        return Hit::Reset;
    }
    Hit::None
}

pub struct SliderSpec<'a> {
    pub kind: SliderKind,
    pub label: &'a str,
    pub val: i32,
    pub min: i32,
    pub max: i32,
    pub suffix: &'a str,
}

impl<'a> SliderSpec<'a> {
    pub const fn new(
        kind: SliderKind,
        label: &'a str,
        val: i32,
        min: i32,
        max: i32,
        suffix: &'a str,
    ) -> Self {
        Self {
            kind,
            label,
            val,
            min,
            max,
            suffix,
        }
    }
}

pub struct DrawCtx<'a> {
    pub p: &'a Palette,
    pub font: HFONT,
    pub small: HFONT,
}

pub unsafe fn draw_focus_ring(hdc: HDC, r: RECT, rad: i32, color: u32) {
    unsafe {
        let brush = GetStockObject(NULL_BRUSH);
        let pen = CreatePen(PS_SOLID, 2, color);
        let old_b = SelectObject(hdc, brush);
        let old_p = SelectObject(hdc, pen);
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, rad, rad);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(pen);
    }
}

pub unsafe fn draw_slider_row(hdc: HDC, l: &Layout, spec: SliderSpec<'_>, ctx: &DrawCtx<'_>) {
    let (p, font, small) = (ctx.p, ctx.font, ctx.small);
    let SliderSpec {
        kind,
        label,
        val,
        min,
        max,
        suffix,
    } = spec;
    unsafe {
        let sr = l.slider_rect(kind);
        text_rect(
            hdc,
            label,
            RECT {
                left: l.area.left + l.u(18),
                top: sr.top,
                right: sr.left - l.u(12),
                bottom: sr.bottom,
            },
            p.fg,
            font,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let cy = (sr.top + sr.bottom) / 2;
        let h = l.u(5).max(4);
        round_fill(
            hdc,
            RECT {
                left: sr.left,
                top: cy - h / 2,
                right: sr.right,
                bottom: cy + h / 2,
            },
            h,
            p.switch_off,
            None,
        );
        let t = ((val - min) as f32 / (max - min).max(1) as f32).clamp(0.0, 1.0);
        let tx = sr.left + ((sr.right - sr.left) as f32 * t) as i32;
        round_fill(
            hdc,
            RECT {
                left: sr.left,
                top: cy - h / 2,
                right: tx.max(sr.left + h),
                bottom: cy + h / 2,
            },
            h,
            p.accent,
            None,
        );
        let th = l.u(8).max(6);
        round_fill(
            hdc,
            RECT {
                left: tx - th,
                top: cy - th,
                right: tx + th,
                bottom: cy + th,
            },
            th * 2,
            rgb(0xffffff),
            Some(p.border),
        );
        text_rect(
            hdc,
            &format!("{val}{suffix}"),
            RECT {
                left: sr.right + l.u(10),
                top: sr.top,
                right: sr.right + l.u(56),
                bottom: sr.bottom,
            },
            p.muted,
            small,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }
}
