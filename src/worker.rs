use super::*;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock, mpsc::*};
use std::time::Duration;
pub enum Reply {
    Apps(usize),
    Results(u64, Results, Vec<usize>),
    Icon(String, Vec<u8>),
    Index(String, bool),
    Config,
    Failed(String),
}
#[derive(Clone)]
pub struct Output(pub Sender<Reply>, pub usize);
impl Output {
    pub fn send(&self, r: Reply) {
        if self.0.send(r).is_ok() {
            unsafe {
                PostMessageW(self.1 as HWND, WAKE, 0, 0);
            }
        }
    }
}
type Db = Arc<RwLock<Catalog>>;
pub struct Workers {
    pub db: Db,
    pub requests: Sender<(u64, String, Arc<Config>, Arc<History>)>,
    pub refresh: Sender<Signal>,
    pub icons: Sender<String>,
    pub events: Receiver<Reply>,
}
impl Workers {
    pub fn new(w: HWND) -> Self {
        let (tx, events) = channel();
        let out = Output(tx, w as usize);
        let db = Db::default();
        let (requests, req) = channel::<(u64, String, Arc<Config>, Arc<History>)>();
        let cat = db.clone();
        let queue = out.clone();
        std::thread::spawn(move || {
            while let Ok(mut j) = req.recv() {
                while let Ok(new) = req.try_recv() {
                    j = new
                }
                let (id, q, c, h) = j;
                let result = cat.read().unwrap().search(&q, &c, &h, now());
                let running = apps::running(&result.rows);
                queue.send(Reply::Results(id, result, running));
            }
        });
        let (icons, rx) = channel::<String>();
        let queue = out.clone();
        std::thread::spawn(move || unsafe {
            CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
            while let Ok(target) = rx.recv() {
                let icon = apps::icon(&target).unwrap_or_default();
                queue.send(Reply::Icon(target, icon))
            }
            CoUninitialize()
        });
        let (refresh, reindex) = channel();
        let cat = db.clone();
        let notifier = refresh.clone();
        std::thread::spawn(move || index(cat, out, notifier, reindex));
        Self {
            db,
            requests,
            refresh,
            icons,
            events,
        }
    }
}
pub enum Signal {
    Refresh(Arc<Config>),
    File(notify::Result<notify::Event>),
}
fn watch(tx: Sender<Signal>) -> Option<RecommendedWatcher> {
    notify::recommended_watcher(move |e| {
        let _ = tx.send(Signal::File(e));
    })
    .ok()
}
fn roots(cfg: &Config) -> Vec<PathBuf> {
    if !cfg.sources.files.enabled {
        return vec![];
    }
    cfg.sources
        .files
        .roots
        .iter()
        .map(|s| PathBuf::from(expand(s)))
        .collect()
}
fn scan(root: &Path, base: &Path, c: &Config, limit: usize) -> (Vec<FileEntry>, usize) {
    let opts = &c.sources.files;
    let mut files = vec![];
    let mut failures = 0;
    if !base.exists() || limit == 0 {
        return (files, 0);
    }
    let depth = base
        .strip_prefix(root)
        .map_or(0, |p| p.components().count());
    let offset = root
        .parent()
        .map_or(0, |p| p.to_string_lossy().trim_end_matches('\\').len() + 1);
    let mut build = ignore::WalkBuilder::new(base);
    build
        .sort_by_file_name(|a, b| a.cmp(b))
        .standard_filters(false)
        .hidden(true)
        .git_ignore(opts.respect_gitignore)
        .require_git(false)
        .max_depth(Some(opts.max_depth.saturating_sub(depth)));
    let exclude = opts.exclude.clone();
    build.filter_entry(move |e| {
        use std::os::windows::fs::MetadataExt;
        let name = e.file_name().to_string_lossy();
        !name.starts_with('.')
            && !exclude.iter().any(|g| {
                if g.contains(['*', '?']) {
                    glob(g, &name)
                } else {
                    g.eq_ignore_ascii_case(&name)
                }
            })
            && e.metadata().is_ok_and(|m| m.file_attributes() & 0x402 == 0)
    });
    for entry in build.build() {
        let Ok(e) = entry else {
            failures += 1;
            continue;
        };
        if e.file_type().is_some_and(|t| t.is_symlink()) {
            continue;
        }
        let folder = e.file_type().is_some_and(|t| t.is_dir());
        if folder && !opts.include_folders && e.path() != root {
            continue;
        }
        let path = e.path().to_string_lossy().to_string();
        if path.len() >= offset {
            files.push(FileEntry::new(path, offset, folder))
        }
        if files.len() >= limit {
            break;
        }
    }
    (files, failures)
}
fn full(db: &Db, c: &Config, out: &Output) {
    use rayon::prelude::*;
    let roots = roots(c);
    let limit = c.sources.files.max_entries;
    let mut seen = std::collections::HashSet::new();
    let mut files = vec![];
    let mut errors = 0;
    let mut report = Vec::new();
    for (root, (list, n)) in roots.iter().zip(
        roots
            .par_iter()
            .map(|r| scan(r, r, c, limit))
            .collect::<Vec<_>>(),
    ) {
        report.push(format!(
            "{}: {}",
            if private(&root.to_string_lossy(), c) {
                "Private folder".to_owned()
            } else {
                root.display().to_string()
            },
            if root.is_dir() {
                list.len().to_string()
            } else {
                "Unavailable".into()
            }
        ));
        errors += n;
        for f in list {
            if files.len() >= limit {
                break;
            }
            if roots.len() == 1 || seen.insert(f.path.to_lowercase()) {
                files.push(f)
            }
        }
    }
    let count = files.len();
    db.write().unwrap().files = files;
    out.send(Reply::Index(
        format!("{count} entries · {errors} errors\n{}", report.join("\n")),
        count >= limit,
    ))
}
fn update(db: &Db, c: &Config, changed: &[PathBuf], out: &Output) {
    let roots = roots(c);
    let limit = c.sources.files.max_entries;
    if roots.len() != 1
        || changed.len() > 64
        || c.sources.files.respect_gitignore
        || db.read().unwrap().files.len() >= limit
    {
        full(db, c, out);
        return;
    }
    let root = &roots[0];
    let mut dirty = Vec::new();
    for p in changed {
        let Ok(rel) = p.strip_prefix(root) else {
            continue;
        };
        if rel.components().count() > c.sources.files.max_depth
            || rel.iter().any(|n| {
                let n = n.to_string_lossy();
                n.starts_with('.') || c.sources.files.exclude.iter().any(|g| glob(g, &n))
            })
        {
            continue;
        }
        if p == root {
            full(db, c, out);
            return;
        }
        if !dirty.iter().any(|a: &PathBuf| p.starts_with(a)) {
            dirty.retain(|a| !a.starts_with(p));
            dirty.push(p.clone())
        }
    }
    if dirty.is_empty() {
        return;
    }
    let mut add = Vec::new();
    for p in &dirty {
        add.extend(scan(root, p, c, limit.saturating_sub(add.len())).0)
    }
    let mut cat = db.write().unwrap();
    cat.files
        .retain(|f| !dirty.iter().any(|p| Path::new(&f.path).starts_with(p)));
    let room = limit.saturating_sub(cat.files.len());
    if add.len() >= room {
        drop(cat);
        full(db, c, out);
        return;
    }
    cat.files.extend(add.into_iter().take(room));
    let n = cat.files.len();
    drop(cat);
    out.send(Reply::Index(format!("{n} entries · 1 folder"), n >= limit))
}
fn index(db: Db, out: Output, tx: Sender<Signal>, events: Receiver<Signal>) {
    unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
    }
    let mut config = watch(tx.clone());
    let path = store::file("config.toml");
    if let Some(w) = &mut config {
        let _ = w.watch(path.parent().unwrap(), RecursiveMode::NonRecursive);
    }
    let mut cfg = loop {
        match events.recv() {
            Ok(Signal::Refresh(c)) => break c,
            Ok(_) => continue,
            Err(_) => return,
        }
    };
    'refresh: loop {
        match apps::discover(&cfg) {
            Ok(apps) => {
                let n = apps.len();
                db.write().unwrap().apps = apps;
                out.send(Reply::Apps(n))
            }
            Err(_) => out.send(Reply::Failed("Application discovery failed".into())),
        }
        let mut watcher = watch(tx.clone());
        let mut absent = vec![];
        for r in roots(&cfg) {
            if !r.is_dir() {
                absent.push(r);
                continue;
            }
            if !watcher
                .as_mut()
                .is_some_and(|w| w.watch(&r, RecursiveMode::Recursive).is_ok())
            {
                out.send(Reply::Failed("Unable to watch an indexed folder".into()))
            }
        }
        full(&db, &cfg, &out);
        loop {
            let received = if absent.is_empty() {
                events.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                events.recv_timeout(Duration::from_secs(60))
            };
            let first = match received {
                Ok(Signal::Refresh(c)) => {
                    cfg = c;
                    continue 'refresh;
                }
                Ok(Signal::File(e)) => e,
                Err(RecvTimeoutError::Timeout) => {
                    if absent.iter().any(|p| p.exists()) {
                        continue 'refresh;
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if first
                .as_ref()
                .is_ok_and(|e| matches!(e.kind, EventKind::Access(_)))
            {
                continue;
            }
            std::thread::sleep(Duration::from_millis(450));
            let mut dirty = vec![];
            let mut reload = false;
            let mut overflow = false;
            for signal in std::iter::once(Signal::File(first)).chain(events.try_iter()) {
                let event = match signal {
                    Signal::Refresh(c) => {
                        cfg = c;
                        continue 'refresh;
                    }
                    Signal::File(e) => e,
                };
                match event {
                    Ok(e) => {
                        if e.need_rescan() {
                            overflow = true
                        }
                        for p in e.paths {
                            if p == path {
                                reload = true
                            } else if p.parent() != path.parent() {
                                dirty.push(p)
                            }
                        }
                    }
                    Err(_) => overflow = true,
                }
            }
            if reload {
                out.send(Reply::Config)
            }
            if overflow {
                full(&db, &cfg, &out)
            } else if !dirty.is_empty() {
                update(&db, &cfg, &dirty, &out)
            }
        }
    }
}
