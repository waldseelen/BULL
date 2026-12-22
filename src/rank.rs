use crate::*;
use memchr::memmem::Finder;
struct Pattern<'a> {
    raw: &'a str,
    whole: Finder<'a>,
    terms: Vec<Finder<'a>>,
}
impl<'a> Pattern<'a> {
    fn new(raw: &'a str) -> Self {
        Self {
            raw,
            whole: Finder::new(raw),
            terms: raw.split_ascii_whitespace().map(Finder::new).collect(),
        }
    }
    fn score(&self, text: &str, name: &str) -> i32 {
        if name == self.raw {
            return 500;
        }
        if name.starts_with(self.raw) {
            return 360;
        }
        if self.whole.find(name.as_bytes()).is_some() {
            return 240;
        }
        let mut points = 100;
        for term in &self.terms {
            if self.terms.len() > 1 && term.find(name.as_bytes()).is_some() {
                points += 20;
                continue;
            }
            if term.find(text.as_bytes()).is_some() {
                continue;
            }
            let mut rest = text.as_bytes();
            for &byte in term.needle() {
                let Some(i) = memchr::memchr(byte, rest) else {
                    return 0;
                };
                rest = &rest[i + 1..]
            }
            points -= 10
        }
        points.max(1)
    }
}
#[derive(Default)]
pub struct Scope<'a> {
    pub mode: &'a str,
    pub ext: &'a str,
    pub base: String,
}
struct Best<'a> {
    score: i64,
    name: &'a str,
    id: &'a str,
    file: Option<&'a FileEntry>,
    app: Option<&'a Row>,
}
impl Best<'_> {
    fn before(&self, b: &Self) -> bool {
        (
            std::cmp::Reverse(self.score),
            self.name.len(),
            self.name,
            self.id,
        ) < (std::cmp::Reverse(b.score), b.name.len(), b.name, b.id)
    }
}
impl Catalog {
    pub fn rank<'a>(&'a self, q: &str, scope: Scope, c: &Config, h: &History, t: u64) -> Vec<Row> {
        let pattern = Pattern::new(q);
        let mut best: Vec<Best> = Vec::with_capacity(c.max_results + 1);
        let add = |best: &mut Vec<Best<'a>>, mut hit: Best<'a>| {
            if h.active() || c.learn && h.has_learning() {
                let id = hit.app.map_or_else(|| hit.id.to_lowercase(), Row::id);
                hit.score += (h.score(&id, t).ln_1p() * 3000.) as i64;
                if c.learn {
                    hit.score += i64::from(h.bonus(q, &id).min(10)) * 8000
                }
            }
            if best.len() == c.max_results && !hit.before(best.last().unwrap()) {
                return;
            }
            let i = best.partition_point(|b| b.before(&hit));
            best.insert(i, hit);
            best.truncate(c.max_results);
        };
        if c.sources.apps.enabled && matches!(scope.mode, "" | "app") {
            for a in &self.apps {
                let name = fold(&a.title);
                let stem = fold(
                    std::path::Path::new(&a.exe)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(""),
                );
                let mut s = pattern.score(&name, &name);
                if !stem.is_empty() {
                    s = s.max(pattern.score(&stem, &stem))
                }
                if s > 0 {
                    add(
                        &mut best,
                        Best {
                            score: s as i64 * c.sources.apps.priority.min(10000) as i64,
                            name: &a.title,
                            id: &a.target,
                            app: Some(a),
                            file: None,
                        },
                    )
                }
            }
        }
        if c.sources.files.enabled && scope.mode != "app" {
            use rayon::prelude::*;
            let parts = self
                .files
                .par_chunks(8192)
                .map(|slice| {
                    let mut local = Vec::with_capacity(c.max_results + 1);
                    for f in slice {
                        if (scope.mode == "dir" && !f.folder)
                            || (matches!(scope.mode, "file" | "ext") && f.folder)
                        {
                            continue;
                        }
                        if !scope.base.is_empty() && !f.key.starts_with(&scope.base) {
                            continue;
                        }
                        let name = &f.key[f.start..];
                        if scope.mode == "ext"
                            && !name.rsplit_once('.').is_some_and(|x| x.1 == scope.ext)
                        {
                            continue;
                        }
                        let s = pattern.score(&f.key, name);
                        if s > 0 {
                            add(
                                &mut local,
                                Best {
                                    score: s as i64 * c.sources.files.priority.min(10000) as i64,
                                    name,
                                    id: &f.path,
                                    app: None,
                                    file: Some(f),
                                },
                            )
                        }
                    }
                    local
                })
                .collect::<Vec<_>>();
            for hit in parts.into_iter().flatten() {
                if best.len() < c.max_results || hit.before(best.last().unwrap()) {
                    let i = best.partition_point(|b| b.before(&hit));
                    best.insert(i, hit);
                    best.truncate(c.max_results);
                }
            }
        }
        best.into_iter()
            .map(|x| x.app.cloned().unwrap_or_else(|| x.file.unwrap().row()))
            .collect()
    }
}
