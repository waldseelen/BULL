use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::item::ItemId;

/// 7-day half-life decay constant: `ln(2) / (7 * 86400)`.
const DECAY_LAMBDA: f64 = std::f64::consts::LN_2 / (7.0 * 86_400.0);
const PRUNE_THRESHOLD: f64 = 0.01;

/// Per-item frecency record persisted in `history.json`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FrecencyEntry {
    /// Accumulated decayed launch score.
    pub score: f64,
    /// Last launch timestamp in Unix seconds.
    pub last_used: i64,
    /// Total launch count.
    pub count: u32,
}

/// In-memory frecency store with injectable `now: i64` timestamps.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FrecencyStore {
    /// Map of `ItemId` -> frecency record.
    pub entries: HashMap<ItemId, FrecencyEntry>,
}

impl FrecencyStore {
    /// Creates an empty frecency store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a launch of `id` at `now` (Unix seconds).
    pub fn record(&mut self, id: ItemId, now: i64) {
        let entry = self.entries.entry(id).or_insert(FrecencyEntry {
            score: 0.0,
            last_used: now,
            count: 0,
        });
        let decayed = decay(entry.score, now.saturating_sub(entry.last_used));
        entry.score = decayed + 1.0;
        entry.last_used = now;
        entry.count = entry.count.saturating_add(1);
    }

    /// Computes the decayed frecency score of `id` at `now`.
    #[must_use]
    pub fn score(&self, id: ItemId, now: i64) -> f64 {
        self.entries
            .get(&id)
            .map_or(0.0, |e| decay(e.score, now.saturating_sub(e.last_used)))
    }

    /// Drops entries whose decayed score at `now` is below `0.01`.
    pub fn prune(&mut self, now: i64) {
        self.entries
            .retain(|_, e| decay(e.score, now.saturating_sub(e.last_used)) >= PRUNE_THRESHOLD);
    }

    /// Returns up to `limit` item IDs ordered by highest decayed frecency at `now`.
    #[must_use]
    pub fn top_ids(&self, now: i64, limit: usize) -> Vec<ItemId> {
        let mut scored: Vec<(ItemId, f64)> = self
            .entries
            .iter()
            .map(|(id, e)| (*id, decay(e.score, now.saturating_sub(e.last_used))))
            .filter(|(_, s)| *s >= PRUNE_THRESHOLD)
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored.into_iter().take(limit).map(|(id, _)| id).collect()
    }
}

fn decay(score: f64, dt_secs: i64) -> f64 {
    if dt_secs <= 0 {
        return score;
    }
    // Clamp to u32::MAX (~136 years) so f64::from is lossless; decay is effectively 0 well before then.
    let dt = f64::from(u32::try_from(dt_secs).unwrap_or(u32::MAX));
    score * (-DECAY_LAMBDA * dt).exp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{ItemKind, item_id};

    #[test]
    fn test_frecency_half_life_seven_days() {
        let mut store = FrecencyStore::new();
        let id = item_id(ItemKind::App, "vscode");
        let t0 = 1_700_000_000;
        store.record(id, t0);
        assert!((store.score(id, t0) - 1.0).abs() < 1e-9);

        let t_week = t0 + 7 * 86_400;
        assert!((store.score(id, t_week) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_prune_drops_below_0_01() {
        let mut store = FrecencyStore::new();
        let id = item_id(ItemKind::File, "old.txt");
        let t0 = 1_700_000_000;
        store.record(id, t0);
        // 7 half-lives -> 2^-7 = 0.0078125 < 0.01
        store.prune(t0 + 49 * 86_400);
        assert!(store.entries.is_empty());
    }
}
