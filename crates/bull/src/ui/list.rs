use bull_core::item::ItemKind;
use egui::{Align2, CornerRadius, FontId, Pos2, Rect, Sense, Ui, Vec2};

use crate::icons::IconCache;
use crate::results::{ResultRow, RowKind};
use crate::theme::Theme;

/// Output from rendering the result list.
#[derive(Debug, Default)]
pub struct ListOutput {
    /// Row index clicked with primary mouse button.
    pub clicked_row: Option<usize>,
    /// Row index hovered by pointer.
    pub hovered_row: Option<usize>,
}

/// Renders the result rows (`40 px` each) with optional `RECENT` header, icons, `Running` badge,
/// and 2 px left accent marker on the selected row.
pub fn render_list(
    ui: &mut Ui,
    rows: &[ResultRow],
    selected: Option<usize>,
    is_recent: bool,
    icons: &mut IconCache,
    theme: &Theme,
) -> ListOutput {
    let mut out = ListOutput::default();
    if rows.is_empty() {
        return out;
    }

    // 1 px top divider seam between bar and list.
    let (div_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(div_rect, 0.0, theme.border);

    if is_recent {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.label(
                egui::RichText::new("RECENT")
                    .size(10.0)
                    .strong()
                    .color(theme.text_subtle),
            );
        });
        ui.add_space(2.0);
    } else {
        ui.add_space(4.0);
    }

    for (idx, row) in rows.iter().enumerate() {
        let is_selected = selected == Some(idx);
        let resp = render_row(ui, row, is_selected, icons, theme);
        if resp.clicked() {
            out.clicked_row = Some(idx);
        }
        if resp.hovered() {
            out.hovered_row = Some(idx);
        }
    }

    ui.add_space(4.0);
    out
}

fn render_row(
    ui: &mut Ui,
    row: &ResultRow,
    is_selected: bool,
    icons: &mut IconCache,
    theme: &Theme,
) -> egui::Response {
    let row_width = ui.available_width() - 12.0;
    let (outer, resp) = ui.allocate_exact_size(Vec2::new(row_width + 12.0, 40.0), Sense::click());
    let rect = Rect::from_min_size(
        Pos2::new(outer.left() + 6.0, outer.top() + 1.0),
        Vec2::new(row_width, 38.0),
    );
    let painter = ui.painter();

    if is_selected {
        painter.rect_filled(
            rect,
            CornerRadius::same(theme.radius_control),
            theme.surface_hover,
        );
        let marker = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0, rect.top() + 7.0),
            Vec2::new(2.0, rect.height() - 14.0),
        );
        let marker_color = if row.is_danger {
            theme.danger
        } else {
            theme.accent
        };
        painter.rect_filled(marker, CornerRadius::same(1), marker_color);
    } else if resp.hovered() {
        painter.rect_filled(
            rect,
            CornerRadius::same(theme.radius_control),
            theme.surface_raised,
        );
    }

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 22.0, rect.center().y),
        Vec2::splat(20.0),
    );
    paint_row_icon(ui, row, icon_rect, icons, theme);

    let right_x = paint_row_right_meta(painter, rect, row, is_selected || resp.hovered(), theme);

    let text_left = rect.left() + 40.0;
    let avail_text_w = (right_x - text_left).max(60.0);
    let title_font = if row.monospace {
        FontId::monospace(13.5)
    } else {
        FontId::proportional(13.0)
    };
    let title_color = if row.is_danger {
        theme.danger
    } else {
        theme.text_primary
    };
    painter.text(
        Pos2::new(text_left, rect.top() + 12.0),
        Align2::LEFT_CENTER,
        ellipsize_end(&row.title, avail_text_w, 7.2),
        title_font,
        title_color,
    );

    if !row.subtitle.is_empty() {
        painter.text(
            Pos2::new(text_left, rect.top() + 27.0),
            Align2::LEFT_CENTER,
            ellipsize_middle(&row.subtitle, avail_text_w, 6.2),
            FontId::proportional(11.0),
            theme.text_subtle,
        );
    }

    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            true,
            is_selected,
            row.accessible_label(),
        )
    });
    resp
}

