use bull_core::config::{Accent, ThemeMode};
use egui::{Color32, CornerRadius, Shadow, Stroke, Visuals};

/// `flat-dense` visual tokens (`D:\BRAINV\brain\design\presets\flat-dense.md`).
///
/// This is the ONLY file in `crates/bull/src/` permitted to construct `Color32` or hex values.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub surface: Color32,
    pub surface_raised: Color32,
    pub surface_hover: Color32,
    pub input: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub text_subtle: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub shadow_color: Color32,
    pub focus_ring: Color32,
    pub dock_rest_tint: Color32,
    pub dock_active_tint: Color32,
    pub is_dark: bool,
    pub radius_control: u8,
    pub radius_panel: u8,
    pub duration_fast_ms: u64,
    pub duration_base_ms: u64,
    pub duration_slow_ms: u64,
}

impl Theme {
    /// Builds a `flat-dense` theme for the given mode, accent, and reduced-motion flag.
    #[must_use]
    pub const fn from_config(mode: ThemeMode, accent: Accent, reduced_motion: bool) -> Self {
        let mut theme = match mode {
            ThemeMode::Dark => Self::dark(accent),
            ThemeMode::Light => Self::light(accent),
        };
        if reduced_motion {
            theme.duration_fast_ms = 0;
            theme.duration_base_ms = 0;
            theme.duration_slow_ms = 0;
        }
        theme
    }

    /// Dark mode (`#0a0a0d` surface).
    #[must_use]
    pub const fn dark(accent: Accent) -> Self {
        let (acc, acc_soft) = accent_colors_dark(accent);
        Self {
            surface: Color32::from_rgb(0x0a, 0x0a, 0x0d),
            surface_raised: Color32::from_rgb(0x11, 0x11, 0x16),
            surface_hover: Color32::from_rgb(0x19, 0x19, 0x20),
            input: Color32::from_rgb(0x0d, 0x0d, 0x11),
            text_primary: Color32::from_rgb(0xff, 0xff, 0xff),
            text_muted: Color32::from_rgb(0xb4, 0xb4, 0xbe),
            text_subtle: Color32::from_rgb(0x8e, 0x8e, 0x99),
            border: Color32::from_rgb(0x23, 0x23, 0x29),
            border_strong: Color32::from_rgb(0x34, 0x34, 0x3d),
            accent: acc,
            accent_soft: acc_soft,
            danger: Color32::from_rgb(0xfb, 0x71, 0x85),
            shadow_color: Color32::from_rgba_premultiplied(0, 0, 0, 115),
            focus_ring: acc,
            dock_rest_tint: Color32::from_rgba_premultiplied(191, 191, 191, 191),
            dock_active_tint: Color32::from_rgb(0xff, 0xff, 0xff),
            is_dark: true,
            radius_control: 6,
            radius_panel: 12,
            duration_fast_ms: 150,
            duration_base_ms: 200,
            duration_slow_ms: 300,
        }
    }

    /// Light mode (`#ffffff` surface).
    #[must_use]
    pub const fn light(accent: Accent) -> Self {
        let (acc, acc_soft) = accent_colors_light(accent);
        Self {
            surface: Color32::from_rgb(0xff, 0xff, 0xff),
            surface_raised: Color32::from_rgb(0xf4, 0xf4, 0xf7),
            surface_hover: Color32::from_rgb(0xea, 0xea, 0xf0),
            input: Color32::from_rgb(0xff, 0xff, 0xff),
            text_primary: Color32::from_rgb(0x09, 0x09, 0x0b),
            text_muted: Color32::from_rgb(0x3f, 0x3f, 0x46),
            text_subtle: Color32::from_rgb(0x52, 0x52, 0x5b),
            border: Color32::from_rgb(0xe2, 0xe2, 0xe8),
            border_strong: Color32::from_rgb(0xc8, 0xc8, 0xd2),
            accent: acc,
            accent_soft: acc_soft,
            danger: Color32::from_rgb(0xbe, 0x12, 0x3c),
            shadow_color: Color32::from_rgba_premultiplied(9, 9, 11, 31),
            focus_ring: acc,
            dock_rest_tint: Color32::from_rgba_premultiplied(191, 191, 191, 191),
            dock_active_tint: Color32::from_rgb(0xff, 0xff, 0xff),
            is_dark: false,
            radius_control: 6,
            radius_panel: 12,
            duration_fast_ms: 150,
            duration_base_ms: 200,
            duration_slow_ms: 300,
        }
    }

