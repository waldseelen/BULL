use crate::*;
pub fn search_url(e: &Engine, q: &str) -> String {
    if q.trim().is_empty() {
        e.home.clone()
    } else {
        e.search.replace("{q}", &encode(q))
    }
}
pub fn route(raw: &str, c: &Config) -> Option<Row> {
    let (key, q) = raw.split_once(' ')?;
    let ids = c.web.keywords.get(key)?;
    if q.trim().is_empty() {
        return None;
    }
    let dock = c.dock();
    let mut urls = vec![];
    let mut names = vec![];
    for id in ids.split(',') {
        let e = dock.iter().find(|e| e.id == id.trim())?;
        let u = search_url(e, q);
        if !urls.contains(&u) {
            urls.push(u);
            names.push(e.label.clone())
        }
    }
    Some(
        Row::new(
            Kind::Web,
            &format!("Search {}", names.join(" + ")),
            &urls.join("\n"),
        )
        .info(q),
    )
}
pub fn fallback(q: &str, c: &Config) -> Row {
    let e = c
        .dock()
        .into_iter()
        .find(|e| e.id == c.web.default_engine)
        .unwrap_or_else(|| engines().remove(2));
    Row::new(
        Kind::Web,
        &format!("Search {}", e.label),
        &search_url(&e, q),
    )
    .info(&format!("No local match. Enter searches {}.", e.label))
}
impl Catalog {
    pub fn lookup(&self, target: &str) -> Option<Row> {
        if let Some(a) = self
            .apps
            .iter()
            .find(|a| a.target.eq_ignore_ascii_case(target) || a.id() == target)
        {
            return Some(a.clone());
        }
        let mut matches = self
            .apps
            .iter()
            .filter(|a| a.title.eq_ignore_ascii_case(target));
        if let Some(a) = matches.next() {
            return matches.next().is_none().then(|| a.clone());
        }
        if let Some(f) = self
            .files
            .iter()
            .find(|f| f.path.eq_ignore_ascii_case(target))
        {
            return Some(f.row());
        }
        if local_root(target) || target.starts_with("\\\\") {
            return Some(Row::new(Kind::Path, target, &expand(target)));
        }
        web(target).map(|(u, _)| Row::new(Kind::Url, target, &u))
    }
    fn browse(&self, raw: &str, c: &Config, h: &History, t: u64) -> Results {
        let mut r = Results {
            scoped: true,
            ..Default::default()
        };
        if !c.sources.files.enabled {
            return r;
        }
        let s = fold(raw).replace('\\', "/");
        let (base, prefix) = s.rsplit_once('/').map_or(("", s.as_str()), |(a, b)| (a, b));
        let mut path = if base.is_empty() {
            String::new()
        } else {
            format!("{base}/")
        };
        if let Some((a, tail)) = path.split_once('/')
            && let Some(target) = c.aliases.get(a)
            && let Some(f) = self
                .files
                .iter()
                .find(|f| f.folder && f.path.eq_ignore_ascii_case(&expand(target)))
        {
            path = format!("{}/{tail}", f.key)
        }
        let mut candidates: Vec<_> = self
            .files
            .iter()
            .filter(|f| {
                f.folder
                    && f.key
                        .strip_prefix(&path)
                        .is_some_and(|n| !n.contains('/') && n.starts_with(prefix))
            })
            .collect();
        candidates.sort_by(|a, b| (&a.key, &a.path).cmp(&(&b.key, &b.path)));
        r.completions = candidates.iter().map(|f| f.path.clone()).collect();
        r.rows = candidates
            .into_iter()
            .take(c.max_results)
            .map(FileEntry::row)
            .collect();
        if !path.is_empty() && !prefix.is_empty() {
            for hit in self.rank(
                prefix,
                Scope {
                    mode: "cd",
                    base: path,
                    ..Default::default()
                },
                c,
                h,
                t,
            ) {
                if !r.rows.iter().any(|x| x.target == hit.target) {
                    r.rows.push(hit)
                }
            }
        }
        r.rows.truncate(c.max_results);
        r
    }
    pub fn search(&self, raw: &str, c: &Config, h: &History, t: u64) -> Results {
        if let Some(s) = raw.strip_prefix("cd ") {
            return self.browse(s, c, h, t);
        }
        if let Some(row) = route(raw, c) {
            return Results::one(row);
        }
        let s = raw.trim();
        let q = fold(s);
        let mut out = Results::default();
        if s.is_empty() {
            for pin in &c.pins {
                if let Some(a) = self.lookup(pin) {
                    out.rows.push(a)
                }
            }
            if c.recent {
                for id in h.recent(t).into_iter().take(32) {
                    if let Some(a) = self.lookup(id)
                        && !out.rows.iter().any(|x| x.id() == id)
                    {
                        out.rows.push(a)
                    }
                    if out.rows.len() >= 6 {
                        break;
                    }
                }
            }
            out.rows.truncate(c.max_results);
            return out;
        }
        if let Some(v) = shutdown(s, &c.shutdown_prefix) {
            let title = match v {
                Some(0) => "Shutdown Windows now".into(),
                Some(n) => format!("Shutdown Windows in {n} s"),
                None => "Cancel scheduled shutdown".into(),
            };
            return Results::one(Row::new(Kind::Shutdown, &title, s));
        }
        if q == "/t" || q.starts_with("/t ") {
            return Results::one(Row::new(Kind::Command, "Toggle Windows theme", "theme"));
        }
        if let Some(target) = c.aliases.get(s) {
            return Results::one(
                self.lookup(target)
                    .unwrap_or_else(|| Row::new(Kind::Error, "Alias unavailable or ambiguous", "")),
            );
        }
        if c.sources.calculator.enabled
            && let Some(v) = calc(s.trim_start_matches('='))
        {
            return Results::one(
                Row::new(Kind::Calc, &format!("= {v}"), &v).info(&s.replace(',', ".")),
            );
        }
        if s.starts_with('=') {
            out.scoped = true;
            return out;
        }
        let p = s.trim_matches('"');
        if local_root(p) || p.starts_with("\\\\") {
            return Results::one(Row::new(Kind::Path, &format!("Open {p}"), &expand(p)));
        }
        out.scoped = private(s, c)
            || p.starts_with('\\')
            || (p.as_bytes().get(1) == Some(&b':') && p.as_bytes()[0].is_ascii_alphabetic());
        let url = if out.scoped { None } else { web(s) };
        if let Some((u, true)) = &url {
            return Results::one(Row::new(Kind::Url, s, u));
        }
        if q.starts_with("bull") || q.starts_with('>') {
            let word = q
                .strip_prefix('>')
                .or_else(|| q.strip_prefix("bull"))
                .unwrap()
                .trim_start_matches([' ', ':']);
            for cmd in ["Settings", "Reindex", "Quit", "Theme"] {
                if cmd == "Theme" && !q.starts_with('>') {
                    continue;
                }
                if cmd.to_lowercase().contains(word) {
                    out.rows.push(Row::new(
                        Kind::Command,
                        &format!("BULL: {cmd}"),
                        &cmd.to_lowercase(),
                    ))
                }
            }
            if q.starts_with('>') {
                out.scoped = true;
                out.primary = out.rows.len() == 1;
                return out;
            }
        }
        let mut scope = Scope::default();
        let mut text = q.as_str();
        if let Some((mode, rest)) = q.split_once(':')
            && matches!(mode, "app" | "file" | "dir" | "ext")
        {
            out.scoped = true;
            scope.mode = mode;
            text = rest.trim();
            if mode == "ext" {
                (scope.ext, text) = text.split_once(' ').unwrap_or((text, ""))
            }
        }
        out.rows.extend(self.rank(text, scope, c, h, t));
        if let Some((u, false)) = url {
            out.rows.push(Row::new(Kind::Url, s, &u))
        }
        if out.rows.is_empty() && !out.scoped {
            out.rows.push(fallback(s, c))
        }
        out.rows.truncate(c.max_results);
        out
    }
}
