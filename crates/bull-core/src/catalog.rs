use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

use nucleo::pattern::{CaseMatching, Normalization};
use nucleo::{Config as NucleoConfig, Injector, Matcher, Nucleo, Utf32String};

use crate::item::{Item, ItemId};
use crate::normalize::fold_tr;
use crate::rank::Candidate;

/// Thread-safe handle for background indexers to push items into `Catalog`.
#[derive(Clone)]
pub struct CatalogInjector {
    inner: Injector<Item>,
    known: Arc<RwLock<HashMap<ItemId, Item>>>,
    tombstones: Arc<RwLock<HashSet<ItemId>>>,
}

impl CatalogInjector {
    /// Injects an `Item` into the catalog, deduplicating by `ItemId` and clearing any tombstone.
    pub fn push(&self, item: Item) {
        let id = item.id;
        if let Ok(mut tombs) = self.tombstones.write() {
            tombs.remove(&id);
        }
        if let Ok(mut map) = self.known.write() {
            if let std::collections::hash_map::Entry::Occupied(mut e) = map.entry(id) {
                e.insert(item);
                return;
            }
            map.insert(id, item.clone());
        }
        self.inner.push(item, |it, cols| {
            cols[0] = Utf32String::from(it.search_text.as_str());
        });
    }

    /// Marks an item as removed so it is excluded from subsequent snapshots.
    pub fn remove(&self, id: ItemId) {
        if let Ok(mut tombs) = self.tombstones.write() {
            tombs.insert(id);
        }
        if let Ok(mut map) = self.known.write() {
            map.remove(&id);
        }
    }
}

/// Wrapper over `nucleo::Nucleo<Item>` with Turkish folding and tombstone filtering.
pub struct Catalog {
    nucleo: Nucleo<Item>,
    matcher: Matcher,
    last_query: String,
    last_running: bool,
    known: Arc<RwLock<HashMap<ItemId, Item>>>,
    tombstones: Arc<RwLock<HashSet<ItemId>>>,
}

impl Catalog {
    /// Creates a new catalog with an optional callback invoked when background matching updates.
    #[must_use]
    pub fn new(notify: Arc<dyn Fn() + Send + Sync>) -> Self {
        let config = NucleoConfig::DEFAULT.match_paths();
        let nucleo = Nucleo::new(config.clone(), notify, None, 1);
        let matcher = Matcher::new(config);
        Self {
            nucleo,
            matcher,
            last_query: String::new(),
            last_running: false,
            known: Arc::new(RwLock::new(HashMap::new())),
            tombstones: Arc::new(RwLock::new(HashSet::new())),
        }
    }

    /// Returns a cloneable injector for background threads.
    #[must_use]
    pub fn injector(&self) -> CatalogInjector {
        CatalogInjector {
            inner: self.nucleo.injector(),
            known: Arc::clone(&self.known),
            tombstones: Arc::clone(&self.tombstones),
        }
    }

    /// Clears all items and resets the catalog for a full reindex.
    pub fn clear(&mut self) {
        self.nucleo.restart(true);
        if let Ok(mut map) = self.known.write() {
            map.clear();
        }
        if let Ok(mut tombs) = self.tombstones.write() {
            tombs.clear();
        }
        self.last_query.clear();
    }

    /// Marks an `ItemId` as removed (e.g., stale file deleted on disk).
    pub fn remove(&self, id: ItemId) {
        if let Ok(mut tombs) = self.tombstones.write() {
            tombs.insert(id);
        }
        if let Ok(mut map) = self.known.write() {
            map.remove(&id);
        }
    }

    /// Looks up a known item by `ItemId` (used for the `RECENT` view on empty query).
    #[must_use]
    pub fn get(&self, id: ItemId) -> Option<Item> {
        self.known.read().ok().and_then(|map| map.get(&id).cloned())
    }

