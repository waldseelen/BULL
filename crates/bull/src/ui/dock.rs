use bull_core::engines::Engine;
use egui::{CornerRadius, Image, ImageSource, Sense, Stroke, Ui, Vec2, include_image};

use crate::focus::FocusZone;
use crate::theme::Theme;

/// Renders the embedded web-engine dock inside the right side of the search bar.
///
/// Returns `Some(engine_index)` if a button was clicked.
pub fn render_dock(
    ui: &mut Ui,
    engines: &[Engine],
    focus: FocusZone,
    theme: &Theme,
) -> Option<usize> {
    let mut clicked = None;
    ui.spacing_mut().item_spacing.x = 2.0;

    // Parent layout is right-to-left, so iterate in reverse to preserve left-to-right visual order.
    for (idx, engine) in engines.iter().enumerate().rev() {
        let is_focused = matches!(focus, FocusZone::Dock { index } if index == idx);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());

        let hovered = resp.hovered();
        let active = is_focused || hovered;

        if hovered || is_focused {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(theme.radius_control),
                theme.surface_hover,
            );
        }

        if is_focused {
            ui.painter().rect_stroke(
                rect.expand(1.0),
                CornerRadius::same(theme.radius_control),
                Stroke::new(2.0_f32, theme.focus_ring),
                egui::StrokeKind::Outside,
            );
        }

        let scale = if resp.is_pointer_button_down_on() {
            0.95
        } else {
            1.0
        };
        let glyph_size = Vec2::splat(14.0 * scale);
        let glyph_rect = egui::Rect::from_center_size(rect.center(), glyph_size);

        if let Some(src) = built_in_svg(&engine.id) {
            let tint = if engine.id == "github" {
                theme.monochrome_dock_tint(active)
            } else if active {
                theme.dock_active_tint
            } else {
                theme.dock_rest_tint
            };
            Image::new(src).tint(tint).paint_at(ui, glyph_rect);
        } else {
            // 2-letter monogram fallback for user-defined engines without an icon.
            let mono: String = engine.label.chars().take(2).collect();
            let color = if active {
                theme.text_primary
            } else {
                theme.text_muted
            };
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                mono.to_uppercase(),
                egui::FontId::proportional(10.0),
                color,
            );
        }

        let shortcut_hint = if idx < 8 {
            format!("{} — Ctrl+{}", engine.label, idx + 1)
        } else {
            engine.label.clone()
        };

        let resp = resp.on_hover_text(shortcut_hint);
        if resp.clicked() {
            clicked = Some(idx);
        }
    }

    clicked
}

fn built_in_svg(id: &str) -> Option<ImageSource<'static>> {
    match id {
        "youtube" => Some(include_image!("../../../../assets/engines/youtube.svg")),
        "youtubemusic" => Some(include_image!(
            "../../../../assets/engines/youtubemusic.svg"
        )),
        "google" => Some(include_image!("../../../../assets/engines/google.svg")),
        "chatgpt" => Some(include_image!("../../../../assets/engines/chatgpt.svg")),
        "claude" => Some(include_image!("../../../../assets/engines/claude.svg")),
        "perplexity" => Some(include_image!("../../../../assets/engines/perplexity.svg")),
        "gemini" => Some(include_image!("../../../../assets/engines/gemini.svg")),
        "github" => Some(include_image!("../../../../assets/engines/github.svg")),
        _ => None,
    }
}
