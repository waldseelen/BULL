use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

const INTER_TTF: &[u8] = include_bytes!("../../../assets/fonts/Inter.ttf");
const JETBRAINS_MONO_TTF: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono.ttf");

/// Installs embedded Inter (UI) and `JetBrains` Mono (calculator & paths) into `egui`.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "inter".to_owned(),
        Arc::new(FontData::from_static(INTER_TTF)),
    );
    fonts.font_data.insert(
        "jetbrains_mono".to_owned(),
        Arc::new(FontData::from_static(JETBRAINS_MONO_TTF)),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".to_owned());

    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "jetbrains_mono".to_owned());

    ctx.set_fonts(fonts);
}
