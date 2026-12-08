use std::fs;
use std::path::{Path, PathBuf};

use bull_core::error::CoreError;
use bull_core::frecency::FrecencyStore;

/// Default path for `%LOCALAPPDATA%\BULL\history.json`.
#[must_use]
pub fn default_history_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(|| PathBuf::from("."), PathBuf::from);
    base.join("BULL").join("history.json")
}

/// Loads `FrecencyStore` from `path`, falling back cleanly to an empty store if missing or corrupt.
#[must_use]
pub fn load_history(path: &Path) -> FrecencyStore {
    let Ok(bytes) = fs::read(path) else {
        return FrecencyStore::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|err| {
        tracing::warn!(
            "corrupt history.json at {}: {err}; resetting",
            path.display()
        );
        FrecencyStore::new()
    })
}

/// Atomically persists `store` to `path` by writing to `<path>.tmp` and renaming.
///
/// # Errors
/// Returns `CoreError::Storage` if creating parent directories, serializing, writing, or renaming fails.
pub fn save_history_atomic(path: &Path, store: &FrecencyStore) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| CoreError::Storage {
            message: format!("failed to create dir {}", parent.display()),
            source: Some(Box::new(e)),
        })?;
    }

    let json = serde_json::to_vec_pretty(store).map_err(|e| CoreError::Storage {
        message: "failed to serialize history.json".to_owned(),
        source: Some(Box::new(e)),
    })?;

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| CoreError::Storage {
        message: format!("failed to write {}", tmp_path.display()),
        source: Some(Box::new(e)),
    })?;

    fs::rename(&tmp_path, path).map_err(|e| CoreError::Storage {
        message: format!(
            "failed to rename {} to {}",
            tmp_path.display(),
            path.display()
        ),
        source: Some(Box::new(e)),
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bull_core::item::{ItemKind, item_id};

    #[test]
    fn test_history_atomic_roundtrip() {
        let dir = std::env::temp_dir().join(format!("bull_hist_test_{}", std::process::id()));
        let path = dir.join("history.json");
        let _ = fs::remove_dir_all(&dir);

        let mut store = FrecencyStore::new();
        let id = item_id(ItemKind::App, "notepad");
        store.record(id, 1_700_000_000);
        save_history_atomic(&path, &store).expect("atomic save must succeed");

        let loaded = load_history(&path);
        assert!((loaded.score(id, 1_700_000_000) - 1.0).abs() < 1e-9);

        // Corrupt JSON falls back to empty without panic.
        fs::write(&path, b"{not valid json").expect("write corrupt");
        let fallback = load_history(&path);
        assert!(fallback.entries.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
