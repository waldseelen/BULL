use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bull_core::catalog::CatalogInjector;
use bull_core::config::{FilesSourceConfig, matches_glob};
use bull_core::item::{Item, ItemKind, Target, item_id};
use bull_core::normalize::fold_tr;
use ignore::{WalkBuilder, WalkState};

/// Outcome of walking all configured file roots.
#[derive(Debug, Clone, Default)]
pub struct WalkSummary {
    /// Total indexed files and folders.
    pub indexed: usize,
    /// True if walking stopped early because `max_entries` was reached.
    pub capped: bool,
    /// Configured roots that did not exist at walk time (skipped silently).
    pub missing_roots: Vec<PathBuf>,
}

/// Walks all configured roots in parallel using `ignore::WalkParallel`, pushing items into `injector`.
#[must_use]
pub fn walk_roots(
    cfg: &FilesSourceConfig,
    injector: &CatalogInjector,
    cancel: &Arc<AtomicBool>,
) -> WalkSummary {
    if !cfg.enabled {
        return WalkSummary::default();
    }

    let counter = Arc::new(AtomicUsize::new(0));
    let capped = Arc::new(AtomicBool::new(false));
    let mut missing_roots = Vec::new();

    for root_str in &cfg.roots {
        if cancel.load(Ordering::Relaxed) || capped.load(Ordering::Relaxed) {
            break;
        }
        let root_path = PathBuf::from(root_str);
        if !root_path.exists() {
            tracing::info!("skipping missing root: {}", root_path.display());
            missing_roots.push(root_path);
            continue;
        }

        let root_name = root_path
            .file_name()
            .map_or_else(|| root_str.clone(), |s| s.to_string_lossy().into_owned());

        let mut builder = WalkBuilder::new(&root_path);
        builder
            .hidden(true)
            .git_ignore(cfg.respect_gitignore)
            .git_global(cfg.respect_gitignore)
            .git_exclude(cfg.respect_gitignore)
            .ignore(cfg.respect_gitignore)
            .max_depth(Some(cfg.max_depth));

        let excludes = Arc::new(cfg.exclude.clone());
        let include_folders = cfg.include_folders;
        let max_entries = cfg.max_entries;

        builder.build_parallel().run(|| {
            let inj = injector.clone();
            let cancel = Arc::clone(cancel);
            let counter = Arc::clone(&counter);
            let capped = Arc::clone(&capped);
            let excludes = Arc::clone(&excludes);
            let root_path = root_path.clone();
            let root_name = root_name.clone();

            Box::new(move |entry_res| {
                if cancel.load(Ordering::Relaxed) || capped.load(Ordering::Relaxed) {
                    return WalkState::Quit;
                }
                let Ok(entry) = entry_res else {
                    return WalkState::Continue;
                };
                if entry.depth() == 0 {
                    return WalkState::Continue;
                }

                let path = entry.path();
                let name = path
                    .file_name()
                    .map_or_default(|s| s.to_string_lossy().into_owned());

                if excludes.iter().any(|pat| matches_glob(pat, &name)) {
                    return WalkState::Skip;
                }

                let is_dir = entry.file_type().is_some_and(|ft| ft.is_dir());
                if is_dir && !include_folders {
                    return WalkState::Continue;
                }

                let prev = counter.fetch_add(1, Ordering::Relaxed);
                if prev >= max_entries {
                    capped.store(true, Ordering::Relaxed);
                    return WalkState::Quit;
                }

                if let Some(item) = path_to_item(path, &root_path, &root_name, is_dir) {
                    inj.push(item);
                }

                WalkState::Continue
            })
        });
    }

    WalkSummary {
        indexed: counter.load(Ordering::Relaxed).min(cfg.max_entries),
        capped: capped.load(Ordering::Relaxed),
        missing_roots,
    }
}

/// Converts a single file or directory path into a catalog `Item`.
#[must_use]
pub fn path_to_item(path: &Path, root_path: &Path, root_name: &str, is_dir: bool) -> Option<Item> {
    let title = path.file_name()?.to_string_lossy().into_owned();
    let rel = path.strip_prefix(root_path).unwrap_or(path);
    let rel_display = format!("{}/{}", root_name, rel.to_string_lossy().replace('\\', "/"));
    let kind = if is_dir {
        ItemKind::Folder
    } else {
        ItemKind::File
    };
    let target = if is_dir {
        Target::Folder(path.to_path_buf())
    } else {
        Target::File(path.to_path_buf())
    };
    let key = path.to_string_lossy();
    let title_folded = fold_tr(&title);

    Some(Item {
        id: item_id(kind, &key),
        kind,
        title,
        subtitle: path
            .parent()
            .map_or_else(String::new, |p| p.display().to_string()),
        search_text: fold_tr(&rel_display),
        title_folded,
        alias_folded: None,
        target,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use bull_core::catalog::Catalog;

    use super::*;

    #[test]
    fn test_walker_respects_excludes_max_depth_and_max_entries_cap() {
        let base = std::env::temp_dir().join(format!("bull_walk_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("node_modules")).expect("mkdir");
        fs::create_dir_all(base.join("src")).expect("mkdir");
        fs::write(base.join("node_modules").join("ignored.js"), b"x").expect("write");
        fs::write(base.join("src").join("a.rs"), b"a").expect("write");
        fs::write(base.join("src").join("b.rs"), b"b").expect("write");
        fs::write(base.join("src").join("c.rs"), b"c").expect("write");

        let catalog = Catalog::new(Arc::new(|| {}));
        let cfg = FilesSourceConfig {
            enabled: true,
            priority: 70,
            roots: vec![base.to_string_lossy().into_owned()],
            exclude: vec!["node_modules".to_owned()],
            include_folders: false,
            respect_gitignore: false,
            max_depth: 5,
            max_entries: 2,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let summary = walk_roots(&cfg, &catalog.injector(), &cancel);
        assert!(summary.capped);
        assert_eq!(summary.indexed, 2);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_walker_skips_missing_root_without_failing_valid_roots() {
        let base = std::env::temp_dir().join(format!("bull_walk_miss_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("mkdir");
        fs::write(base.join("ok.txt"), b"ok").expect("write");

        let catalog = Catalog::new(Arc::new(|| {}));
        let cfg = FilesSourceConfig {
            enabled: true,
            priority: 70,
            roots: vec![
                r"Z:\BULL_NON_EXISTENT_USB_ROOT_999".to_owned(),
                base.to_string_lossy().into_owned(),
            ],
            exclude: vec![],
            include_folders: false,
            respect_gitignore: false,
            max_depth: 3,
            max_entries: 100,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let summary = walk_roots(&cfg, &catalog.injector(), &cancel);
        assert_eq!(summary.missing_roots.len(), 1);
        assert_eq!(summary.indexed, 1);

        let _ = fs::remove_dir_all(&base);
    }
}
