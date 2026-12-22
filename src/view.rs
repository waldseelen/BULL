use super::*;
use native::*;
use state::{App, DragState, Focus};
pub(super) fn work_area(w: HWND) -> (WorkArea, f32) {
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
    pub(super) fn dock_geometry(&self) -> (usize, f32, usize) {
        let count = self.dock.len().min(10);
        let x = dock_left(count);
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
                let i = start + ((x - left) / DOCK_SLOT) as usize;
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
            let text = matches!(r.kind, Kind::File | Kind::Path) && effects::is_text(&r.target);
            self.focus = Focus::Row(i);
            self.inline = 0;
            let a = if text && x >= paint::REVEAL_X - 4. {
                "reveal"
            } else if text && x >= paint::COPY_X - 4. {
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
}
