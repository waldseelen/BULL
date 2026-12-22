//! Lays out and draws one launcher frame. Runs only when something changed.
use super::*;
use graphics::Face;
use native::*;
use state::{App, Focus};

/// Where the query starts, and where the header hint ends.
const QUERY_X: f32 = 68.;
const HINT_END: f32 = 534.;
/// Trailing column of row actions; the Enter keycap is centred on the same axis.
pub const REVEAL_X: f32 = 544.;
pub const COPY_X: f32 = 504.;
const CHIP: f32 = 32.;

impl App {
    pub(super) fn paint(&mut self) -> windows::core::Result<()> {
        let (work, dpi) = view::work_area(self.w);
        let drag_override = self
            .drag
            .filter(|d| d.moved)
            .map(|d| (d.current_wx, d.current_anchor_y));
        let p = place(
            work,
            dpi,
            &self.c,
            self.results.rows.len(),
            !self.notice.is_empty(),
            drag_override,
        );
        self.placement = p;
        self.scale = p.scale;
        let pos = POINT { x: p.x, y: p.y };
        let (count, _, start) = self.dock_geometry();
        let rows_h = self.results.rows.len() as f32 * ROW;
        self.access.layout(
            self.w,
            access::AccessLayout {
                scale: self.scale,
                rows_y: p.rows_y,
                rows_h,
                dock_y: p.dock_y,
                first: start,
                selected: if let Focus::Row(i) = self.focus {
                    Some(i)
                } else {
                    None
                },
            },
        );
        self.canvas.begin(WIDTH, p.total_h, self.scale)?;
        let palette = style::Palette::new(self.light);
        let alpha = effective_opacity(&self.c, store::setting("EnableTransparency"));
        let shapes = surfaces(p.panel_h, count);
        for shape in shapes {
            self.canvas.surface(shape, &palette, alpha);
        }
        let type_ = style::Type::new(self.scale);
        self.header(&palette, type_);
        if !self.results.rows.is_empty() || !self.notice.is_empty() {
            let y = if p.flip { p.bar_y } else { HEAD - 2. };
            self.canvas
                .rule(20., y, WIDTH - 40., palette.fg, palette.divider);
        }
        self.rows(&palette, type_);
        if !self.notice.is_empty() {
            self.canvas.text(
                &self.notice,
                [24., p.notice_y, WIDTH - 48., 34.],
                type_.hint,
                Face::Regular,
                palette.fg,
            )
        }
        self.dock_icons(&palette, type_);
        self.canvas.finish(self.w, pos)?;
        if alpha < 1. && unsafe { IsWindowVisible(self.w) } != 0 {
            self.glass.show(self.w, pos, shapes, self.scale);
        } else {
            self.glass.hide();
        }
        Ok(())
    }

    fn header(&mut self, palette: &style::Palette, type_: style::Type) {
        let style::Palette { fg, muted, .. } = *palette;
        let accent = settings::accent_hex(&self.c.accent, self.light);
        let bar_y = self.placement.bar_y;
        let hint = match self.focus {
            Focus::Dock(i) => self.dock.get(i).map_or("", |e| &e.label),
            Focus::Row(i) => self.results.rows.get(i).map_or("", |r| {
                if self.inline == 1 {
                    "Copy text"
                } else if self.inline == 2 {
                    "Show folder"
                } else {
                    r.kind.label()
                }
            }),
            Focus::Input if self.results.primary => "Run",
            Focus::Input if self.results.scoped => "Local",
            Focus::Input => self
                .dock
                .iter()
                .find(|e| e.id == self.c.web.default_engine)
                .map_or("", |e| &e.label),
        }
        .to_owned();
        let g = &mut self.canvas;
        g.image("bull", 10., bar_y + 13., 50.);

        let hint_w = g.measure(&hint, type_.hint).min(200.) + 1.;
        g.text(
            &hint,
            [HINT_END - hint_w, bar_y, hint_w, HEAD],
            type_.hint,
            Face::Trailing,
            muted,
        );
        let key_x = REVEAL_X + (CHIP - 28.) / 2.;
        g.fill([key_x, bar_y + 26., 28., 24.], 7., fg, palette.chip);
        g.text(
            "\u{e751}",
            [key_x, bar_y + 26., 28., 24.],
            type_.hint,
            Face::Icon,
            muted,
        );

        // Scroll the query so the caret stays in the room left of the hint.
        let room = HINT_END - hint_w - 16. - QUERY_X;
        let (a, b) = selected(self.edit);
        let units: Vec<u16> = self.q.encode_utf16().collect();
        let part = |from: usize, to: usize| {
            String::from_utf16_lossy(&units[from.min(units.len())..to.min(units.len())])
        };
        let mut first = 0;
        while first < b && g.measure(&part(first, b), type_.query) > room {
            first += 1;
        }
        let shown = part(first, units.len());
        let focused = self.focus == Focus::Input;
        if a != b && focused {
            let from = g.measure(&part(first, a.max(first)), type_.query);
            let to = g.measure(&part(first, b), type_.query).min(room);
            g.fill(
                [QUERY_X - 2. + from, bar_y + 20., to - from + 4., 36.],
                7.,
                accent,
                0.28,
            )
        }
        let area = [QUERY_X, bar_y, room + 4., HEAD];
        if shown.is_empty() {
            g.text("Search anything…", area, type_.query, Face::Regular, muted)
        } else {
            g.text(&shown, area, type_.query, Face::Regular, fg)
        }
        if a == b && focused {
            let x = g.measure(&part(first, a), type_.query).min(room);
            g.fill([QUERY_X - 1. + x, bar_y + 23., 2., 30.], 1., accent, 1.)
        }
    }

