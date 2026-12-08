use bull_core::item::ItemKind;
use egui::{Align, Layout, Sense, Ui, Vec2};

use crate::results::{ResultRow, RowKind};
use crate::theme::Theme;

/// Renders the 28 px context-sensitive keyboard hint footer (`SPEC.md` §2).
pub fn render_footer(
    ui: &mut Ui,
    selected_row: Option<&ResultRow>,
    query_non_empty: bool,
    default_engine_label: &str,
    theme: &Theme,
) {
    let (div_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_rect, 0.0, theme.border);

    let fallback_hint = format!(
        "↵ search {default_engine_label}   ↓ select result   ⇥ engines   ^1–8 quick   esc clear"
    );
    let hints: &str = match selected_row.map(|r| &r.kind) {
        Some(RowKind::Catalog { item, running_hwnd }) => match item.kind {
            ItemKind::App => {
                if running_hwnd.is_some() {
                    "↵ switch   ⇧↵ new   ^⇧↵ admin   ^O folder   ⇥ engines   esc close"
                } else {
                    "↵ open   ^⇧↵ admin   ^O folder   ⇥ engines   esc close"
                }
            }
            ItemKind::File | ItemKind::Folder => {
                "↵ open   ^O folder   ^⇧C copy path   ⇥ engines   esc close"
            }
            ItemKind::Command => "↵ run   ⇥ engines   esc close",
        },
        Some(RowKind::Calc(_)) => "↵ copy result   ⇥ engines   esc close",
        Some(RowKind::Path(_)) => "↵ open   ^O folder   ^⇧C copy path   esc close",
        Some(RowKind::Url(_) | RowKind::WebFallback { .. }) => {
            "↵ open in browser   ^⇧C copy url   ⇥ engines   esc close"
        }
        Some(RowKind::ConfigError) => "↵ open config.toml   esc close",
        Some(RowKind::Shutdown(_)) => "↵ schedule shutdown   esc close",
        None if query_non_empty => &fallback_hint,
        None => "↓ select recent   ⇥ engines   ^1–8 quick search   esc close",
    };

    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 28.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(14.0);
            ui.label(
                egui::RichText::new(hints)
                    .size(10.5)
                    .color(theme.text_subtle),
            );
        },
    );
}
