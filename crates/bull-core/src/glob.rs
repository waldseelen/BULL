use crate::engines::Engine;
use crate::error::CoreError;

/// Validates a custom engine entry (`https://` URLs and exactly one `{q}` placeholder).
///
/// # Errors
/// Returns `CoreError::ConfigValidation` if any engine invariant is violated.
pub fn validate_engine(engine: &Engine) -> Result<(), CoreError> {
    if engine.id.trim().is_empty() {
        return Err(CoreError::ConfigValidation {
            field: "web.engines.id".to_owned(),
            message: "engine id must not be empty".to_owned(),
        });
    }
    if !engine.home.starts_with("https://") {
        return Err(CoreError::ConfigValidation {
            field: format!("web.engines.{}.home", engine.id),
            message: "home URL must start with https://".to_owned(),
        });
    }
    if !engine.search.starts_with("https://") {
        return Err(CoreError::ConfigValidation {
            field: format!("web.engines.{}.search", engine.id),
            message: "search URL must start with https://".to_owned(),
        });
    }
    if engine.search.matches("{q}").count() != 1 {
        return Err(CoreError::ConfigValidation {
            field: format!("web.engines.{}.search", engine.id),
            message: "search URL must contain '{q}' exactly once".to_owned(),
        });
    }
    Ok(())
}

/// Converts a UTF-8 byte offset inside `src` to a 1-based line number.
#[must_use]
pub fn byte_offset_to_line(src: &str, offset: usize) -> usize {
    let clamped = offset.min(src.len());
    src[..clamped].bytes().filter(|&b| b == b'\n').count() + 1
}

/// Case-insensitive wildcard matcher supporting `*` and `?` for app/file exclude globs.
#[must_use]
pub fn matches_glob(pattern: &str, candidate: &str) -> bool {
    let pat: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let chars: Vec<char> = candidate.to_ascii_lowercase().chars().collect();
    let (mut p, mut c) = (0, 0);
    let (mut star_p, mut star_c) = (None, 0);

    while c < chars.len() {
        if p < pat.len() && (pat[p] == '?' || pat[p] == chars[c]) {
            p += 1;
            c += 1;
        } else if p < pat.len() && pat[p] == '*' {
            star_p = Some(p);
            star_c = c;
            p += 1;
        } else if let Some(sp) = star_p {
            p = sp + 1;
            star_c += 1;
            c = star_c;
        } else {
            return false;
        }
    }

    while p < pat.len() && pat[p] == '*' {
        p += 1;
    }
    p == pat.len()
}

/// Default `config.toml` written on first run (`SPEC.md` §9).
#[must_use]
pub fn default_toml() -> String {
    r#"hotkey            = "Alt+Space"
shutdown_prefix   = "/sd"         # /sd 80 (80 min), /sd 2000s (2000 sec), /sd a (abort)
launch_at_startup = true
theme             = "dark"        # dark | light
accent            = "green"       # green | blue | rose | purple | orange
reduced_motion    = "system"      # system | on | off
ui_scale          = 1.0           # 0.8 – 1.5, multiplies the monitor DPI scale
position          = "top"         # top | center | bottom
auto_select_first = false         # false = press Down to select local results; Enter searches web
max_results       = 8             # 4 – 12

[sources.apps]
enabled  = true
priority = 100
exclude  = ["Uninstall*", "*Uninstall", "*Readme*", "*Help*", "*Documentation*", "*Release Notes*"]

[sources.files]
enabled           = true
priority          = 70
roots             = ['C:\Users\HP\Projects', 'D:\MEPHISTO']
exclude           = ["node_modules", ".git", "target", ".next", "dist", "build", "__pycache__", ".venv", "*.tmp", "~$*"]
include_folders   = true
respect_gitignore = false
max_depth         = 12
max_entries       = 200000

[sources.calculator]
enabled = true

[web]
default_engine = "google"
# [[web.engines]] entries override/extend the built-in engines by id.
# [[web.engines]]
# id = "maps"
# label = "Maps"
# home = "https://maps.google.com/"
# search = "https://www.google.com/maps/search/{q}"
"#
    .to_owned()
}
