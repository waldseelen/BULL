use crate::Config;

pub const WIDTH: f32 = 600.;
pub const ROW: f32 = 55.;
pub const HEAD: f32 = 76.;
pub const DOCK_GAP: f32 = 14.;
pub const DOCK_H: f32 = 66.;
pub const DOCK_TOTAL: f32 = 86.;
pub const PANEL_PAD: f32 = 6.;
pub const WORK_PAD: f32 = 8.;
pub const DRAG_THRESHOLD: i32 = 5;
pub const DOCK_SLOT: f32 = 55.;
pub const DOCK_PAD: f32 = 13.;
pub const PANEL_RADIUS: f32 = 21.;
pub const DOCK_RADIUS: f32 = 24.;

pub const POSITION_PRESETS: &[(&str, usize, usize)] = &[
    ("top-left", 0, 0),
    ("top-center", 50, 0),
    ("top-right", 100, 0),
    ("middle-left", 0, 50),
    ("center", 50, 50),
    ("middle-right", 100, 50),
    ("bottom-left", 0, 100),
    ("bottom-center", 50, 100),
    ("bottom-right", 100, 100),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub anchor_y: i32,
    pub scale: f32,
    pub panel_h: f32,
    pub total_h: f32,
    pub bar_y: f32,
    pub rows_y: f32,
    pub notice_y: f32,
    pub dock_y: f32,
    pub flip: bool,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            anchor_y: 0,
            scale: 1.,
            panel_h: HEAD + PANEL_PAD,
            total_h: HEAD + PANEL_PAD + DOCK_TOTAL,
            bar_y: 0.,
            rows_y: HEAD,
            notice_y: HEAD + PANEL_PAD,
            dock_y: HEAD + PANEL_PAD + DOCK_GAP,
            flip: false,
        }
    }
}

/// One floating surface in DIPs, as `[x, y, width, height]` plus corner radius.
pub type Surface = ([f32; 4], f32);

pub fn dock_left(count: usize) -> f32 {
    (WIDTH - count as f32 * DOCK_SLOT) / 2.
}

/// The launcher panel and the compact engine dock. Drawing, the backdrop and the
/// composition test all read the shapes from here.
pub fn surfaces(panel_h: f32, count: usize) -> [Surface; 2] {
    let dock_w = count as f32 * DOCK_SLOT + 2. * DOCK_PAD;
    [
        ([0., 0., WIDTH, panel_h], PANEL_RADIUS),
        (
            [
                dock_left(count) - DOCK_PAD,
                panel_h + DOCK_GAP,
                dock_w,
                DOCK_H,
            ],
            DOCK_RADIUS,
        ),
    ]
}

pub fn preset_xy(name: &str) -> Option<(usize, usize)> {
    POSITION_PRESETS
        .iter()
        .find(|(id, _, _)| *id == name)
        .map(|(_, x, y)| (*x, *y))
}

pub fn effective_xy(c: &Config) -> (usize, usize) {
    match c.position.as_str() {
        "bottom" => (50, 100),
        "center" => (50, 50),
        "custom" => (c.position_x.min(100), c.position_y.min(100)),
        _ => (50, 12),
    }
}

pub fn effective_opacity(c: &Config, system_transparency: bool) -> f32 {
    if c.transparency && system_transparency {
        (c.opacity.clamp(50, 100) as f32) / 100.
    } else {
        1.
    }
}

pub fn edge_alpha(surface_alpha: f32) -> f32 {
    (0.46 + (1. - surface_alpha) * 0.35).clamp(0.46, 0.78)
}

fn clamp_i32(value: i32, min: i32, max: i32) -> i32 {
    if max < min {
        min
    } else {
        value.clamp(min, max)
    }
}

