use crate::frecency::FrecencyStore;
use crate::item::{Item, ItemKind};

/// Source priority weights derived from config (`priority / 100.0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceWeights {
    /// Weight for Windows apps (default `1.0` from priority `100`).
    pub apps: f64,
    /// Weight for indexed files and folders (default `0.7` from priority `70`).
    pub files: f64,
}

impl Default for SourceWeights {
    fn default() -> Self {
        Self {
            apps: 1.0,
            files: 0.7,
        }
    }
}

impl SourceWeights {
    /// Constructs weights from integer priorities (0..=1000).
    #[must_use]
    pub fn from_priorities(apps: u32, files: u32) -> Self {
        Self {
            apps: f64::from(apps) / 100.0,
            files: f64::from(files) / 100.0,
        }
    }

    /// Returns the configured weight for `kind`.
    #[must_use]
    pub const fn for_kind(self, kind: ItemKind) -> f64 {
        match kind {
            ItemKind::App | ItemKind::Command => self.apps,
            ItemKind::File | ItemKind::Folder => self.files,
        }
    }
}

/// Raw match candidate emitted by `Catalog::snapshot`.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// Matched catalog item.
    pub item: Item,
    /// Raw `nucleo` fuzzy score.
    pub fuzzy_score: u32,
    /// Character indices in `item.search_text` that matched the query.
    pub match_indices: Vec<u32>,
}

/// Ranked candidate ready for display.
#[derive(Debug, Clone)]
pub struct RankedItem {
    /// Catalog item.
    pub item: Item,
    /// Final combined ranking score.
    pub final_score: f64,
    /// Character indices that matched the query.
    pub match_indices: Vec<u32>,
}

/// Ranks `candidates` according to `SPEC.md` §4:
///
/// `final = fuzzy_norm * source_weight + 0.35 * frecency_norm + 0.25 * exact + 0.10 * prefix`
///
/// Ties break deterministically by shorter title, then alphabetical order.
#[must_use]
pub fn rank(
    candidates: &[Candidate],
    query_folded: &str,
    now: i64,
    frecency: &FrecencyStore,
    weights: &SourceWeights,
) -> Vec<RankedItem> {
    if candidates.is_empty() {
        return Vec::new();
    }

    let best_fuzzy = candidates
        .iter()
        .map(|c| c.fuzzy_score)
        .max()
        .unwrap_or(1)
        .max(1);

    let frec_scores: Vec<f64> = candidates
        .iter()
        .map(|c| frecency.score(c.item.id, now))
        .collect();
    let max_frec = frec_scores.iter().copied().fold(0.0_f64, f64::max);
    let frec_denom = (1.0 + max_frec).ln();

    let mut ranked: Vec<RankedItem> = candidates
        .iter()
        .zip(frec_scores)
        .map(|(c, frec)| {
            let fuzzy_norm = f64::from(c.fuzzy_score) / f64::from(best_fuzzy);
            let source_weight = weights.for_kind(c.item.kind);
            let frec_norm = if frec_denom > 0.0 {
                (1.0 + frec).ln() / frec_denom
            } else {
                0.0
            };

            let exact = !query_folded.is_empty()
                && (c.item.title_folded == query_folded
                    || c.item.alias_folded.as_deref() == Some(query_folded));
            let prefix = !query_folded.is_empty()
                && (c.item.title_folded.starts_with(query_folded)
                    || c.item
                        .alias_folded
                        .as_deref()
                        .is_some_and(|a| a.starts_with(query_folded)));

            let final_score = fuzzy_norm * source_weight
                + 0.35 * frec_norm
                + if exact { 0.25 } else { 0.0 }
                + if prefix { 0.10 } else { 0.0 };

            RankedItem {
                item: c.item.clone(),
                final_score,
                match_indices: c.match_indices.clone(),
            }
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.final_score
            .total_cmp(&a.final_score)
            .then_with(|| a.item.title.len().cmp(&b.item.title.len()))
            .then_with(|| a.item.title_folded.cmp(&b.item.title_folded))
    });

    ranked
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::item::{Target, item_id};

    fn make_item(kind: ItemKind, title: &str) -> Item {
        let folded = title.to_ascii_lowercase();
        Item {
            id: item_id(kind, title),
            kind,
            title: title.to_owned(),
            subtitle: String::new(),
            search_text: folded.clone(),
            title_folded: folded,
            alias_folded: None,
            target: Target::File(PathBuf::from(title)),
        }
    }

    #[test]
    fn test_rank_tie_breaks_shorter_then_alpha() {
        let c1 = Candidate {
            item: make_item(ItemKind::File, "beta_long"),
            fuzzy_score: 100,
            match_indices: vec![],
        };
        let c2 = Candidate {
            item: make_item(ItemKind::File, "beta"),
            fuzzy_score: 100,
            match_indices: vec![],
        };
        let c3 = Candidate {
            item: make_item(ItemKind::File, "alfa"),
            fuzzy_score: 100,
            match_indices: vec![],
        };
        let res = rank(
            &[c1, c2, c3],
            "x",
            1_700_000_000,
            &FrecencyStore::new(),
            &SourceWeights::default(),
        );
        assert_eq!(res[0].item.title, "alfa");
        assert_eq!(res[1].item.title, "beta");
        assert_eq!(res[2].item.title, "beta_long");
    }

    #[test]
    fn test_rank_respects_source_priority_and_exact_bonus() {
        let app = Candidate {
            item: make_item(ItemKind::App, "code"),
            fuzzy_score: 100,
            match_indices: vec![],
        };
        let file = Candidate {
            item: make_item(ItemKind::File, "code_notes.md"),
            fuzzy_score: 100,
            match_indices: vec![],
        };
        let res = rank(
            &[file, app],
            "code",
            1_700_000_000,
            &FrecencyStore::new(),
            &SourceWeights::default(),
        );
        assert_eq!(res[0].item.title, "code");
        assert!(res[0].final_score > res[1].final_score);
    }
}
