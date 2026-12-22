//! The glass surface: tint and edges, all painted inside its own shape.
use super::*;
use windows_numerics::Vector2;

impl Canvas {
    /// One glass surface: tint, outer hairline and a top highlight. All depth
    /// stays inside the shape, so nothing outside it is ever painted.
    pub fn surface(&self, (area, radius): Surface, p: &style::Palette, alpha: f32) {
        self.fill(area, radius, p.bg, alpha);
        let [x, y, w, h] = area;
        let line = 1. / self.scale;
        let inset = |by: f32| [x + by, y + by, w - 2. * by, h - 2. * by];
        let (top, bottom) = p.edge_alpha;
        self.edge(
            inset(line / 2.),
            radius - line / 2.,
            [color(p.edge, top), color(p.edge, bottom)],
        );
        self.edge(
            inset(line * 1.5),
            radius - line * 1.5,
            [color(0xffffff, p.shine), color(0xffffff, 0.)],
        );
    }
    /// A one-pixel outline shading from the first colour at the top to the second.
    fn edge(&self, area: [f32; 4], radius: f32, [top, bottom]: [D2D1_COLOR_F; 2]) {
        let [x, y, _, h] = area;
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.,
                    color: top,
                },
                D2D1_GRADIENT_STOP {
                    position: 1.,
                    color: bottom,
                },
            ];
            let Ok(collection) = self.rt.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) else {
                return;
            };
            // The highlight dies out within the first rows of a tall panel.
            let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: Vector2 { X: x, Y: y },
                endPoint: Vector2 {
                    X: x,
                    Y: y + h.min(90.),
                },
            };
            if let Ok(brush) = self.rt.CreateLinearGradientBrush(&line, None, &collection) {
                self.rt
                    .DrawRoundedRectangle(&rounded(area, radius), &brush, 1. / self.scale, None);
            }
        }
    }
}
