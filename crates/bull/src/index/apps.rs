use bull_core::config::{AppsSourceConfig, matches_glob};
use bull_core::item::{Item, ItemKind, Target, item_id};
use bull_core::normalize::fold_tr;
use bull_win::apps::AppEntry;

/// Converts enumerated `shell:AppsFolder` entries into `Item`s, applying exclude globs.
#[must_use]
pub fn apps_to_items(entries: Vec<AppEntry>, cfg: &AppsSourceConfig) -> Vec<Item> {
    let mut items = Vec::with_capacity(entries.len());

    for entry in entries {
        if cfg.exclude.iter().any(|pat| matches_glob(pat, &entry.name)) {
            continue;
        }

        let key = entry.aumid.as_deref().unwrap_or(&entry.parsing_name);
        let id = item_id(ItemKind::App, key);
        let title_folded = fold_tr(&entry.name);

        let alias_folded = entry
            .exe_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| fold_tr(&s.to_string_lossy()))
            .filter(|stem| !stem.is_empty() && *stem != title_folded);

        let search_text = match &alias_folded {
            Some(alias) => format!("{title_folded} {alias}"),
            None => title_folded.clone(),
        };

        let subtitle = entry
            .exe_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || "Application".to_owned(),
                |s| s.to_string_lossy().into_owned(),
            );

        items.push(Item {
            id,
            kind: ItemKind::App,
            title: entry.name,
            subtitle,
            search_text,
            title_folded,
            alias_folded,
            target: Target::App {
                aumid: entry.aumid,
                exe_path: entry.exe_path,
                parsing_name: entry.parsing_name,
            },
        });
    }

    items
}
