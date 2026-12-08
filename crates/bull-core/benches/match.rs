use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bull_core::catalog::Catalog;
use bull_core::item::{Item, ItemKind, Target, item_id};
use bull_core::normalize::fold_tr;
use criterion::{Criterion, black_box, criterion_group, criterion_main};

fn bench_match_100k(c: &mut Criterion) {
    let mut catalog = Catalog::new(Arc::new(|| {}));
    let inj = catalog.injector();

    for i in 0..100_000_u32 {
        let rel = format!(
            "MEPHISTO/dept_{}/course_{}/MT2_Cikmislar_{i}.md",
            i % 20,
            i % 50
        );
        let title = format!("MT2_Cikmislar_{i}.md");
        inj.push(Item {
            id: item_id(ItemKind::File, &rel),
            kind: ItemKind::File,
            title_folded: fold_tr(&title),
            title,
            search_text: fold_tr(&rel),
            subtitle: rel.clone(),
            alias_folded: None,
            target: Target::File(PathBuf::from(rel)),
        });
    }
    for _ in 0..20 {
        catalog.tick(10);
        if !catalog.is_running() {
            break;
        }
    }

    let mut group = c.benchmark_group("matcher_100k");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(1));
    group.bench_function("query_100k_paths", |b| {
        let mut toggle = false;
        b.iter(|| {
            let q = if toggle { "247 cikmis" } else { "dept_5 mt2" };
            toggle = !toggle;
            catalog.set_query(black_box(q));
            catalog.tick(10);
            black_box(catalog.top_candidates(20));
        });
    });
    group.finish();
}

criterion_group!(benches, bench_match_100k);
criterion_main!(benches);