fn paint_row_right_meta(
    painter: &egui::Painter,
    rect: Rect,
    row: &ResultRow,
    show_hint: bool,
    theme: &Theme,
) -> f32 {
    let mut right_x = rect.right() - 12.0;
    if show_hint {
        let hint_galley = painter.layout_no_wrap(
            format!("↵ {}", row.action_hint),
            FontId::proportional(11.0),
            theme.text_subtle,
        );
        let hint_w = hint_galley.size().x;
        painter.galley(
            Pos2::new(
                right_x - hint_w,
                rect.center().y - hint_galley.size().y * 0.5,
            ),
            hint_galley,
            theme.text_subtle,
        );
        right_x -= hint_w + 10.0;
    }

    if row.is_running {
        let badge_galley = painter.layout_no_wrap(
            "Running".to_owned(),
            FontId::proportional(10.5),
            theme.text_muted,
        );
        let bw = badge_galley.size().x + 10.0;
        let bh = 18.0;
        let badge_rect = Rect::from_min_size(
            Pos2::new(right_x - bw, rect.center().y - bh * 0.5),
            Vec2::new(bw, bh),
        );
        painter.rect_filled(
            badge_rect,
            CornerRadius::same(theme.radius_control),
            theme.accent_soft,
        );
        painter.galley(
            Pos2::new(
                badge_rect.left() + 5.0,
                badge_rect.center().y - badge_galley.size().y * 0.5,
            ),
            badge_galley,
            theme.text_muted,
        );
        right_x -= bw + 8.0;
    }

    right_x
}

fn paint_row_icon(ui: &Ui, row: &ResultRow, rect: Rect, icons: &mut IconCache, theme: &Theme) {
    if let RowKind::Catalog { item, .. } = &row.kind
        && item.kind != ItemKind::Command
        && let Some(tex) = icons.get_or_request(item.id, &item.target)
    {
        egui::Image::from_texture(tex).paint_at(ui, rect);
        return;
    }

    let (glyph, color) = match &row.kind {
        RowKind::ConfigError => ("!", theme.danger),
        RowKind::Shutdown(_) => ("⏻", theme.accent),
        RowKind::Calc(_) => ("=", theme.accent),
        RowKind::Path(_) => ("/", theme.accent),
        RowKind::Url(_) | RowKind::WebFallback { .. } => ("@", theme.accent),
        RowKind::Catalog { item, .. } => match item.kind {
            ItemKind::App => ("A", theme.text_muted),
            ItemKind::File => ("F", theme.text_subtle),
            ItemKind::Folder => ("D", theme.text_muted),
            ItemKind::Command => (">", theme.accent),
        },
    };

    ui.painter().rect_filled(
        rect,
        CornerRadius::same(theme.radius_control),
        theme.surface_raised,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::monospace(11.0),
        color,
    );
}

fn ellipsize_end(s: &str, max_px: f32, char_w: f32) -> String {
    let max_chars = approx_char_budget(max_px, char_w, 8, 40);
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let prefix: String = s.chars().take(keep).collect();
    format!("{prefix}…")
}

fn ellipsize_middle(s: &str, max_px: f32, char_w: f32) -> String {
    let max_chars = approx_char_budget(max_px, char_w, 12, 50);
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_owned();
    }
    let half = max_chars.saturating_sub(1) / 2;
    let start: String = s.chars().take(half).collect();
    let end: String = s.chars().skip(total.saturating_sub(half)).collect();
    format!("{start}…{end}")
}

fn approx_char_budget(max_px: f32, char_w: f32, min_chars: usize, fallback: usize) -> usize {
    let ratio = (max_px / char_w).max(0.0);
    let parsed = format!("{ratio:.0}").parse::<usize>().unwrap_or(fallback);
    parsed.max(min_chars)
}