    /// Updates the active query (folded via `fold_tr`).
    pub fn set_query(&mut self, query: &str) {
        let folded = fold_tr(query.trim());
        if folded == self.last_query {
            return;
        }
        let append = folded.starts_with(&self.last_query);
        self.nucleo.pattern.reparse(
            0,
            &folded,
            CaseMatching::Ignore,
            Normalization::Smart,
            append,
        );
        self.last_query = folded;
    }

    /// Advances `nucleo` workers for up to `timeout_ms`. Returns true if the snapshot changed.
    pub fn tick(&mut self, timeout_ms: u64) -> bool {
        let status = self.nucleo.tick(timeout_ms);
        self.last_running = status.running;
        status.changed
    }

    /// Returns true while `nucleo` worker threads are still computing matches.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.last_running
    }

    /// Total number of currently matched items in the snapshot.
    #[must_use]
    pub fn matched_count(&self) -> u32 {
        self.nucleo.snapshot().matched_item_count()
    }

    /// Collects up to `limit` top candidates with fuzzy scores and matched character indices.
    pub fn top_candidates(&mut self, limit: u32) -> Vec<Candidate> {
        let snapshot = self.nucleo.snapshot();
        let total = snapshot.matched_item_count();
        let count = total.min(limit);
        let pattern = snapshot.pattern().column_pattern(0);

        let tombs = self.tombstones.read().ok();
        let mut out = Vec::with_capacity(usize::try_from(count).unwrap_or(0));
        let mut indices = Vec::new();

        for item in snapshot.matched_items(0..count) {
            let data = item.data;
            if tombs.as_ref().is_some_and(|t| t.contains(&data.id)) {
                continue;
            }
            indices.clear();
            let score = pattern
                .indices(
                    item.matcher_columns[0].slice(..),
                    &mut self.matcher,
                    &mut indices,
                )
                .unwrap_or(1);
            out.push(Candidate {
                item: data.clone(),
                fuzzy_score: score,
                match_indices: indices.clone(),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::item::{ItemKind, Target, item_id};

    #[test]
    fn test_catalog_turkish_folding_matches_mt2_cikmislar() {
        let mut catalog = Catalog::new(Arc::new(|| {}));
        let inj = catalog.injector();

        let rel = "MEPHISTO/5_EEE/EEE 247/MT2_Cikmislar.md";
        let title = "MT2_Cikmislar.md";
        inj.push(Item {
            id: item_id(ItemKind::File, rel),
            kind: ItemKind::File,
            title: title.to_owned(),
            subtitle: rel.to_owned(),
            search_text: fold_tr(rel),
            title_folded: fold_tr(title),
            alias_folded: None,
            target: Target::File(PathBuf::from(rel)),
        });

        let tr_title = "Buğra Çıkmış İstanbul.txt";
        inj.push(Item {
            id: item_id(ItemKind::File, tr_title),
            kind: ItemKind::File,
            title: tr_title.to_owned(),
            subtitle: tr_title.to_owned(),
            search_text: fold_tr(tr_title),
            title_folded: fold_tr(tr_title),
            alias_folded: None,
            target: Target::File(PathBuf::from(tr_title)),
        });

        catalog.set_query("247 cikmis");
        for _ in 0..20 {
            catalog.tick(10);
            if !catalog.is_running() && catalog.matched_count() > 0 {
                break;
            }
        }
        let hits = catalog.top_candidates(10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].item.title, "MT2_Cikmislar.md");
        let max_chars = u32::try_from(hits[0].item.search_text.chars().count()).unwrap_or(0);
        assert!(hits[0].match_indices.iter().all(|&idx| idx < max_chars));

        catalog.set_query("bugra istanbul");
        for _ in 0..20 {
            catalog.tick(10);
            if !catalog.is_running() && catalog.matched_count() > 0 {
                break;
            }
        }
        let hits2 = catalog.top_candidates(10);
        assert_eq!(hits2.len(), 1);
        assert_eq!(hits2[0].item.title, tr_title);
    }
}
