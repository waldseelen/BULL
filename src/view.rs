use super::*;
use native::*;
use state::{App, DragState, Focus};
pub fn accent(c: &Config) -> u32 {
    match c.accent.as_str() {
        "blue" => 0x59aaff,
        "orange" => 0xffab58,
        "violet" => 0xb49bfa,
        "pink" => 0xff81af,
        _ => 0x34d399,
    }
}
fn work_area(w: HWND) -> (WorkArea, f32) {
    let (r, dpi) = bounds(w);
    (
        WorkArea {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        },
        dpi,
    )
}
impl App {
    fn dock_geometry(&self) -> (usize, f32, usize) {
        let count = self.dock.len().min(10);
        let x = (WIDTH - count as f32 * 55.) / 2.;
        let page = match self.focus {
            Focus::Dock(i) => i / count,
            _ => 0,
        };
        (count, x, page * count)
    }
    pub fn pointer_down(&mut self, y: i32) {
        if !self.visible {
            return;
        }
        let ly = y as f32 / self.scale;
        let bar_y = self.placement.bar_y;
        if ly < bar_y || ly >= bar_y + HEAD {
            return;
        }
        let mut cursor = POINT::default();
        unsafe {
            GetCursorPos(&mut cursor);
            SetCapture(self.w);
        }
        self.drag = Some(DragState {
            start_sx: cursor.x,
            start_sy: cursor.y,
            start_wx: self.placement.x,
            start_anchor_y: self.placement.anchor_y,
            current_wx: self.placement.x,
            current_anchor_y: self.placement.anchor_y,
            moved: false,
        });
    }
    pub fn pointer_move(&mut self) {
        let Some(mut drag) = self.drag else {
            return;
        };
        let mut cursor = POINT::default();
        unsafe {
            GetCursorPos(&mut cursor);
        }
        let dx = cursor.x - drag.start_sx;
        let dy = cursor.y - drag.start_sy;
        if !drag.moved && (dx.abs() >= DRAG_THRESHOLD || dy.abs() >= DRAG_THRESHOLD) {
            drag.moved = true;
        }
        if drag.moved {
            drag.current_wx = drag.start_wx + dx;
            drag.current_anchor_y = drag.start_anchor_y + dy;
            self.drag = Some(drag);
            self.draw();
        }
    }
    pub fn pointer_up(&mut self, x: i32, y: i32) {
        if let Some(drag) = self.drag.take() {
            unsafe {
                ReleaseCapture();
            }
            if drag.moved {
                let (work, _) = work_area(self.w);
                let (xp, yp) =
                    window_to_percent(work, self.scale, self.placement.x, self.placement.anchor_y);
                self.save_position(xp, yp);
                unsafe {
                    SetFocus(self.edit);
                }
                self.draw();
                return;
            }
        }
        self.click(x, y);
    }
    pub fn cancel_drag(&mut self) {
        if self.drag.take().is_some() && self.visible {
            self.draw();
        }
    }
    fn save_position(&mut self, xp: usize, yp: usize) {
        let prev = (*self.c).clone();
        let mut next = prev.clone();
        next.position = "custom".into();
        next.position_x = xp.min(100);
        next.position_y = yp.min(100);
        self.c = Arc::new(next.clone());
        if self.config_error.is_empty()
            && let Err(e) = store::unchanged(&prev).and_then(|_| store::save(&next))
        {
            self.flash(&e);
        }
    }
    pub fn click(&mut self, x: i32, y: i32) {
        if !self.visible || !self.fresh || title(self.edit) != self.q {
            return;
        }
        let (x, y) = (x as f32 / self.scale, y as f32 / self.scale);
        let p = self.placement;
        if y >= p.bar_y && y < p.bar_y + HEAD {
            if x < 64. {
                self.open_settings()
            } else {
                unsafe {
                    SetFocus(self.edit);
                }
                select(self.edit, self.q.encode_utf16().count(), -1)
            }
            return;
        }
        if y >= p.panel_h {
            let (_, left, start) = self.dock_geometry();
            if x >= left {
                let i = start + ((x - left) / 55.) as usize;
                if i < self.dock.len() {
                    self.engine(i)
                }
            }
            return;
        }
        if y < p.rows_y {
            return;
        }
        let i = ((y - p.rows_y) / ROW) as usize;
        if let Some(r) = self.results.rows.get(i) {
            let text = effects::is_text(&r.target);
            self.focus = Focus::Row(i);
            self.inline = 0;
            let a = if text && x > 510. {
                "reveal"
            } else if text && x > 440. {
                "content"
            } else {
                "activate"
            };
            self.key_action(a)
        }
    }
    pub fn draw(&mut self) {
        if !self.visible {
            return;
        }
        if let Err(e) = self.paint() {
            store::log(&format!("Render failure: {}", e.code().0));
            if let Ok(new) = graphics::Canvas::new() {
                self.canvas = new;
                self.assets();
                if self.paint().is_err() {
                    self.hide(true);
                    error(
                        null_mut(),
                        "Could not display BULL. Check the graphics device.",
                    )
                }
            }
        }
    }
    fn paint(&mut self) -> windows::core::Result<()> {
        let (work, dpi) = work_area(self.w);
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
        let (count, left, start) = self.dock_geometry();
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
        let g = &mut self.canvas;
        g.begin(WIDTH, p.total_h, self.scale)?;
        let (bg, fg, muted, edge) = if self.light {
            (0xf7f7f8, 0x16171a, 0x54575b, 0xffffff)
        } else {
            (0x191b21, 0xf6f6f8, 0xbdc1cb, 0x868b98)
        };
        let accent = accent(&self.c);
        let alpha = effective_opacity(&self.c, store::setting("EnableTransparency"));
        let border_alpha = edge_alpha(alpha);
        for (x, y, w, height, r) in [
            (0., 0., WIDTH, p.panel_h, 25.),
            (
                left - 13.,
                p.dock_y,
                (count as f32) * 55. + 26.,
                DOCK_H,
                33.,
            ),
        ] {
            g.fill([x, y, w, height], r, edge, border_alpha);
            g.fill([x + 1., y + 1., w - 2., height - 2.], r - 1., bg, alpha)
        }
        let bar_y = p.bar_y;
        g.image("bull", 10., bar_y + 13., 50.);
        let hint = match self.focus {
            Focus::Dock(i) => self.dock.get(i).map_or("", |e| &e.label),
            Focus::Row(i) => {
                if self.running.get(i).is_some_and(|x| *x != 0) && self.c.switch_running {
                    "Switch"
                } else {
                    "Open"
                }
            }
            Focus::Input if self.results.primary => "Run",
            Focus::Input if self.results.scoped => "Local",
            Focus::Input => self
                .dock
                .iter()
                .find(|e| e.id == self.c.web.default_engine)
                .map_or("", |e| &e.label),
        };
        let (a, b) = selected(self.edit);
        let display = self
            .q
            .chars()
            .rev()
            .take(31)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<String>();
        if a != b && self.focus == Focus::Input {
            g.fill(
                [
                    64.,
                    bar_y + 19.,
                    (display.chars().count() as f32 * 14.).clamp(12., 365.),
                    38.,
                ],
                6.,
                accent,
                0.24,
            )
        }
        if display.is_empty() {
            g.text("Search anything…", [68., bar_y, 358., HEAD], 26, muted)
        } else {
            g.text(&display, [68., bar_y, 358., HEAD], 26, fg)
        }
        if a == b && self.focus == Focus::Input {
            let pos = String::from_utf16_lossy(&self.q.encode_utf16().take(a).collect::<Vec<_>>());
            let px = g.measure(&pos, 26).min(360.);
            g.fill([67. + px, bar_y + 23., 2., 30.], 1., accent, 1.)
        }
        g.text(hint, [452., bar_y, 102., HEAD], 14, muted);
        g.fill([550., bar_y + 25., 30., 26.], 7., fg, 0.1);
        g.text("↵", [557., bar_y + 23., 26., 28.], 18, fg);
        if !self.results.rows.is_empty() || !self.notice.is_empty() {
            let divider_y = if p.flip { bar_y } else { HEAD - 2. };
            g.fill([1., divider_y, WIDTH - 2., 1.], 0., fg, 0.12);
        }
        for (i, r) in self.results.rows.iter().enumerate() {
            let y = p.rows_y + ROW * i as f32;
            let active = self.focus == Focus::Row(i);
            if active {
                g.fill([8., y + 1., WIDTH - 16., ROW - 2.], 12., fg, 0.1);
                g.fill([10., y + 13., 3., 28.], 2., accent, 1.)
            }
            if !g.image(&r.target, 25., y + 10., 34.) {
                let symbol = match r.kind {
                    Kind::Calc => "=",
                    Kind::Folder => "▤",
                    Kind::App => "◈",
                    Kind::Command => "›",
                    Kind::Shutdown => "◷",
                    Kind::Error => "!",
                    Kind::Url | Kind::Web => "↗",
                    _ => "≡",
                };
                g.fill([25., y + 10., 34., 34.], 9., fg, 0.1);
                g.text(symbol, [34., y + 9., 25., 35.], 21, fg)
            }
            let running = self.running.get(i).is_some_and(|n| *n != 0);
            let detail = if running { "Running" } else { &r.detail };
            g.text(&r.title, [76., y + 4., 355., 25.], 17, fg);
            let off = if running {
                g.fill([77., y + 36., 7., 7.], 4., accent, 1.);
                12.
            } else {
                0.
            };
            g.text(detail, [76. + off, y + 28., 355., 21.], 13, muted);
            if effects::is_text(&r.target) && matches!(r.kind, Kind::File | Kind::Path) {
                for (n, label) in ["Copy", "Show"].iter().enumerate() {
                    let x = 446. + n as f32 * 65.;
                    if active && self.inline == n + 1 {
                        g.fill([x - 7., y + 12., 60., 30.], 8., accent, 0.28)
                    }
                    g.text(label, [x, y, 60., ROW], 14, fg)
                }
            } else {
                let verb = match r.kind {
                    Kind::Calc => "Copy",
                    Kind::Shutdown if r.title.starts_with("Cancel") => "Cancel",
                    Kind::Shutdown => "Schedule",
                    Kind::Web => "Search",
                    Kind::Command => "Run",
                    _ if running && self.c.switch_running => "Switch",
                    _ => "Open",
                };
                g.text(verb, [506., y, 82., ROW], 14, muted)
            }
        }
        if !self.notice.is_empty() {
            g.text(&self.notice, [22., p.notice_y, 560., 34.], 14, fg)
        }
        for (j, e) in self.dock.iter().skip(start).take(count).enumerate() {
            let x = left + 55. * j as f32;
            let y = p.dock_y + 33.;
            if self.focus == Focus::Dock(start + j) {
                g.fill([x + 3., y - 24., 48., 48.], 15., fg, 0.15);
                g.fill([x + 18., y + 20., 18., 3.], 2., accent, 1.)
            }
            if !g.image(&e.id, x + 14., y - 14., 28.) {
                g.text(
                    &e.label.chars().take(2).collect::<String>().to_uppercase(),
                    [x + 12., y - 14., 35., 28.],
                    17,
                    fg,
                )
            }
            if self.alt && start + j < 8 {
                g.fill([x + 32., y - 26., 20., 19.], 6., fg, 1.);
                g.text(&(j + 1).to_string(), [x + 38., y - 26., 15., 19.], 13, bg)
            }
        }
        g.finish(self.w, pos)
    }
}
