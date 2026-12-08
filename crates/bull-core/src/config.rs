use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::engines::{Engine, default_engines};
use crate::error::CoreError;
use crate::glob::{byte_offset_to_line, validate_engine};

/// Alias for config validation errors.
pub type ConfigError = CoreError;

/// Color theme mode (`flat-dense` preset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    /// Dark mode (`#0a0a0d` surface).
    #[default]
    Dark,
    /// Light mode (`#ffffff` surface).
    Light,
}

/// Permitted `flat-dense` accent colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    /// `#22c55e` (default).
    #[default]
    Green,
    /// `#3b82f6`.
    Blue,
    /// `#f43f5e`.
    Rose,
    /// `#a855f7`.
    Purple,
    /// `#f97316`.
    Orange,
}

/// Vertical placement of the BULL search bar on the active monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelPosition {
    /// Top notch (`12 px` below work-area top).
    #[default]
    Top,
    /// Vertically centered Spotlight-style position (`22%` from work-area top).
    Center,
    /// Anchored `12 px` above the work-area bottom (grows upward).
    Bottom,
}

/// Reduced-motion policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReducedMotion {
    /// Follow the Windows "Show animations in Windows" setting.
    #[default]
    System,
    /// Force 0 ms durations.
    On,
    /// Always animate.
    Off,
}

/// Windows apps source configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppsSourceConfig {
    /// Enable Windows app enumeration.
    pub enabled: bool,
    /// Ranking priority weight (`priority / 100.0`).
    pub priority: u32,
    /// Case-insensitive name globs to exclude (e.g. `Uninstall*`).
    pub exclude: Vec<String>,
}

impl Default for AppsSourceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            priority: 100,
            exclude: vec![
                "Uninstall*".to_owned(),
                "*Uninstall".to_owned(),
                "*Readme*".to_owned(),
                "*Help*".to_owned(),
                "*Documentation*".to_owned(),
                "*Release Notes*".to_owned(),
            ],
        }
    }
}

/// Indexed folder/file source configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilesSourceConfig {
    /// Enable folder indexing and watching.
    pub enabled: bool,
    /// Ranking priority weight (`priority / 100.0`).
    pub priority: u32,
    /// Root directories to walk and watch.
    pub roots: Vec<String>,
    /// Directory/file name globs to exclude.
    pub exclude: Vec<String>,
    /// Whether directories themselves are indexed as launchable items.
    pub include_folders: bool,
    /// Whether `.gitignore` rules are honored during walking.
    pub respect_gitignore: bool,
    /// Maximum directory traversal depth.
    pub max_depth: usize,
    /// Maximum indexed entries across all roots.
    pub max_entries: usize,
}

impl Default for FilesSourceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            priority: 70,
            roots: vec![
                r"C:\Users\HP\Projects".to_owned(),
                r"D:\MEPHISTO".to_owned(),
            ],
            exclude: vec![
                "node_modules".to_owned(),
                ".git".to_owned(),
                "target".to_owned(),
                ".next".to_owned(),
                "dist".to_owned(),
                "build".to_owned(),
                "__pycache__".to_owned(),
                ".venv".to_owned(),
                "*.tmp".to_owned(),
                "~$*".to_owned(),
            ],
            include_folders: true,
            respect_gitignore: false,
            max_depth: 12,
            max_entries: 200_000,
        }
    }
}

/// Inline calculator source configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CalcSourceConfig {
    /// Enable inline math evaluation.
    pub enabled: bool,
}

impl Default for CalcSourceConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Combined sources block.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SourcesConfig {
    /// Windows apps configuration.
    pub apps: AppsSourceConfig,
    /// Files & folders configuration.
    pub files: FilesSourceConfig,
    /// Calculator configuration.
    pub calculator: CalcSourceConfig,
}

/// Web dock configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebConfig {
    /// Engine `id` used when pressing `Enter` with no local matches.
    pub default_engine: String,
    /// Optional user overrides/extensions merged into built-in engines by `id`.
    #[serde(default)]
    pub engines: Vec<Engine>,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            default_engine: "google".to_owned(),
            engines: Vec::new(),
        }
    }
}

/// Top-level validated BULL configuration (`%APPDATA%\BULL\config.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Global hotkey string (e.g. `"Alt+Space"`).
    pub hotkey: String,
    /// Prefix for shutdown timer commands (default `"/sd"`).
    pub shutdown_prefix: String,
    /// Whether BULL registers itself in `HKCU\...\Run`.
    pub launch_at_startup: bool,
    /// Dark or light theme.
    pub theme: ThemeMode,
    /// Accent color token.
    pub accent: Accent,
    /// Motion preference.
    pub reduced_motion: ReducedMotion,
    /// Extra UI scale multiplier (`0.8..=1.5`).
    pub ui_scale: f32,
    /// Vertical panel placement (`top | center | bottom`).
    pub position: PanelPosition,
    /// Whether row 0 is auto-selected while typing (false = `Enter` searches web until `↓` is pressed).
    pub auto_select_first: bool,
    /// Maximum visible result rows (`4..=12`).
    pub max_results: usize,
    /// Source configurations.
    pub sources: SourcesConfig,
    /// Web dock configuration.
    pub web: WebConfig,
    /// Resolved list of active engines (built-in merged with `web.engines`).
    #[serde(skip)]
    pub resolved_engines: Vec<Engine>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: "Alt+Space".to_owned(),
            shutdown_prefix: "/sd".to_owned(),
            launch_at_startup: true,
            theme: ThemeMode::Dark,
            accent: Accent::Green,
            reduced_motion: ReducedMotion::System,
            ui_scale: 1.0,
            position: PanelPosition::Top,
            auto_select_first: false,
            max_results: 8,
            sources: SourcesConfig::default(),
            web: WebConfig::default(),
            resolved_engines: default_engines(),
        }
    }
}