pub fn place(
    work: WorkArea,
    dpi: f32,
    c: &Config,
    row_count: usize,
    has_notice: bool,
    drag_override: Option<(i32, i32)>,
) -> Placement {
    let pad = WORK_PAD;
    let pad_i = WORK_PAD as i32;
    let work_w = (work.right - work.left).max(1) as f32;
    let work_h = (work.bottom - work.top).max(1) as f32;
    let max_rows = c.max_results.max(row_count);
    let max_total_h = HEAD + max_rows as f32 * ROW + 40. + DOCK_TOTAL;
    let scale = (dpi * c.ui_scale.clamp(0.5, 1.5))
        .min((work_h - 2. * pad).max(1.) / max_total_h)
        .min((work_w - 2. * pad).max(1.) / WIDTH)
        .max(0.5);

    let notice_h = if has_notice { 34. } else { 0. };
    let extra_h = row_count as f32 * ROW + notice_h;
    let panel_h = HEAD + extra_h + PANEL_PAD;
    let total_h = panel_h + DOCK_TOTAL;

    let win_w_px = (WIDTH * scale).ceil() as i32;
    let total_h_px = (total_h * scale).ceil() as i32;
    let collapsed_h_px = ((HEAD + PANEL_PAD + DOCK_TOTAL) * scale).round() as i32;
    let slack_x = (work.right - work.left - 2 * pad_i - win_w_px).max(0);
    let slack_y = (work.bottom - work.top - 2 * pad_i - collapsed_h_px).max(0);

    let (x, anchor_y) = if let Some((dx, dy)) = drag_override {
        (
            clamp_i32(dx, work.left + pad_i, work.right - pad_i - win_w_px),
            clamp_i32(dy, work.top + pad_i, work.bottom - pad_i - collapsed_h_px),
        )
    } else {
        let (xp, yp) = effective_xy(c);
        (
            work.left + pad_i + ((slack_x as f32) * (xp as f32 / 100.)).round() as i32,
            work.top + pad_i + ((slack_y as f32) * (yp as f32 / 100.)).round() as i32,
        )
    };

    let anchor_pct_y = if drag_override.is_some() {
        if slack_y == 0 {
            50.
        } else {
            (((anchor_y - work.top - pad_i) as f32 / slack_y as f32) * 100.).clamp(0., 100.)
        }
    } else {
        effective_xy(c).1 as f32
    };
    let flips_when_full = anchor_y + (max_total_h * scale).ceil() as i32 > work.bottom - pad_i;
    let more_room_above = anchor_y - work.top > work.bottom - (anchor_y + collapsed_h_px);
    let flip = anchor_pct_y >= 65. || (flips_when_full && more_room_above);

    let (bar_y, rows_y, notice_y, y) = if flip {
        let bar_y = extra_h + PANEL_PAD;
        let raw_y = anchor_y - (bar_y * scale).round() as i32;
        (
            bar_y,
            PANEL_PAD,
            PANEL_PAD + row_count as f32 * ROW,
            clamp_i32(raw_y, work.top + pad_i, work.bottom - pad_i - total_h_px),
        )
    } else {
        (
            0.,
            HEAD,
            panel_h - 40.,
            clamp_i32(anchor_y, work.top + pad_i, work.bottom - pad_i - total_h_px),
        )
    };

    Placement {
        x,
        y,
        anchor_y,
        scale,
        panel_h,
        total_h,
        bar_y,
        rows_y,
        notice_y,
        dock_y: panel_h + DOCK_GAP,
        flip,
    }
}

pub fn window_to_percent(work: WorkArea, scale: f32, x: i32, anchor_y: i32) -> (usize, usize) {
    let pad_i = WORK_PAD as i32;
    let win_w_px = (WIDTH * scale).ceil() as i32;
    let collapsed_h_px = ((HEAD + PANEL_PAD + DOCK_TOTAL) * scale).round() as i32;
    let slack_x = (work.right - work.left - 2 * pad_i - win_w_px).max(0);
    let slack_y = (work.bottom - work.top - 2 * pad_i - collapsed_h_px).max(0);
    let xp = if slack_x == 0 {
        50
    } else {
        (((x - work.left - pad_i) as f32 / slack_x as f32) * 100.)
            .round()
            .clamp(0., 100.) as usize
    };
    let yp = if slack_y == 0 {
        50
    } else {
        (((anchor_y - work.top - pad_i) as f32 / slack_y as f32) * 100.)
            .round()
            .clamp(0., 100.) as usize
    };
    (xp, yp)
}