    /// Scales a color's alpha by `opacity` in `0.0..=1.0`.
    #[must_use]
    pub fn with_opacity(color: Color32, opacity: f32) -> Color32 {
        color.gamma_multiply(opacity.clamp(0.0, 1.0))
    }

    /// Tint for monochrome glyphs (like GitHub) that adapt to dark/light text color.
    #[must_use]
    pub fn monochrome_dock_tint(&self, active: bool) -> Color32 {
        let opacity = if active { 1.0 } else { 0.75 };
        Self::with_opacity(self.text_primary, opacity)
    }

    /// Standard notch panel drop shadow (`24 px` blur, `y = 8`).
    #[must_use]
    pub const fn panel_shadow(&self) -> Shadow {
        Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: self.shadow_color,
        }
    }

    /// Applies `Theme` tokens to an `egui::Context`.
    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = self.input;
        visuals.faint_bg_color = self.surface_raised;
        visuals.override_text_color = Some(self.text_primary);
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(self.radius_control);
        visuals.widgets.hovered.bg_fill = self.surface_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.border_strong);
        visuals.widgets.active.bg_fill = self.surface_hover;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.popup_shadow = self.panel_shadow();
        ctx.set_visuals(visuals);
    }
}

/// Evaluates `ease-enter = cubic-bezier(0.32, 0.72, 0.0, 1.0)` at `t` in `0.0..=1.0`.
#[must_use]
pub fn ease_enter(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    // Approximate cubic-bezier(0.32, 0.72, 0, 1) with 4 Newton-Raphson steps on x(u) = t.
    let mut u = t;
    for _ in 0..4 {
        let inv = 1.0 - u;
        let x = 3.0 * inv * inv * u * 0.32 + 3.0 * inv * u * u * 0.0 + u * u * u;
        let dx = 3.0 * inv * inv * 0.32 + 6.0 * inv * u * (0.0 - 0.32) + 3.0 * u * u;
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - (x - t) / dx).clamp(0.0, 1.0);
    }
    let inv = 1.0 - u;
    3.0 * inv * inv * u * 0.72 + 3.0 * inv * u * u * 1.0 + u * u * u
}

const fn accent_colors_dark(accent: Accent) -> (Color32, Color32) {
    match accent {
        Accent::Green => (
            Color32::from_rgb(0x22, 0xc5, 0x5e),
            Color32::from_rgba_premultiplied(34, 197, 94, 36),
        ),
        Accent::Blue => (
            Color32::from_rgb(0x3b, 0x82, 0xf6),
            Color32::from_rgba_premultiplied(59, 130, 246, 36),
        ),
        Accent::Rose => (
            Color32::from_rgb(0xf4, 0x3f, 0x5e),
            Color32::from_rgba_premultiplied(244, 63, 94, 36),
        ),
        Accent::Purple => (
            Color32::from_rgb(0xa8, 0x55, 0xf7),
            Color32::from_rgba_premultiplied(168, 85, 247, 36),
        ),
        Accent::Orange => (
            Color32::from_rgb(0xf9, 0x73, 0x16),
            Color32::from_rgba_premultiplied(249, 115, 22, 36),
        ),
    }
}

const fn accent_colors_light(accent: Accent) -> (Color32, Color32) {
    match accent {
        Accent::Green => (
            Color32::from_rgb(0x22, 0xc5, 0x5e),
            Color32::from_rgba_premultiplied(34, 197, 94, 31),
        ),
        Accent::Blue => (
            Color32::from_rgb(0x3b, 0x82, 0xf6),
            Color32::from_rgba_premultiplied(59, 130, 246, 31),
        ),
        Accent::Rose => (
            Color32::from_rgb(0xf4, 0x3f, 0x5e),
            Color32::from_rgba_premultiplied(244, 63, 94, 31),
        ),
        Accent::Purple => (
            Color32::from_rgb(0xa8, 0x55, 0xf7),
            Color32::from_rgba_premultiplied(168, 85, 247, 31),
        ),
        Accent::Orange => (
            Color32::from_rgb(0xf9, 0x73, 0x16),
            Color32::from_rgba_premultiplied(249, 115, 22, 31),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reduced_motion_zeroes_all_durations() {
        let normal = Theme::from_config(ThemeMode::Dark, Accent::Green, false);
        assert_eq!(normal.duration_fast_ms, 150);
        assert_eq!(normal.duration_base_ms, 200);
        assert_eq!(normal.duration_slow_ms, 300);

        let reduced = Theme::from_config(ThemeMode::Dark, Accent::Green, true);
        assert_eq!(reduced.duration_fast_ms, 0);
        assert_eq!(reduced.duration_base_ms, 0);
        assert_eq!(reduced.duration_slow_ms, 0);
    }
}
