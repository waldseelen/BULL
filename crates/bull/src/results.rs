use std::path::PathBuf;

use bull_core::calc::CalcResult;
use bull_core::config::Config;
use bull_core::engines::{Engine, UrlIntent, build_engine_url};
use bull_core::item::{Item, ItemKind};
use bull_core::query::QueryIntents;
use bull_core::rank::RankedItem;
use bull_core::shutdown::ShutdownIntent;

/// Explicit search status state machine (`SPEC.md` §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchStatus {
    /// Query is empty (showing `RECENT` section).
    Empty,
    /// `nucleo` is actively matching in the background.
    Matching,
    /// Matches are ready.
    Ready { total: u32 },
    /// No local matches; fallback web search row is shown.
    NoMatch,
}

/// Kind of display row in the result list.
#[derive(Debug, Clone)]
pub enum RowKind {
    /// Pinned config.toml parse/validation error banner.
    ConfigError,
    /// Scheduled Windows shutdown or abort command.
    Shutdown(ShutdownIntent),
    /// Inline calculator result.
    Calc(CalcResult),
    /// Existing absolute Windows/UNC path.
    Path(PathBuf),
    /// Explicit or bare-domain URL.
    Url(String),
    /// Indexed catalog item (App, File, Folder, or `InternalCommand`).
    Catalog {
        item: Item,
        running_hwnd: Option<isize>,
    },
    /// Fallback web search using the default engine when no local match exists.
    WebFallback { url: String },
}

/// Single renderable row in the result list.
#[derive(Debug, Clone)]
pub struct ResultRow {
    /// Primary title text.
    pub title: String,
    /// Secondary subtitle text.
    pub subtitle: String,
    /// Right-aligned action hint (`Switch`, `Open`, `Copy`, `Search`).
    pub action_hint: &'static str,
    /// Whether this row represents a currently running app.
    pub is_running: bool,
    /// Whether this row should be rendered in monospace (calculator).
    pub monospace: bool,
    /// Whether this row is an error banner (`danger` styling).
    pub is_danger: bool,
    /// Underlying row payload.
    pub kind: RowKind,
}

impl ResultRow {
    /// Accessible label for AccessKit / Windows Narrator (`SPEC.md` §11).
    #[must_use]
    pub fn accessible_label(&self) -> String {
        let kind_name = match &self.kind {
            RowKind::ConfigError => "Error",
            RowKind::Shutdown(_) => "Shutdown Timer",
            RowKind::Calc(_) => "Calculator",
            RowKind::Path(_) => "Path",
            RowKind::Url(_) => "URL",
            RowKind::Catalog { item, .. } => item.kind.label(),
            RowKind::WebFallback { .. } => "Web Search",
        };
        if self.is_running {
            format!("{}, {}, running", self.title, kind_name)
        } else {
            format!("{}, {}", self.title, kind_name)
        }
    }
}

/// Merges synthetic rows and ranked catalog matches in the canonical `SPEC.md` §4 order:
/// `config_error -> calc -> path -> explicit URL -> ranked items -> bare URL -> web fallback`.
#[must_use]
pub fn merge_results(
    intents: &QueryIntents,
    ranked: &[RankedItem],
    running_lookup: &dyn Fn(&Item) -> Option<isize>,
    cfg: &Config,
    config_error: Option<&str>,
) -> Vec<ResultRow> {
    let mut rows = Vec::with_capacity(cfg.max_results + 2);
    push_synthetic_top_rows(&mut rows, intents, config_error);

    for entry in ranked {
        // Internal `BULL:` commands only appear when the query starts with `bull` (`SPEC.md` §3.6).
        if entry.item.kind == ItemKind::Command && !intents.is_bull_command {
            continue;
        }
        let running_hwnd = if entry.item.kind == ItemKind::App {
            running_lookup(&entry.item)
        } else {
            None
        };
        let is_running = running_hwnd.is_some();
        let action_hint = if is_running { "Switch" } else { "Open" };

        rows.push(ResultRow {
            title: entry.item.title.clone(),
            subtitle: entry.item.subtitle.clone(),
            action_hint,
            is_running,
            monospace: false,
            is_danger: false,
            kind: RowKind::Catalog {
                item: entry.item.clone(),
                running_hwnd,
            },
        });
    }

    if let Some(UrlIntent::Bare(url)) = &intents.url {
        rows.push(ResultRow {
            title: url.clone(),
            subtitle: "Open bare domain in default browser".to_owned(),
            action_hint: "Open",
            is_running: false,
            monospace: false,
            is_danger: false,
            kind: RowKind::Url(url.clone()),
        });
    }

    // Fallback row when query is non-empty and there are no non-error rows.
    let has_actionable = rows.iter().any(|r| !r.is_danger);
    if !intents.raw.is_empty()
        && !has_actionable
        && let Some(engine) = cfg.default_engine()
    {
        rows.push(web_fallback_row(engine, &intents.raw));
    }

    let limit = cfg.max_results + usize::from(config_error.is_some());
    rows.truncate(limit);
    rows
}

