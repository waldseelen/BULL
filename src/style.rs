//! Tokens of the launcher: the glass-editorial surfaces and text colours, with
//! muted text lifted so it stays legible on a translucent panel.
use super::*;

pub struct Palette {
    pub bg: u32,
    pub fg: u32,
    pub muted: u32,
    /// Outer hairline, from the top edge to the bottom edge.
    pub edge: u32,
    pub edge_alpha: (f32, f32),
    /// White inner highlight along the top edge, fading downwards.
    pub shine: f32,
    pub divider: f32,
    /// Accent wash behind the keyboard selection.
    pub selection: f32,
    pub chip: f32,
}

impl Palette {
    pub fn new(light: bool) -> Self {
        if light {
            Self {
                bg: 0xf5f5f5,
                fg: 0x1a1a1a,
                muted: 0x43434a,
                edge: 0x0f172a,
                edge_alpha: (0.14, 0.22),
                shine: 0.75,
                divider: 0.09,
                selection: 0.13,
                chip: 0.06,
            }
        } else {
            Self {
                bg: 0x1a1a1a,
                fg: 0xededed,
                muted: 0xbdbdc6,
                edge: 0xffffff,
                edge_alpha: (0.22, 0.10),
                shine: 0.07,
                divider: 0.09,
                selection: 0.16,
                chip: 0.08,
            }
        }
    }
}

/// Type and glyph sizes in DIPs. Each has a floor in physical pixels, so that
/// small launcher scales shrink the panel more than the text.
#[derive(Clone, Copy)]
pub struct Type {
    pub query: u32,
    pub title: u32,
    pub detail: u32,
    pub hint: u32,
    pub glyph: u32,
}

impl Type {
    pub fn new(scale: f32) -> Self {
        let size = |dip: u32, pixels: f32| dip.max((pixels / scale).ceil() as u32);
        Self {
            query: size(25, 16.),
            title: size(17, 12.5),
            detail: size(13, 11.),
            hint: size(14, 11.),
            glyph: size(17, 12.),
        }
    }
}

pub fn kind_icon(kind: Kind, target: &str) -> &'static str {
    match kind {
        Kind::Calc => "\u{e8ef}",
        Kind::Folder => "\u{e838}",
        Kind::App => "\u{e74c}",
        Kind::Command => match target {
            "theme" => "\u{e706}",
            "settings" => "\u{e713}",
            "reindex" => "\u{e72c}",
            "quit" => "\u{e7e8}",
            _ => "\u{e756}",
        },
        Kind::Shutdown => "\u{e7e8}",
        Kind::Error => "\u{e7ba}",
        Kind::Url | Kind::Web => "\u{e774}",
        _ => "\u{e8a5}",
    }
}

/// What Enter does with a row, shown at its trailing edge.
pub fn action_icon(kind: Kind, running: bool) -> &'static str {
    match kind {
        Kind::Calc => "\u{e8c8}",
        Kind::Web => "\u{e721}",
        Kind::Command | Kind::Shutdown | Kind::Error => "\u{e751}",
        _ if running => "\u{e8ab}",
        _ => "\u{e8a7}",
    }
}