    fn rows(&mut self, palette: &style::Palette, type_: style::Type) {
        let style::Palette { fg, muted, .. } = *palette;
        let accent = settings::accent_hex(&self.c.accent, self.light);
        let g = &mut self.canvas;
        for (i, r) in self.results.rows.iter().enumerate() {
            let y = self.placement.rows_y + ROW * i as f32;
            let active = self.focus == Focus::Row(i);
            if active {
                g.fill(
                    [8., y + 2., WIDTH - 16., ROW - 4.],
                    11.,
                    accent,
                    palette.selection,
                );
            }
            if !g.image(&r.target, 23., y + 11., 32.) {
                g.fill([23., y + 11., 32., 32.], 9., fg, palette.chip);
                g.text(
                    style::kind_icon(r.kind, &r.target),
                    [23., y + 11., 32., 32.],
                    type_.glyph,
                    Face::Icon,
                    fg,
                )
            }
            let running = self.running.get(i).is_some_and(|n| *n != 0);
            let category = if running { "Running" } else { r.kind.label() };
            let detail = if r.detail.is_empty() || r.detail == category {
                category.to_owned()
            } else {
                format!("{category}  ·  {}", r.detail)
            };
            let text_row = matches!(r.kind, Kind::File | Kind::Path) && effects::is_text(&r.target);
            let end = if text_row {
                COPY_X - 10.
            } else {
                REVEAL_X - 10.
            };
            g.text(
                &r.title,
                [68., y - 1., end - 68., 35.],
                type_.title,
                Face::Medium,
                fg,
            );
            let off = if running {
                g.fill([68., y + 37., 6., 6.], 3., accent, 1.);
                11.
            } else {
                0.
            };
            g.text(
                &detail,
                [68. + off, y + 24., end - 68. - off, 32.],
                type_.detail,
                Face::Regular,
                muted,
            );
            if text_row {
                for (n, icon) in ["\u{e8c8}", "\u{e838}"].into_iter().enumerate() {
                    let x = [COPY_X, REVEAL_X][n];
                    let chip = [x, y + (ROW - CHIP) / 2., CHIP, CHIP];
                    let chosen = active && self.inline == n + 1;
                    if chosen {
                        g.fill(chip, 9., accent, 0.38);
                    } else if active {
                        g.fill(chip, 9., fg, palette.chip);
                    }
                    g.text(
                        icon,
                        chip,
                        type_.glyph,
                        Face::Icon,
                        if active { fg } else { muted },
                    )
                }
            } else {
                g.text(
                    style::action_icon(r.kind, running && self.c.switch_running),
                    [REVEAL_X, y, CHIP, ROW],
                    type_.glyph,
                    Face::Icon,
                    if active { fg } else { muted },
                )
            }
        }
    }

    fn dock_icons(&mut self, palette: &style::Palette, type_: style::Type) {
        let style::Palette { bg, fg, .. } = *palette;
        let accent = settings::accent_hex(&self.c.accent, self.light);
        let (count, left, start) = self.dock_geometry();
        let top = self.placement.dock_y;
        let g = &mut self.canvas;
        for (j, e) in self.dock.iter().skip(start).take(count).enumerate() {
            let x = left + DOCK_SLOT * j as f32;
            if self.focus == Focus::Dock(start + j) {
                g.fill(
                    [x + 4., top + 10., 47., 46.],
                    14.,
                    accent,
                    palette.selection,
                );
                g.fill([x + 22., top + 50., 11., 3.], 1.5, accent, 1.)
            }
            if !g.image(&e.id, x + 13.5, top + 19., 28.) {
                g.text(
                    &e.label.chars().take(2).collect::<String>().to_uppercase(),
                    [x + 12., top + 19., 35., 28.],
                    type_.title,
                    Face::Medium,
                    fg,
                )
            }
            if self.alt && start + j < 8 {
                // The badge grows with the floored digit size.
                let side = (type_.detail + 2).max(19) as f32;
                let badge = [x + DOCK_SLOT - side, top + 3., side, side];
                let digit = (j + 1).to_string();
                let width = g.measure(&digit, type_.detail);
                g.fill(badge, 6., fg, 1.);
                g.text(
                    &digit,
                    [
                        badge[0] + (side - width) / 2.,
                        badge[1] - 2.,
                        width + 2.,
                        side + 4.,
                    ],
                    type_.detail,
                    Face::Regular,
                    bg,
                )
            }
        }
    }
}
