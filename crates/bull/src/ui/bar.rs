use bull_core::engines::Engine;
use egui::{Align, FontId, Id, Layout, Sense, Stroke, TextEdit, Ui, Vec2};

use crate::focus::FocusZone;
use crate::theme::Theme;
use crate::ui::dock::render_dock;

/// Output from rendering the top 44 px search bar + embedded web-engine dock.
#[derive(Debug, Default)]
pub struct BarOutput {
    /// True if the query text changed this frame.
    pub query_changed: bool,
    /// Engine index clicked or activated in the dock.
    pub activated_engine: Option<usize>,
    /// True if the user clicked inside the input box.
    pub input_clicked: bool,
}

/// Input state passed to `render_bar`.
pub struct BarParams<'a> {
    pub engines: &'a [Engine],
    pub focus: FocusZone,
    pub has_primary_intent: bool,
    pub request_input_focus: bool,
    pub select_all: bool,
    pub theme: &'a Theme,
}

/// Renders the 44 px notch search bar with left search glyph, `TextEdit`, and embedded dock.
pub fn render_bar(ui: &mut Ui, query: &mut String, params: &BarParams<'_>) -> BarOutput {
    let engines = params.engines;
    let focus = params.focus;
    let has_primary_intent = params.has_primary_intent;
    let request_input_focus = params.request_input_focus;
    let select_all = params.select_all;
    let theme = params.theme;
    let mut out = BarOutput::default();
    let input_id = Id::new("bull_search_input");

    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 44.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(12.0);

            // Left search glyph (accent when calc/path/explicit-URL intent is active).
            let glyph_color = if has_primary_intent {
                theme.accent
            } else {
                theme.text_subtle
            };
            draw_search_glyph(ui, glyph_color);
            ui.add_space(8.0);

            // Reserve space on the right for the embedded web-engine dock (20 px button + 2 px gap).
            let dock_width = f32::from(u16::try_from(engines.len()).unwrap_or(8)) * 22.0 + 16.0;
            let input_width = (ui.available_width() - dock_width).max(120.0);

            let edit = TextEdit::singleline(query)
                .id(input_id)
                .frame(false)
                .desired_width(input_width)
                .font(FontId::proportional(15.0))
                .text_color(theme.text_primary)
                .hint_text(
                    egui::RichText::new("Search or open...")
                        .color(theme.text_subtle)
                        .size(15.0),
                );

            let resp = ui.add(edit);
            if resp.changed() {
                out.query_changed = true;
            }
            if resp.clicked() {
                out.input_clicked = true;
            }
            if request_input_focus && matches!(focus, FocusZone::Input | FocusZone::List { .. }) {
                resp.request_focus();
                if select_all
                    && !query.is_empty()
                    && let Some(mut state) = TextEdit::load_state(ui.ctx(), input_id)
                {
                    let ccursor_range = egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(query.chars().count()),
                    );
                    state.cursor.set_char_range(Some(ccursor_range));
                    state.store(ui.ctx(), input_id);
                }
            }

            // Right-aligned embedded web-engine dock.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.0);
                out.activated_engine = render_dock(ui, engines, focus, theme);
            });
        },
    );

    out
}

fn draw_search_glyph(ui: &mut Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let p = ui.painter();
    let center = rect.center() - Vec2::new(1.5, 1.5);
    let r = 5.0;
    p.circle_stroke(center, r, Stroke::new(1.6_f32, color));
    let start = center + Vec2::splat(r * 0.72);
    let end = rect.right_bottom() - Vec2::splat(1.5);
    p.line_segment([start, end], Stroke::new(1.6_f32, color));
}
