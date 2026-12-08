use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use bull_core::config::{Config, default_toml, parse_and_validate};
use notify::RecursiveMode;
use notify_debouncer_full::{DebouncedEvent, new_debouncer};

/// Result of reloading `config.toml`.
#[derive(Debug, Clone)]
pub enum ConfigReloadEvent {
    /// Successfully parsed and validated new configuration.
    Updated(Box<Config>),
    /// Parse or validation failed; UI keeps last valid config and displays pinned danger row.
    Error(String),
}

/// Owns the config file watcher thread/handle and exposes reload events to the UI thread.
pub struct ConfigHandle {
    /// Path to `%APPDATA%\BULL\config.toml`.
    pub path: PathBuf,
    /// Channel receiving debounced reload events.
    pub rx: Receiver<ConfigReloadEvent>,
    _watcher: Option<Box<dyn std::any::Any + Send>>,
}

/// Default path for `%APPDATA%\BULL\config.toml`.
#[must_use]
pub fn default_config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map_or_else(|| PathBuf::from("."), PathBuf::from);
    base.join("BULL").join("config.toml")
}

/// Ensures `config.toml` exists (writing defaults on first run), loads it, and starts watching.
#[must_use]
pub fn load_and_watch(
    path: PathBuf,
    on_change: impl Fn() + Send + Sync + 'static,
) -> (Config, Option<String>, ConfigHandle) {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&path, default_toml());
    }

    let (initial_cfg, initial_err) = match load_file(&path) {
        Ok(cfg) => (cfg, None),
        Err(msg) => (Config::default(), Some(msg)),
    };

    let (tx, rx) = mpsc::channel();
    let watch_path = path.clone();
    let watch_dir = path
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);

    let watcher = new_debouncer(
        Duration::from_millis(350),
        None,
        move |res: Result<Vec<DebouncedEvent>, Vec<notify::Error>>| {
            let Ok(events) = res else { return };
            let relevant = events.iter().any(|ev| {
                ev.paths
                    .iter()
                    .any(|p| p.file_name() == watch_path.file_name())
            });
            if !relevant {
                return;
            }
            let event = match load_file(&watch_path) {
                Ok(cfg) => ConfigReloadEvent::Updated(Box::new(cfg)),
                Err(msg) => ConfigReloadEvent::Error(msg),
            };
            let _ = tx.send(event);
            on_change();
        },
    )
    .ok()
    .and_then(|mut debouncer| {
        debouncer
            .watch(&watch_dir, RecursiveMode::NonRecursive)
            .ok()?;
        Some(Box::new(debouncer) as Box<dyn std::any::Any + Send>)
    });

    let handle = ConfigHandle {
        path,
        rx,
        _watcher: watcher,
    };
    (initial_cfg, initial_err, handle)
}

fn load_file(path: &Path) -> Result<Config, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("config.toml read error: {e}"))?;
    parse_and_validate(&text).map_err(|e| e.to_string())
}