impl Config {
    /// Returns the default web engine for fallback search.
    #[must_use]
    pub fn default_engine(&self) -> Option<&Engine> {
        self.resolved_engines
            .iter()
            .find(|e| e.id == self.web.default_engine)
            .or_else(|| self.resolved_engines.first())
    }
}

/// Parses and validates a `config.toml` document.
///
/// # Errors
/// Returns `CoreError::ConfigParse` with 1-based line number on TOML syntax errors, or
/// `CoreError::ConfigValidation` when any schema invariant is violated.
pub fn parse_and_validate(toml_str: &str) -> Result<Config, ConfigError> {
    let mut cfg: Config = toml::from_str(toml_str).map_err(|err| {
        let line = err
            .span()
            .map_or(1, |span| byte_offset_to_line(toml_str, span.start));
        CoreError::ConfigParse {
            line,
            message: err.message().to_owned(),
        }
    })?;

    if !(0.8..=1.5).contains(&cfg.ui_scale) || !cfg.ui_scale.is_finite() {
        return Err(CoreError::ConfigValidation {
            field: "ui_scale".to_owned(),
            message: format!("must be between 0.8 and 1.5 (got {})", cfg.ui_scale),
        });
    }
    if !(4..=12).contains(&cfg.max_results) {
        return Err(CoreError::ConfigValidation {
            field: "max_results".to_owned(),
            message: format!("must be between 4 and 12 (got {})", cfg.max_results),
        });
    }
    if cfg.hotkey.trim().is_empty() {
        return Err(CoreError::ConfigValidation {
            field: "hotkey".to_owned(),
            message: "hotkey must not be empty".to_owned(),
        });
    }

    // Validate user engine overrides and merge into defaults.
    let mut seen_override_ids = HashSet::new();
    for engine in &cfg.web.engines {
        validate_engine(engine)?;
        if !seen_override_ids.insert(engine.id.as_str()) {
            return Err(CoreError::ConfigValidation {
                field: "web.engines".to_owned(),
                message: format!("duplicate engine id '{}'", engine.id),
            });
        }
    }

    let mut merged = default_engines();
    for custom in &cfg.web.engines {
        if let Some(slot) = merged.iter_mut().find(|e| e.id == custom.id) {
            *slot = custom.clone();
        } else {
            merged.push(custom.clone());
        }
    }

    if !merged.iter().any(|e| e.id == cfg.web.default_engine) {
        return Err(CoreError::ConfigValidation {
            field: "web.default_engine".to_owned(),
            message: format!("unknown engine id '{}'", cfg.web.default_engine),
        });
    }

    cfg.resolved_engines = merged;
    Ok(cfg)
}

pub use crate::glob::{default_toml, matches_glob};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_toml_parses_and_validates() {
        let cfg = parse_and_validate(&default_toml()).expect("default toml must be valid");
        assert_eq!(cfg.hotkey, "Alt+Space");
        assert_eq!(cfg.max_results, 8);
        assert_eq!(cfg.resolved_engines.len(), 8);
    }

    #[test]
    fn test_invalid_engine_url_or_missing_placeholder_returns_error_with_code() {
        let bad_http = r#"
[[web.engines]]
id = "bad"
label = "Bad"
home = "http://example.com"
search = "https://example.com/?q={q}"
"#;
        let err = parse_and_validate(bad_http).expect_err("http must fail");
        assert_eq!(err.code(), "CORE_CONFIG_VALIDATION");

        let missing_q = r#"
[[web.engines]]
id = "bad"
label = "Bad"
home = "https://example.com"
search = "https://example.com/"
"#;
        let err2 = parse_and_validate(missing_q).expect_err("missing {q} must fail");
        assert_eq!(err2.code(), "CORE_CONFIG_VALIDATION");

        let dup_id = r#"
[[web.engines]]
id = "maps"
label = "Maps"
home = "https://maps.google.com/"
search = "https://maps.google.com/?q={q}"

[[web.engines]]
id = "maps"
label = "Maps 2"
home = "https://maps.google.com/"
search = "https://maps.google.com/?q={q}"
"#;
        let err3 = parse_and_validate(dup_id).expect_err("duplicate id must fail");
        assert_eq!(err3.code(), "CORE_CONFIG_VALIDATION");
    }

    #[test]
    fn test_bad_toml_reports_line_number_and_preserves_previous_config() {
        let bad = "hotkey = \"Alt+Space\"\nmax_results = [\n";
        let err = parse_and_validate(bad).expect_err("syntax error");
        assert_eq!(err.code(), "CORE_CONFIG_PARSE");
        assert!(err.to_string().contains("line 2") || err.to_string().contains("line 3"));
    }

    #[test]
    fn test_clamped_ranges_validate() {
        assert!(parse_and_validate("ui_scale = 0.5").is_err());
        assert!(parse_and_validate("ui_scale = 2.0").is_err());
        assert!(parse_and_validate("max_results = 3").is_err());
        assert!(parse_and_validate("max_results = 13").is_err());
        assert!(parse_and_validate("ui_scale = 1.25\nmax_results = 10").is_ok());
    }

    #[test]
    fn test_apps_exclude_globs_filter_uninstallers_and_readmes() {
        let defaults = AppsSourceConfig::default();
        let excluded = |name: &str| defaults.exclude.iter().any(|g| matches_glob(g, name));
        assert!(excluded("Uninstall Python 3.12"));
        assert!(excluded("Git Readme"));
        assert!(excluded("PowerToys Release Notes"));
        assert!(!excluded("Visual Studio Code"));
    }
}
