pub mod apps;
pub mod files;
pub mod watch;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Instant;

use bull_core::catalog::CatalogInjector;
use bull_core::config::Config;
use bull_core::item::{InternalCommand, Item, ItemKind, Target, item_id};
use bull_core::normalize::fold_tr;

use self::apps::apps_to_items;
use self::files::walk_roots;
use self::watch::RootWatcher;

/// Status updates emitted by background indexing threads.
#[derive(Debug, Clone)]
pub enum IndexEvent {
    /// Apps indexing finished.
    AppsReady,
    /// Files indexing finished.
    FilesReady { count: usize, capped: bool },
    /// A previously missing root reappeared on disk; app should trigger reindex.
    RootReappeared,
}

/// Manages background app/file indexing threads and live filesystem watchers.
pub struct IndexManager {
    cancel: Arc<AtomicBool>,
    _watcher: Option<RootWatcher>,
    /// Channel receiving completion/reappear events.
    pub rx: Receiver<IndexEvent>,
}

impl IndexManager {
    /// Spawns background indexing for internal commands, apps (first), and files (second).
    #[must_use]
    pub fn start(
        cfg: &Config,
        injector: CatalogInjector,
        repaint: &Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();

        // Inject the 3 built-in internal commands immediately.
        for cmd in internal_command_items() {
            injector.push(cmd);
        }

        // 1. Enumerate Windows apps first (300 ms budget).
        if cfg.sources.apps.enabled {
            let apps_cfg = cfg.sources.apps.clone();
            let inj = injector.clone();
            let tx_apps = tx.clone();
            let repaint_apps = Arc::clone(repaint);
            let _ = thread::Builder::new()
                .name("bull-index-apps".to_owned())
                .spawn(move || {
                    let span = tracing::info_span!("apps_indexed");
                    let _enter = span.enter();
                    let t0 = Instant::now();
                    match bull_win::apps::enumerate_apps() {
                        Ok(entries) => {
                            let items = apps_to_items(entries, &apps_cfg);
                            let count = items.len();
                            for item in items {
                                inj.push(item);
                            }
                            let elapsed_ms = t0.elapsed().as_millis();
                            tracing::info!(count, elapsed_ms, "apps_indexed complete");
                            let _ = tx_apps.send(IndexEvent::AppsReady);
                            repaint_apps();
                        }
                        Err(err) => {
                            tracing::error!("enumerate_apps failed: {err}");
                        }
                    }
                });
        }

        // 2. Walk configured file roots in parallel, then start watcher.
        let watcher = if cfg.sources.files.enabled {
            let files_cfg = cfg.sources.files.clone();
            let inj = injector.clone();
            let cancel_files = Arc::clone(&cancel);
            let tx_files = tx.clone();
            let repaint_files = Arc::clone(repaint);
            let missing_initial: Vec<_> = files_cfg
                .roots
                .iter()
                .map(std::path::PathBuf::from)
                .filter(|p| !p.exists())
                .collect();

            let _ = thread::Builder::new()
                .name("bull-index-files".to_owned())
                .spawn(move || {
                    let span = tracing::info_span!("files_indexed");
                    let _enter = span.enter();
                    let t0 = Instant::now();
                    let summary = walk_roots(&files_cfg, &inj, &cancel_files);
                    let elapsed_ms = t0.elapsed().as_millis();
                    tracing::info!(
                        indexed = summary.indexed,
                        capped = summary.capped,
                        missing = summary.missing_roots.len(),
                        elapsed_ms,
                        "files_indexed complete"
                    );
                    let _ = tx_files.send(IndexEvent::FilesReady {
                        count: summary.indexed,
                        capped: summary.capped,
                    });
                    repaint_files();
                });

            let tx_reappear = tx;
            Some(RootWatcher::start(
                &cfg.sources.files,
                injector,
                missing_initial,
                move || {
                    let _ = tx_reappear.send(IndexEvent::RootReappeared);
                },
            ))
        } else {
            None
        };

        Self {
            cancel,
            _watcher: watcher,
            rx,
        }
    }
}

impl Drop for IndexManager {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Returns the 3 fixed internal `BULL:` commands (`SPEC.md` §3.6).
#[must_use]
pub fn internal_command_items() -> Vec<Item> {
    let specs = [
        (
            "BULL: Settings",
            "Open config.toml in default editor",
            InternalCommand::Settings,
        ),
        (
            "BULL: Reindex",
            "Rebuild app and file index",
            InternalCommand::Reindex,
        ),
        ("BULL: Quit", "Exit BULL cleanly", InternalCommand::Quit),
    ];

    specs
        .into_iter()
        .map(|(title, subtitle, cmd)| {
            let folded = fold_tr(title);
            Item {
                id: item_id(ItemKind::Command, title),
                kind: ItemKind::Command,
                title: title.to_owned(),
                subtitle: subtitle.to_owned(),
                search_text: folded.clone(),
                title_folded: folded,
                alias_folded: None,
                target: Target::Command(cmd),
            }
        })
        .collect()
}
