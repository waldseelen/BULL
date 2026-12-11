use bull_core::item::{ItemKind, Target};
use egui::{Align2, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::actions::{ActionChord, is_text_file};
use crate::focus::RowFocusAction;
use crate::icons::IconCache;
use crate::results::{ResultRow, RowKind};
use crate::theme::Theme;

/// Output from rendering the result list.
#[derive(Debug, Default)]
pub struct ListOutput {
    /// Row index and action chord triggered by mouse click.
    pub clicked: Option<(usize, ActionChord)>,
    /// Row index hovered by pointer.
    pub hovered_row: Option<usize>,
}

/// Renders the result rows (`40 px` each) with optional `RECENT` header, icons, `Running` badge,
/// and 2 px left accent marker on the selected row.
pub fn render_list(
    ui: &mut Ui,
    rows: &[ResultRow],
    selected: Option<usize>,
    focused_action: RowFocusAction,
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
        let row_action = if is_selected {
            focused_action
        } else {
            RowFocusAction::Primary
        };
        let (resp, inline_chord) = render_row(ui, row, idx, is_selected, row_action, icons, theme);
        if let Some(chord) = inline_chord {
            out.clicked = Some((idx, chord));
        } else if resp.clicked() {
            out.clicked = Some((idx, ActionChord::Primary));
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
    idx: usize,
    is_selected: bool,
    focused_action: RowFocusAction,
    icons: &mut IconCache,
    theme: &Theme,
) -> (egui::Response, Option<ActionChord>) {
    let row_width = ui.available_width() - 12.0;
    let (outer, resp) = ui.allocate_exact_size(Vec2::new(row_width + 12.0, 40.0), Sense::click());
    let rect = Rect::from_min_size(
        Pos2::new(outer.left() + 6.0, outer.top() + 1.0),
        Vec2::new(row_width, 38.0),
    );

    let show_text_actions =
        is_text_file_row(row) && (is_selected || ui.rect_contains_pointer(rect));
    let mut inline_chord = None;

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

    let right_x = if show_text_actions {
        let (rx, chord) = render_text_file_buttons(ui, rect, idx, focused_action, theme);
        inline_chord = chord;
        rx
    } else {
        paint_row_right_meta(
            ui.painter(),
            rect,
            row,
            is_selected || resp.hovered(),
            theme,
        )
    };

    let painter = ui.painter();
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
    (resp, inline_chord)
}

pub fn is_text_file_row(row: &ResultRow) -> bool {
    match &row.kind {
        RowKind::Catalog { item, .. } => {
            matches!(&item.target, Target::File(p) if is_text_file(p))
        }
        RowKind::Path(p) => is_text_file(p),
        _ => false,
    }
}

fn render_text_file_buttons(
    ui: &mut Ui,
    row_rect: Rect,
    idx: usize,
    focused_action: RowFocusAction,
    theme: &Theme,
) -> (f32, Option<ActionChord>) {
    let mut chord = None;
    let btn_size = Vec2::splat(22.0);

    // Rightmost button: Open containing folder
    let folder_rect = Rect::from_center_size(
        Pos2::new(row_rect.right() - 18.0, row_rect.center().y),
        btn_size,
    );
    let folder_focused = focused_action == RowFocusAction::RevealFolder;
    let folder_resp = ui
        .interact(
            folder_rect,
            egui::Id::new(("row_folder_btn", idx)),
            Sense::click(),
        )
        .on_hover_text("Open containing folder (Ctrl+O)");
    if folder_resp.hovered() || folder_focused {
        ui.painter().rect_filled(
            folder_rect,
            CornerRadius::same(theme.radius_control),
            theme.surface_raised,
        );
    }
    if folder_focused {
        ui.painter().rect_stroke(
            folder_rect,
            CornerRadius::same(theme.radius_control),
            Stroke::new(2.0_f32, theme.focus_ring),
            egui::StrokeKind::Outside,
        );
    }
    let folder_col = if folder_resp.hovered() || folder_focused {
        theme.accent
    } else {
        theme.text_muted
    };
    paint_folder_glyph(ui.painter(), folder_rect.center(), folder_col);
    if folder_resp.clicked() {
        chord = Some(ActionChord::RevealInExplorer);
    }

    // Left of folder button: Copy file content
    let copy_rect = Rect::from_center_size(
        Pos2::new(folder_rect.left() - 15.0, row_rect.center().y),
        btn_size,
    );
    let copy_focused = focused_action == RowFocusAction::CopyContent;
    let copy_resp = ui
        .interact(
            copy_rect,
            egui::Id::new(("row_copy_btn", idx)),
            Sense::click(),
        )
        .on_hover_text("Copy file content");
    if copy_resp.hovered() || copy_focused {
        ui.painter().rect_filled(
            copy_rect,
            CornerRadius::same(theme.radius_control),
            theme.surface_raised,
        );
    }
    if copy_focused {
        ui.painter().rect_stroke(
            copy_rect,
            CornerRadius::same(theme.radius_control),
            Stroke::new(2.0_f32, theme.focus_ring),
            egui::StrokeKind::Outside,
        );
    }
    let copy_col = if copy_resp.hovered() || copy_focused {
        theme.accent
    } else {
        theme.text_muted
    };
    paint_copy_glyph(ui.painter(), copy_rect.center(), copy_col);
    if copy_resp.clicked() {
        chord = Some(ActionChord::CopyContent);
    }

    (copy_rect.left() - 8.0, chord)
}

fn paint_copy_glyph(painter: &egui::Painter, center: Pos2, color: egui::Color32) {
    let stroke = Stroke::new(1.3_f32, color);
    let back = Rect::from_center_size(center + Vec2::new(-1.8, -1.8), Vec2::new(7.5, 9.0));
    let front = Rect::from_center_size(center + Vec2::new(1.8, 1.8), Vec2::new(7.5, 9.0));
    painter.rect_stroke(
        back,
        CornerRadius::same(1),
        stroke,
        egui::StrokeKind::Middle,
    );
    painter.rect_stroke(
        front,
        CornerRadius::same(1),
        stroke,
        egui::StrokeKind::Middle,
    );
}

fn paint_folder_glyph(painter: &egui::Painter, center: Pos2, color: egui::Color32) {
    let stroke = Stroke::new(1.3_f32, color);
    let body = Rect::from_center_size(center + Vec2::new(0.0, 1.0), Vec2::new(11.0, 8.0));
    painter.rect_stroke(
        body,
        CornerRadius::same(1),
        stroke,
        egui::StrokeKind::Middle,
    );
    let tab_left = Pos2::new(body.left(), body.top());
    let tab_top_l = Pos2::new(body.left() + 1.0, body.top() - 2.5);
    let tab_top_r = Pos2::new(body.left() + 4.8, body.top() - 2.5);
    let tab_right = Pos2::new(body.left() + 6.0, body.top());
    painter.line_segment([tab_left, tab_top_l], stroke);
    painter.line_segment([tab_top_l, tab_top_r], stroke);
    painter.line_segment([tab_top_r, tab_right], stroke);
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
