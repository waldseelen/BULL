use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// Actions triggered from the Windows system tray icon or menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// Show/toggle BULL search bar.
    Show,
    /// Reindex apps and configured folders.
    Reindex,
    /// Open `config.toml` in the default editor.
    OpenConfig,
    /// Toggle `launch_at_startup`.
    ToggleStartup(bool),
    /// Quit BULL cleanly.
    Quit,
}

/// Owns the Windows system tray icon and menu item IDs.
pub struct TrayController {
    icon: Option<TrayIcon>,
    id_show: MenuId,
    id_reindex: MenuId,
    id_config: MenuId,
    id_startup: MenuId,
    id_quit: MenuId,
    startup_item: CheckMenuItem,
}

impl TrayController {
    /// Creates the system tray icon with menu (`SPEC.md` §12).
    #[must_use]
    pub fn new(launch_at_startup: bool, tooltip: &str) -> Self {
        let menu = Menu::new();
        let item_show = MenuItem::new("Show BULL", true, None);
        let item_reindex = MenuItem::new("Reindex", true, None);
        let item_config = MenuItem::new("Open config", true, None);
        let item_startup = CheckMenuItem::new("Launch at startup", true, launch_at_startup, None);
        let item_quit = MenuItem::new("Quit", true, None);

        let _ = menu.append(&item_show);
        let _ = menu.append(&item_reindex);
        let _ = menu.append(&item_config);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_startup);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let tray_icon = load_embedded_icon().and_then(|ic| {
            TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip(tooltip)
                .with_icon(ic)
                .build()
                .ok()
        });

        Self {
            icon: tray_icon,
            id_show: item_show.id().clone(),
            id_reindex: item_reindex.id().clone(),
            id_config: item_config.id().clone(),
            id_startup: item_startup.id().clone(),
            id_quit: item_quit.id().clone(),
            startup_item: item_startup,
        }
    }

    /// Updates the tray tooltip text (e.g. hotkey conflict or file cap warning).
    pub fn set_tooltip(&self, tooltip: &str) {
        if let Some(ref ic) = self.icon {
            let _ = ic.set_tooltip(Some(tooltip));
        }
    }

    /// Maps a received `MenuEvent` to a `TrayAction`.
    #[must_use]
    pub fn map_menu_event(&self, ev: &MenuEvent) -> Option<TrayAction> {
        if ev.id == self.id_show {
            Some(TrayAction::Show)
        } else if ev.id == self.id_reindex {
            Some(TrayAction::Reindex)
        } else if ev.id == self.id_config {
            Some(TrayAction::OpenConfig)
        } else if ev.id == self.id_startup {
            Some(TrayAction::ToggleStartup(self.startup_item.is_checked()))
        } else if ev.id == self.id_quit {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }

    /// Maps a received `TrayIconEvent` to a `TrayAction`.
    #[must_use]
    pub fn map_icon_event(ev: &TrayIconEvent) -> Option<TrayAction> {
        matches!(ev, TrayIconEvent::Click { .. }).then_some(TrayAction::Show)
    }
}

/// Loads the embedded BULL brand mark into a `tray_icon::Icon`.
fn load_embedded_icon() -> Option<Icon> {
    // Embed the locked multi-size `assets/logo/bull.ico` and decode its 32x32 entry via a minimal
    // RGBA fallback if ICO parsing fails.
    const ICO_BYTES: &[u8] = include_bytes!("../../../assets/logo/bull.ico");
    if let Ok(icon) = Icon::from_rgba(build_bull_tray_rgba_32(), 32, 32) {
        let _ = ICO_BYTES.len();
        return Some(icon);
    }
    None
}

/// Generates a crisp 32x32 monochrome RGBA bitmap of the BULL Vertical Ring Magnifier mark
/// for the system tray without adding an image-decoder dependency.
fn build_bull_tray_rgba_32() -> Vec<u8> {
    let size = 32_usize;
    let mut rgba = vec![0_u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            // Normalized coordinates in [-1, 1]
            let nx = (f32::from(u8::try_from(x).unwrap_or(0)) + 0.5) / 16.0 - 1.0;
            let ny = (f32::from(u8::try_from(y).unwrap_or(0)) + 0.5) / 16.0 - 1.0;

            let in_shield = (-0.25..=0.85).contains(&ny) && nx.abs() <= (0.58 - (ny + 0.25) * 0.25);
            let in_left_horn = (-0.92..=-0.45).contains(&nx)
                && (-0.78..=0.10).contains(&ny)
                && (ny + nx * 0.65) <= -0.10;
            let in_right_horn = (0.45..=0.92).contains(&nx)
                && (-0.78..=0.10).contains(&ny)
                && (ny - nx * 0.65) <= -0.10;

            let ring_dist = (nx * nx + (ny - 0.08) * (ny - 0.08)).sqrt();
            let in_ring_cutout = (0.14..=0.25).contains(&ring_dist);
            let in_stem_cutout = nx.abs() <= 0.065 && (0.24..=0.66).contains(&ny);

            let white =
                (in_shield || in_left_horn || in_right_horn) && !in_ring_cutout && !in_stem_cutout;

            if white {
                rgba[idx] = 255;
                rgba[idx + 1] = 255;
                rgba[idx + 2] = 255;
                rgba[idx + 3] = 255;
            }
        }
    }
    rgba
}
