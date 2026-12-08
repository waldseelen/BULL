use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Stable 64-bit FNV-1a identifier for an indexed item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ItemId(pub u64);

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// Source category of an indexed item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemKind {
    /// Windows application from `shell:AppsFolder`.
    App,
    /// Regular file under an indexed root.
    File,
    /// Directory under an indexed root.
    Folder,
    /// Built-in internal command (`BULL: Settings`, `BULL: Reindex`, `BULL: Quit`).
    Command,
}

impl ItemKind {
    /// Stable prefix tag used in `item_id` hashing.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::File => "file",
            Self::Folder => "folder",
            Self::Command => "cmd",
        }
    }

    /// Human-readable label for UI and AccessKit announcements.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::App => "App",
            Self::File => "File",
            Self::Folder => "Folder",
            Self::Command => "Command",
        }
    }
}

/// Internal command identifiers (fixed set, never extensible).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InternalCommand {
    /// Open `%APPDATA%\BULL\config.toml` in the default editor.
    Settings,
    /// Trigger a full app and file reindex.
    Reindex,
    /// Toggle Windows system & BULL theme between Dark and Light mode (`/t`).
    ToggleTheme,
    /// Exit BULL cleanly.
    Quit,
}

/// Launchable target backing an `Item`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// Windows app from `shell:AppsFolder`.
    App {
        /// `AppUserModelID` when available (required for Store/UWP apps).
        aumid: Option<String>,
        /// Resolved executable or shortcut path when available.
        exe_path: Option<PathBuf>,
        /// Raw parsing name inside `shell:AppsFolder`.
        parsing_name: String,
    },
    /// File on disk.
    File(PathBuf),
    /// Folder on disk.
    Folder(PathBuf),
    /// Built-in internal command.
    Command(InternalCommand),
}

/// Indexed catalog entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Deterministic FNV-1a 64 identifier.
    pub id: ItemId,
    /// Source category.
    pub kind: ItemKind,
    /// Primary display title.
    pub title: String,
    /// Secondary display text (relative path, exe stem, or command description).
    pub subtitle: String,
    /// Folded text matched by `nucleo`.
    pub search_text: String,
    /// Folded title used for exact/prefix ranking bonuses.
    pub title_folded: String,
    /// Optional exe stem alias (folded), e.g., `"code"` for Visual Studio Code.
    pub alias_folded: Option<String>,
    /// Launch target.
    pub target: Target,
}

/// Computes a stable FNV-1a 64-bit `ItemId` from `kind` and case-folded `key`.
///
/// Format hashed: `<kind.tag()>:<lowercase(key)>`.
#[must_use]
pub fn item_id(kind: ItemKind, key: &str) -> ItemId {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;

    let mut hash = FNV_OFFSET_BASIS;
    for byte in kind.tag().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= u64::from(b':');
    hash = hash.wrapping_mul(FNV_PRIME);

    for ch in key.chars().flat_map(char::to_lowercase) {
        let mut buf = [0u8; 4];
        for byte in ch.encode_utf8(&mut buf).as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }

    ItemId(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_item_id_is_deterministic_and_case_insensitive() {
        let a = item_id(ItemKind::File, r"C:\Foo\Bar.exe");
        let b = item_id(ItemKind::File, r"c:\foo\bar.exe");
        assert_eq!(a, b);

        let as_app = item_id(ItemKind::App, r"C:\Foo\Bar.exe");
        assert_ne!(a, as_app);
    }
}
