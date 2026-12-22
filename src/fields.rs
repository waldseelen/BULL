use super::*;
use toml::Value;

#[derive(Clone)]
pub struct Field {
    pub group: String,
    pub key: String,
    pub label: String,
    pub values: Vec<String>,
    pub help: String,
    pub is_bool: bool,
}

pub fn pref<'a>(mut v: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    for k in key.split('.') {
        v = v.get_mut(k)?;
    }
    Some(v)
}

pub fn pref_get<'a>(mut v: &'a Value, key: &str) -> Option<&'a Value> {
    for k in key.split('.') {
        v = v.get(k)?;
    }
    Some(v)
}

pub fn show(v: &Value) -> String {
    match v {
        Value::Array(a) => a.iter().map(show).collect::<Vec<_>>().join("; "),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    }
}

pub fn setting_hint(key: &str) -> &'static str {
    match key {
        "hotkey" => {
            "Use Record or type Win+Space. This replaces language switching while BULL is running."
        }
        "launch_at_startup" => "Start BULL hidden in the tray when you sign in.",
        "hide_on_blur" => "Automatically dismiss the launcher when focus moves away.",
        "retain_seconds" => "How long to keep your last query after hiding (0–86400s).",
        "auto_select_first" => {
            "Off: Enter searches the web. On: Enter opens the first match. Explicit commands keep their own actions."
        }
        "switch_running" => {
            "Switch to an existing window when possible. Shift+Enter always requests another instance."
        }
        "shutdown_prefix" => "Leave blank to disable scheduled shutdown commands.",
        "max_results" => "Number of visible result rows (4–12).",
        "learn" => "Learn only from successful local selections. Web searches are never recorded.",
        "recent" => "Show recently used items when the query is empty.",
        "sources.apps.enabled" => "Include installed applications in search results.",
        "sources.apps.priority" => "Ranking weight applied to applications.",
        "sources.apps.exclude" => "Glob patterns for apps to hide, separated by semicolons.",
        "sources.calculator.enabled" => "Evaluate math expressions directly inside the search bar.",
        "sources.files.enabled" => "Index local files from your configured folders.",
        "sources.files.roots" => "Folders to index. Use Browse… or separate with semicolons.",
        "sources.files.exclude" => "Names or globs to skip while indexing.",
        "sources.files.priority" => "Ranking weight applied to indexed files.",
        "sources.files.include_folders" => "Include directories alongside files in results.",
        "sources.files.respect_gitignore" => "Skip paths ignored by .gitignore rules.",
        "sources.files.max_depth" => "Maximum directory depth to scan (0–128).",
        "sources.files.max_entries" => "Maximum number of indexed entries (1–2,000,000).",
        "web.default_engine" => "Engine used when pressing Enter without a local match.",
        "web.remember" => {
            "Tab starts on the last engine you used. Turn off to start with the first engine."
        }
        "web.order" => "Custom dock ordering by engine ID, separated by semicolons.",
        "private" => "Keywords or paths excluded from history, separated by semicolons.",
        "pins" => "Up to 4 pinned targets shown prominently, separated by semicolons.",
        "ui_scale" => "Launcher scale from 50% to 150% (0.50–1.50) in 5% steps.",
        "position" => "Screen anchor preset (top, center, bottom, or custom).",
        "position_x" => "Horizontal screen position (0% left to 100% right).",
        "position_y" => "Vertical screen position (0% top to 100% bottom).",
        "opacity" => "Surface opacity from 50% to 100%.",
        "transparency" => "Use a translucent surface when allowed by Windows.",
        "theme" => "Choose System, Light, or Dark appearance.",
        "accent" => "Accent color used for active selections, switches, and focus.",
        "reduced_motion" => "Minimize animations (system, on, or off).",
        _ => "Changes apply immediately. Reset restores the default value.",
    }
}

pub fn fields(c: &Config) -> Vec<Field> {
    let mut all = vec![];
    let mut v = Value::try_from(c).unwrap();
    for &(group, key, label, options) in PREFS {
        let Some(entry) = pref(&mut v, key) else {
            continue;
        };
        let is_bool = entry.is_bool();
        let help = if key == "web.default_engine" {
            c.dock()
                .iter()
                .map(|e| e.id.clone())
                .collect::<Vec<_>>()
                .join("|")
        } else if key == "web.order" {
            "Select an engine above and use Ctrl+Up / Ctrl+Down, or enter IDs separated by semicolons.".into()
        } else if !options.is_empty() {
            options.to_owned()
        } else if entry.is_array() {
            "Separate entries with a semicolon.".to_owned()
        } else {
            setting_hint(key).to_owned()
        };
        all.push(Field {
            group: group.into(),
            key: key.into(),
            label: label.into(),
            values: vec![show(entry)],
            help,
            is_bool,
        });
    }
    for (name, default) in ACTIONS {
        all.push(Field {
            group: "Keybindings".into(),
            key: format!("key:{name}"),
            label: match *name {
                "activate" => "Activate selection".into(),
                "elevate" => "Run as administrator".into(),
                "actions" => "Quick actions".into(),
                "down_alt" => "Next result (alternate)".into(),
                "up_alt" => "Previous result (alternate)".into(),
                "new" => "New instance".into(),
                "next" => "Next engine / complete".into(),
                "previous" => "Previous engine / complete".into(),
                "dock_open" => "Activate dock".into(),
                n if n.starts_with("engine") => format!("Engine {}", &n[6..]),
                n => format!("{}{}", n[..1].to_uppercase(), &n[1..]),
            },
            values: vec![binding(&c.bindings, name).into()],
            help: format!("Record a shortcut or type it. Default: {default}"),
            is_bool: false,
        });
    }
    for (kind, list) in [("Alias", &c.aliases), ("Keyword", &c.web.keywords)] {
        for (name, target) in list {
            all.push(shortcut(kind, name, target));
        }
    }
    let dock_start = all
        .iter()
        .position(|f| f.group == "Web & Dock")
        .unwrap_or(all.len());
    for (i, e) in c.dock().iter().enumerate() {
        let mut entry = engine(e);
        entry.label = format!("{:02}   {}", i + 1, e.label);
        all.insert(dock_start + i, entry);
    }
    all
}

pub fn shortcut(kind: &str, name: &str, target: &str) -> Field {
    Field {
        group: "Shortcuts".into(),
        key: format!("{kind}:{name}"),
        label: format!("{kind}   {name}"),
        values: vec![name.into(), target.into()],
        help: if kind == "Alias" {
            "Name + app name, file, folder or URL."
        } else {
            "Name + engine IDs, e.g. github,google. Enter opens all listed sites."
        }
        .into(),
        is_bool: false,
    }
}

pub fn engine(e: &Engine) -> Field {
    Field {
        group: "Web & Dock".into(),
        key: format!("Engine:{}", e.id),
        label: format!("Engine   {}", e.label),
        values: vec![
            e.id.clone(),
            e.label.clone(),
            e.home.clone(),
            e.search.clone(),
            e.icon.clone(),
        ],
        help: "Ctrl+Up / Ctrl+Down to reorder. Use {q} once in the HTTPS search URL. Optional local SVG icon.".into(),
        is_bool: false,
    }
}
