use crate::prefs::PREFS;
use crate::{ACTIONS, binding, chord, web};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Sources {
    pub apps: Apps,
    pub files: Files,
    pub calculator: Calculator,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Engine {
    pub id: String,
    pub label: String,
    pub home: String,
    pub search: String,
    #[serde(default)]
    pub icon: String,
}
pub fn engines() -> Vec<Engine> {
    [
        (
            "youtube",
            "YouTube",
            "https://www.youtube.com/feed/subscriptions",
            "https://www.youtube.com/results?search_query={q}",
        ),
        (
            "youtubemusic",
            "YouTube Music",
            "https://music.youtube.com/library/playlists",
            "https://music.youtube.com/search?q={q}",
        ),
        (
            "google",
            "Google",
            "https://www.google.com/",
            "https://www.google.com/search?q={q}",
        ),
        (
            "gemini",
            "Gemini",
            "https://gemini.google.com/app",
            "https://gemini.google.com/app?prompt={q}",
        ),
        (
            "claude",
            "Claude",
            "https://claude.ai/new",
            "https://claude.ai/new?q={q}",
        ),
        (
            "chatgpt",
            "ChatGPT",
            "https://chatgpt.com/",
            "https://chatgpt.com/?q={q}",
        ),
        (
            "perplexity",
            "Perplexity",
            "https://www.perplexity.ai/",
            "https://www.perplexity.ai/search?q={q}",
        ),
        (
            "github",
            "GitHub",
            "https://github.com/",
            "https://github.com/search?q={q}",
        ),
    ]
    .into_iter()
    .map(|(id, label, home, search)| Engine {
        id: id.into(),
        label: label.into(),
        home: home.into(),
        search: search.into(),
        icon: String::new(),
    })
    .collect()
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub web: Web,
    pub hotkey: String,
    pub launch_at_startup: bool,
    pub hide_on_blur: bool,
    pub retain_seconds: usize,
    pub auto_select_first: bool,
    pub switch_running: bool,
    pub shutdown_prefix: String,
    pub theme: String,
    pub accent: String,
    pub position: String,
    pub position_x: usize,
    pub position_y: usize,
    pub reduced_motion: String,
    pub transparency: bool,
    pub opacity: usize,
    pub ui_scale: f32,
    pub max_results: usize,
    pub learn: bool,
    pub recent: bool,
    pub private: Vec<String>,
    pub pins: Vec<String>,
    pub sources: Sources,
    pub bindings: BTreeMap<String, String>,
    pub aliases: BTreeMap<String, String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            web: Web::default(),
            hotkey: "Alt+Space".into(),
            launch_at_startup: true,
            hide_on_blur: true,
            retain_seconds: 30,
            auto_select_first: false,
            switch_running: true,
            shutdown_prefix: "/sd".into(),
            theme: "system".into(),
            accent: "green".into(),
            position: "top".into(),
            position_x: 50,
            position_y: 12,
            reduced_motion: "system".into(),
            transparency: true,
            opacity: 92,
            ui_scale: 1.0,
            max_results: 8,
            learn: true,
            recent: true,
            private: vec![],
            pins: vec![],
            sources: Sources::default(),
            bindings: BTreeMap::new(),
            aliases: BTreeMap::new(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Apps {
    pub enabled: bool,
    pub priority: usize,
    pub exclude: Vec<String>,
}
impl Default for Apps {
    fn default() -> Self {
        Self {
            enabled: true,
            priority: 100,
            exclude: vec![
                "Uninstall*".into(),
                "*Uninstall".into(),
                "*Readme*".into(),
                "*Help*".into(),
                "*Documentation*".into(),
                "*Release Notes*".into(),
            ],
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Files {
    pub enabled: bool,
    pub roots: Vec<String>,
    pub exclude: Vec<String>,
    pub priority: usize,
    pub include_folders: bool,
    pub respect_gitignore: bool,
    pub max_depth: usize,
    pub max_entries: usize,
}
impl Default for Files {
    fn default() -> Self {
        Self {
            enabled: true,
            roots: vec![],
            exclude: vec![
                "node_modules".into(),
                ".git".into(),
                "target".into(),
                ".next".into(),
                "dist".into(),
                "build".into(),
                "__pycache__".into(),
                ".venv".into(),
                "*.tmp".into(),
                "~$*".into(),
            ],
            priority: 70,
            include_folders: true,
            respect_gitignore: false,
            max_depth: 12,
            max_entries: 200000,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Calculator {
    pub enabled: bool,
}
impl Default for Calculator {
    fn default() -> Self {
        Self { enabled: true }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub default_engine: String,
    pub remember: bool,
    pub order: Vec<String>,
    pub engines: Vec<Engine>,
    pub keywords: BTreeMap<String, String>,
}
impl Default for Web {
    fn default() -> Self {
        Self {
            default_engine: "google".into(),
            remember: true,
            order: vec![],
            engines: vec![],
            keywords: [
                ("yt", "youtube"),
                ("ytm", "youtubemusic"),
                ("g", "gemini"),
                ("gpt", "chatgpt"),
                ("c", "claude"),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect(),
        }
    }
}
impl Config {
    pub fn dock(&self) -> Vec<Engine> {
        let mut a = engines();
        for e in &self.web.engines {
            if let Some(x) = a.iter_mut().find(|x| x.id == e.id) {
                x.clone_from(e)
            } else {
                a.push(e.clone())
            }
        }
        a.sort_by_key(|x| {
            self.web
                .order
                .iter()
                .position(|id| id == &x.id)
                .unwrap_or(usize::MAX)
        });
        a
    }
    pub fn parse(raw: &str) -> Result<Self, String> {
        let c: Self = toml::from_str(raw).map_err(|e: toml::de::Error| e.to_string())?;
        c.validate()?;
        Ok(c)
    }
    pub fn validate(&self) -> Result<(), String> {
        let mut used = HashSet::new();
        let (m, v) = chord(&self.hotkey).ok_or("Unknown global hotkey")?;
        if m == 0 && !(112..=135).contains(&v) {
            return Err("Use a modifier or a function key".into());
        }
        used.insert((m, v));
        if self
            .bindings
            .keys()
            .any(|key| !ACTIONS.iter().any(|(name, _)| name == key))
        {
            return Err("Unknown keybinding".into());
        }
        for (name, _) in ACTIONS {
            let key = binding(&self.bindings, name);
            let pair = chord(key).ok_or_else(|| format!("Invalid binding for {name}"))?;
            if !used.insert(pair) {
                return Err(format!("Duplicate shortcut: {key}"));
            }
            if pair.0 & !4 == 0 && matches!(pair.1,48..=90|96..=111|186..=222) {
                return Err("Reserve plain letters and numbers for typing".into());
            }
        }
        let src = &self.sources.files;
        if !(4..=12).contains(&self.max_results)
            || !(0.50..=1.50).contains(&self.ui_scale)
            || self.position_x > 100
            || self.position_y > 100
            || !(50..=100).contains(&self.opacity)
            || self.pins.len() > 4
            || src.max_entries == 0
            || src.max_entries > 2000000
            || src.max_depth > 128
            || self.retain_seconds > 86400
        {
            return Err(
                "Check scale (0.5–1.5), position (0–100%), opacity (50–100%), rows (4–12), pins (≤4), depth and entry limits".into(),
            );
        }
        if src.roots.iter().any(|s| !crate::local_root(s)) {
            return Err("Use a local absolute folder or ~\\folder".into());
        }
        for (key, value) in [
            ("theme", &self.theme),
            ("position", &self.position),
            ("accent", &self.accent),
            ("reduced_motion", &self.reduced_motion),
        ] {
            if !PREFS
                .iter()
                .any(|x| x.1 == key && x.3.split('|').any(|v| v == value))
            {
                return Err(format!("Invalid {key}"));
            }
        }
        let mut ids = HashSet::new();
        for e in &self.web.engines {
            if e.id.is_empty()
                || e.id.contains([',', ' '])
                || !ids.insert(&e.id)
                || e.label.trim().is_empty()
                || e.search.matches("{q}").count() != 1
                || [&e.search, &e.home]
                    .iter()
                    .any(|u| !u.starts_with("https://") || web(u).is_none())
            {
                return Err("Use unique engine IDs, HTTPS URLs and one {q} in Search".into());
            }
        }
        let a = self.dock();
        let valid = |id: &str| a.iter().any(|e| e.id == id);
        let mut order = HashSet::new();
        if !valid(&self.web.default_engine)
            || self
                .web
                .order
                .iter()
                .any(|id| !valid(id) || !order.insert(id))
            || self
                .web
                .keywords
                .values()
                .any(|s| s.split(',').any(|id| !valid(id.trim())))
        {
            return Err("Unknown or duplicate engine reference".into());
        }
        for name in self.aliases.keys().chain(self.web.keywords.keys()) {
            if name.is_empty()
                || name.contains(char::is_whitespace)
                || name.contains([':', '=', '>', '/', '\\'])
                || matches!(name.to_lowercase().as_str(), "cd" | "bull")
            {
                return Err(format!("Invalid shortcut name: {name}"));
            }
        }
        if self.aliases.values().any(|s| {
            s.trim().is_empty()
                || s.contains('\0')
                || s.contains(':')
                    && !crate::local_root(s)
                    && !s.starts_with("shell:AppsFolder\\")
                    && !s.starts_with("::{")
                    && web(s).is_none()
        }) {
            return Err("Choose an application, path or HTTP(S) URL".into());
        }
        Ok(())
    }
}
