use std::path::{Path, PathBuf};

use bull_core::item::{InternalCommand, ItemId, Target};
use bull_core::shutdown::ShutdownIntent;

use crate::results::{ResultRow, RowKind};

/// Keyboard modifier chord applied to an action (`SPEC.md` §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionChord {
    /// `Enter` — primary action (switch if running, else open/copy).
    Primary,
    /// `Shift+Enter` — force new instance for apps (skip switching).
    NewInstance,
    /// `Ctrl+Shift+Enter` — run app/file as administrator (`runas`).
    RunAsAdmin,
    /// `Ctrl+O` — reveal path in Explorer.
    RevealInExplorer,
    /// `Ctrl+Shift+C` — copy full path or result to clipboard.
    CopyPath,
    /// Inline button — copy UTF-8 text file content to clipboard.
    CopyContent,
}

/// Returns `true` if `path` has a recognized plain-text / code / config file extension.
#[must_use]
pub fn is_text_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "md" | "txt"
            | "json"
            | "toml"
            | "yaml"
            | "yml"
            | "csv"
            | "log"
            | "ini"
            | "env"
            | "xml"
            | "html"
            | "css"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "py"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "ps1"
            | "sh"
            | "bat"
    )
}

/// Concrete side effect resolved from a `ResultRow` + `ActionChord`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedAction {
    /// Switch to an already-running window.
    SwitchWindow { item_id: ItemId, hwnd: isize },
    /// Launch a target via `ShellExecuteW`.
    LaunchTarget {
        item_id: Option<ItemId>,
        target: Target,
        as_admin: bool,
    },
    /// Open an `http://` or `https://` URL in the default browser.
    OpenUrl(String),
    /// Reveal a filesystem path in Explorer.
    RevealPath(PathBuf),
    /// Copy text to the system clipboard.
    CopyText(String),
    /// Read a UTF-8 text file (up to 2 MB) and copy its contents to the clipboard.
    CopyFileContent(PathBuf),
    /// Execute a built-in `BULL:` internal command.
    Internal(InternalCommand),
    /// Execute a validated Windows shutdown timer command.
    Shutdown(ShutdownIntent),
    /// Open `config.toml` (when clicking a config error banner).
    OpenConfig,
    /// No-op for unsupported row/chord combination.
    None,
}

/// Pure router mapping `(row, chord)` to `ResolvedAction` for testability (`Review Focus #4`).
#[must_use]
pub fn resolve_action(row: &ResultRow, chord: ActionChord) -> ResolvedAction {
    match &row.kind {
        RowKind::ConfigError => ResolvedAction::OpenConfig,
        RowKind::Shutdown(sd) => ResolvedAction::Shutdown(*sd),
        RowKind::Calc(calc) => ResolvedAction::CopyText(calc.formatted.clone()),
        RowKind::Path(path) => match chord {
            ActionChord::RevealInExplorer => ResolvedAction::RevealPath(path.clone()),
            ActionChord::CopyPath => ResolvedAction::CopyText(path.display().to_string()),
            ActionChord::CopyContent => ResolvedAction::CopyFileContent(path.clone()),
            ActionChord::RunAsAdmin => ResolvedAction::LaunchTarget {
                item_id: None,
                target: Target::File(path.clone()),
                as_admin: true,
            },
            ActionChord::Primary | ActionChord::NewInstance => ResolvedAction::LaunchTarget {
                item_id: None,
                target: Target::File(path.clone()),
                as_admin: false,
            },
        },
        RowKind::Url(url) | RowKind::WebFallback { url, .. } => match chord {
            ActionChord::CopyPath => ResolvedAction::CopyText(url.clone()),
            _ => ResolvedAction::OpenUrl(url.clone()),
        },
        RowKind::Catalog { item, running_hwnd } => match &item.target {
            Target::Command(cmd) => ResolvedAction::Internal(*cmd),
            Target::App { exe_path, .. } => match chord {
                ActionChord::Primary => {
                    if let Some(hwnd) = *running_hwnd {
                        ResolvedAction::SwitchWindow {
                            item_id: item.id,
                            hwnd,
                        }
                    } else {
                        ResolvedAction::LaunchTarget {
                            item_id: Some(item.id),
                            target: item.target.clone(),
                            as_admin: false,
                        }
                    }
                }
                ActionChord::NewInstance => ResolvedAction::LaunchTarget {
                    item_id: Some(item.id),
                    target: item.target.clone(),
                    as_admin: false,
                },
                ActionChord::RunAsAdmin => ResolvedAction::LaunchTarget {
                    item_id: Some(item.id),
                    target: item.target.clone(),
                    as_admin: true,
                },
                ActionChord::RevealInExplorer => {
                    exe_path.as_ref().map_or(ResolvedAction::None, |p| {
                        ResolvedAction::RevealPath(p.clone())
                    })
                }
                ActionChord::CopyPath => exe_path
                    .as_ref()
                    .map_or(ResolvedAction::CopyText(item.title.clone()), |p| {
                        ResolvedAction::CopyText(p.display().to_string())
                    }),
                ActionChord::CopyContent => ResolvedAction::None,
            },
            Target::File(path) | Target::Folder(path) => match chord {
                ActionChord::RevealInExplorer => ResolvedAction::RevealPath(path.clone()),
                ActionChord::CopyPath => ResolvedAction::CopyText(path.display().to_string()),
                ActionChord::CopyContent => ResolvedAction::CopyFileContent(path.clone()),
                ActionChord::RunAsAdmin => ResolvedAction::LaunchTarget {
                    item_id: Some(item.id),
                    target: item.target.clone(),
                    as_admin: true,
                },
                ActionChord::Primary | ActionChord::NewInstance => ResolvedAction::LaunchTarget {
                    item_id: Some(item.id),
                    target: item.target.clone(),
                    as_admin: false,
                },
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bull_core::item::{Item, ItemKind, item_id};

    #[test]
    fn test_action_routing_keys() {
        let exe = PathBuf::from(r"C:\Program Files\App\app.exe");
        let item = Item {
            id: item_id(ItemKind::App, "app"),
            kind: ItemKind::App,
            title: "App".to_owned(),
            subtitle: "app.exe".to_owned(),
            search_text: "app".to_owned(),
            title_folded: "app".to_owned(),
            alias_folded: None,
            target: Target::App {
                aumid: None,
                exe_path: Some(exe.clone()),
                parsing_name: "app".to_owned(),
            },
        };
        let row = ResultRow {
            title: "App".to_owned(),
            subtitle: "app.exe".to_owned(),
            action_hint: "Switch",
            is_running: true,
            monospace: false,
            is_danger: false,
            kind: RowKind::Catalog {
                item,
                running_hwnd: Some(42),
            },
        };

        assert!(matches!(
            resolve_action(&row, ActionChord::Primary),
            ResolvedAction::SwitchWindow { hwnd: 42, .. }
        ));
        assert!(matches!(
            resolve_action(&row, ActionChord::NewInstance),
            ResolvedAction::LaunchTarget {
                as_admin: false,
                ..
            }
        ));
        assert!(matches!(
            resolve_action(&row, ActionChord::RunAsAdmin),
            ResolvedAction::LaunchTarget { as_admin: true, .. }
        ));
        assert_eq!(
            resolve_action(&row, ActionChord::RevealInExplorer),
            ResolvedAction::RevealPath(exe.clone())
        );
        assert_eq!(
            resolve_action(&row, ActionChord::CopyPath),
            ResolvedAction::CopyText(exe.display().to_string())
        );
    }
}