fn push_synthetic_top_rows(
    rows: &mut Vec<ResultRow>,
    intents: &QueryIntents,
    config_error: Option<&str>,
) {
    if let Some(err) = config_error {
        rows.push(ResultRow {
            title: err.to_owned(),
            subtitle: "Fix config.toml to apply changes".to_owned(),
            action_hint: "Open",
            is_running: false,
            monospace: true,
            is_danger: true,
            kind: RowKind::ConfigError,
        });
    }
    if let Some(sd) = intents.shutdown {
        rows.push(ResultRow {
            title: sd.title(),
            subtitle: sd.subtitle(),
            action_hint: match sd {
                ShutdownIntent::Abort => "Cancel",
                ShutdownIntent::Schedule { .. } => "Schedule",
            },
            is_running: false,
            monospace: true,
            is_danger: false,
            kind: RowKind::Shutdown(sd),
        });
    }
    if intents.folded == "/t" || intents.folded.starts_with("/t ") {
        let item = Item {
            id: bull_core::item::item_id(ItemKind::Command, "BULL: Toggle Theme"),
            kind: ItemKind::Command,
            title: "Toggle Windows & BULL Theme (Dark / Light)".to_owned(),
            subtitle: "Switches Windows system + app theme immediately".to_owned(),
            search_text: "/t".to_owned(),
            title_folded: "toggle theme".to_owned(),
            alias_folded: None,
            target: bull_core::item::Target::Command(bull_core::item::InternalCommand::ToggleTheme),
        };
        rows.push(ResultRow {
            title: item.title.clone(),
            subtitle: item.subtitle.clone(),
            action_hint: "Toggle",
            is_running: false,
            monospace: false,
            is_danger: false,
            kind: RowKind::Catalog {
                item,
                running_hwnd: None,
            },
        });
    }

    if let Some(calc) = &intents.calc {
        rows.push(ResultRow {
            title: format!("= {}", calc.formatted),
            subtitle: calc.normalized_expr.clone(),
            action_hint: "Copy",
            is_running: false,
            monospace: true,
            is_danger: false,
            kind: RowKind::Calc(calc.clone()),
        });
    }
    if let Some(path_str) = &intents.path {
        rows.push(ResultRow {
            title: format!("Open {path_str}"),
            subtitle: path_str.clone(),
            action_hint: "Open",
            is_running: false,
            monospace: false,
            is_danger: false,
            kind: RowKind::Path(PathBuf::from(path_str)),
        });
    }
    if let Some(UrlIntent::Explicit(url)) = &intents.url {
        rows.push(ResultRow {
            title: url.clone(),
            subtitle: "Open URL in default browser".to_owned(),
            action_hint: "Open",
            is_running: false,
            monospace: false,
            is_danger: false,
            kind: RowKind::Url(url.clone()),
        });
    }
}

fn web_fallback_row(engine: &Engine, query: &str) -> ResultRow {
    ResultRow {
        title: format!("No local match. Enter searches {}.", engine.label),
        subtitle: query.to_owned(),
        action_hint: "Search",
        is_running: false,
        monospace: false,
        is_danger: false,
        kind: RowKind::WebFallback {
            url: build_engine_url(engine, query),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bull_core::item::{Target, item_id};
    use bull_core::normalize::fold_tr;
    use bull_core::query::classify;

    #[test]
    fn test_results_merge_order() {
        let cfg = Config::default();
        let intents = classify("notes.md", true, "/sd", &|_| false);
        let file_item = Item {
            id: item_id(ItemKind::File, r"C:\notes.md"),
            kind: ItemKind::File,
            title: "notes.md".to_owned(),
            subtitle: r"C:\".to_owned(),
            search_text: fold_tr("notes.md"),
            title_folded: fold_tr("notes.md"),
            alias_folded: None,
            target: Target::File(PathBuf::from(r"C:\notes.md")),
        };
        let ranked = vec![RankedItem {
            item: file_item,
            final_score: 1.0,
            match_indices: vec![],
        }];
        let rows = merge_results(&intents, &ranked, &|_| None, &cfg, None);
        assert_eq!(rows.len(), 2);
        // Local file MUST appear before bare-domain URL!
        assert!(matches!(rows[0].kind, RowKind::Catalog { .. }));
        assert!(matches!(rows[1].kind, RowKind::Url(_)));
    }
}
