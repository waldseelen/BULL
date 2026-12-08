use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use bull_core::catalog::CatalogInjector;
use bull_core::config::{FilesSourceConfig, matches_glob};
use bull_core::item::{ItemKind, item_id};
use notify::{EventKind, RecursiveMode};
use notify_debouncer_full::{DebouncedEvent, new_debouncer};

use crate::index::files::path_to_item;

/// Owns the debounced filesystem watcher for indexed roots and missing-root retry loop.
pub struct RootWatcher {
    _debouncer: Option<Box<dyn std::any::Any + Send>>,
    stop: Arc<AtomicBool>,
}

impl RootWatcher {
    /// Starts watching all existing configured roots with a 500 ms debounce.
    #[must_use]
    pub fn start(
        cfg: &FilesSourceConfig,
        injector: CatalogInjector,
        missing_roots: Vec<PathBuf>,
        on_root_appeared: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        if !cfg.enabled {
            return Self {
                _debouncer: None,
                stop,
            };
        }

        let roots: Vec<(PathBuf, String)> = cfg
            .roots
            .iter()
            .map(PathBuf::from)
            .filter(|p| p.exists())
            .map(|p| {
                let name = p.file_name().map_or_else(
                    || p.display().to_string(),
                    |s| s.to_string_lossy().into_owned(),
                );
                (p, name)
            })
            .collect();

        let excludes = cfg.exclude.clone();
        let include_folders = cfg.include_folders;
        let roots_for_cb = roots.clone();

        let debouncer = new_debouncer(
            Duration::from_millis(500),
            None,
            move |res: Result<Vec<DebouncedEvent>, Vec<notify::Error>>| {
                let Ok(events) = res else { return };
                for ev in events {
                    handle_event(&ev, &roots_for_cb, &excludes, include_folders, &injector);
                }
            },
        )
        .ok()
        .map(|mut d| {
            for (root, _) in &roots {
                if let Err(err) = d.watch(root, RecursiveMode::Recursive) {
                    tracing::warn!("failed to watch {}: {err}", root.display());
                }
            }
            Box::new(d) as Box<dyn std::any::Any + Send>
        });

        // 60 s retry loop for missing roots (e.g. unplugged USB drive `D:\MEPHISTO`).
        if !missing_roots.is_empty() {
            let stop_flag = Arc::clone(&stop);
            let _ = thread::Builder::new()
                .name("bull-missing-roots".to_owned())
                .spawn(move || {
                    while !stop_flag.load(Ordering::Relaxed) {
                        for _ in 0..60 {
                            if stop_flag.load(Ordering::Relaxed) {
                                return;
                            }
                            thread::sleep(Duration::from_secs(1));
                        }
                        if missing_roots.iter().any(|p| p.exists()) {
                            on_root_appeared();
                            return;
                        }
                    }
                });
        }

        Self {
            _debouncer: debouncer,
            stop,
        }
    }
}

impl Drop for RootWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn handle_event(
    ev: &DebouncedEvent,
    roots: &[(PathBuf, String)],
    excludes: &[String],
    include_folders: bool,
    injector: &CatalogInjector,
) {
    for path in &ev.paths {
        if let Some(name) = path.file_name().map(|s| s.to_string_lossy())
            && excludes.iter().any(|pat| matches_glob(pat, &name))
        {
            continue;
        }
        let Some((root_path, root_name)) = roots.iter().find(|(r, _)| path.starts_with(r)) else {
            continue;
        };

        let key = path.to_string_lossy();
        match ev.kind {
            EventKind::Remove(_) => {
                injector.remove(item_id(ItemKind::File, &key));
                injector.remove(item_id(ItemKind::Folder, &key));
            }
            EventKind::Create(_) | EventKind::Modify(_) => {
                if !path.exists() {
                    injector.remove(item_id(ItemKind::File, &key));
                    injector.remove(item_id(ItemKind::Folder, &key));
                    continue;
                }
                let is_dir = path.is_dir();
                if is_dir && !include_folders {
                    continue;
                }
                if let Some(item) = path_to_item(path, root_path, root_name, is_dir) {
                    injector.push(item);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use bull_core::catalog::Catalog;

    use super::*;

    #[test]
    fn test_watcher_adds_and_removes_file_incrementally() {
        let base = std::env::temp_dir().join(format!("bull_watch_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("mkdir");

        let mut catalog = Catalog::new(Arc::new(|| {}));
        let cfg = FilesSourceConfig {
            enabled: true,
            priority: 70,
            roots: vec![base.to_string_lossy().into_owned()],
            exclude: vec![],
            include_folders: false,
            respect_gitignore: false,
            max_depth: 3,
            max_entries: 100,
        };

        let _watcher = RootWatcher::start(&cfg, catalog.injector(), Vec::new(), || {});

        let file_path = base.join("live_added.txt");
        fs::write(&file_path, b"hello").expect("create file");

        let mut found = false;
        catalog.set_query("live_added");
        for _ in 0..30 {
            thread::sleep(Duration::from_millis(100));
            catalog.tick(10);
            if !catalog.top_candidates(5).is_empty() {
                found = true;
                break;
            }
        }
        assert!(found, "watcher should add newly created file");

        fs::remove_file(&file_path).expect("remove file");
        let mut removed = false;
        for _ in 0..30 {
            thread::sleep(Duration::from_millis(100));
            catalog.tick(10);
            if catalog.top_candidates(5).is_empty() {
                removed = true;
                break;
            }
        }
        assert!(removed, "watcher should remove deleted file");

        let _ = fs::remove_dir_all(&base);
    }
}
