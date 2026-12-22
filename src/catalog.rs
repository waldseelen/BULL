use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
    App,
    Web,
    Url,
    Path,
    Calc,
    Shutdown,
    Command,
    Error,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::App => "App",
            Self::Web => "Web Search",
            Self::Url => "URL",
            Self::Path => "Path",
            Self::Calc => "Calculator",
            Self::Shutdown => "Shutdown Timer",
            Self::Command => "Command",
            Self::Error => "Error",
            Self::File => "File",
            Self::Folder => "Folder",
        }
    }
}
#[derive(Debug, Clone)]
pub struct Row {
    pub kind: Kind,
    pub title: String,
    pub target: String,
    pub detail: String,
    pub exe: String,
    pub aumid: String,
}
impl Row {
    pub fn new(kind: Kind, title: &str, target: &str) -> Self {
        Self {
            kind,
            title: title.into(),
            target: target.into(),
            detail: kind.label().into(),
            exe: String::new(),
            aumid: String::new(),
        }
    }
    pub fn id(&self) -> String {
        if self.kind == Kind::App && !self.aumid.is_empty() {
            format!("app:{}", self.aumid.to_lowercase())
        } else {
            self.target.to_lowercase()
        }
    }
    pub fn info(mut self, info: &str) -> Self {
        self.detail = info.into();
        self
    }
}
#[derive(Default, Debug)]
pub struct Results {
    pub rows: Vec<Row>,
    pub primary: bool,
    pub scoped: bool,
    pub completions: Vec<String>,
}
impl Results {
    pub fn one(row: Row) -> Self {
        Self {
            primary: true,
            rows: vec![row],
            ..Default::default()
        }
    }
}
pub struct FileEntry {
    pub path: String,
    pub key: String,
    pub start: usize,
    pub folder: bool,
    pub root: usize,
}
impl FileEntry {
    pub fn new(path: String, root: usize, folder: bool) -> Self {
        let key = fold(&path[root..]).replace('\\', "/");
        let start = key.rfind('/').map_or(0, |p| p + 1);
        Self {
            path,
            key,
            start,
            folder,
            root,
        }
    }
    pub fn row(&self) -> Row {
        let (parent, name) = self.path.rsplit_once('\\').unwrap_or(("", &self.path));
        Row::new(
            if self.folder {
                Kind::Folder
            } else {
                Kind::File
            },
            name,
            &self.path,
        )
        .info(parent)
    }
}
#[derive(Default)]
pub struct Catalog {
    pub apps: Vec<Row>,
    pub files: Vec<FileEntry>,
}
pub fn glob(pattern: &str, s: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let a: Vec<char> = s.to_lowercase().chars().collect();
    let (mut i, mut j, mut star, mut begin) = (0, 0, None, 0);
    while j < a.len() {
        if i < p.len() && p[i] == '*' {
            i += 1;
            star = Some(i);
            begin = j
        } else if i < p.len() && (p[i] == '?' || p[i] == a[j]) {
            i += 1;
            j += 1
        } else if let Some(k) = star {
            i = k;
            begin += 1;
            j = begin
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Usage {
    score: f64,
    last: u64,
    count: u64,
}
impl Usage {
    fn at(&self, t: u64) -> f64 {
        self.score * 2f64.powf(-(t.saturating_sub(self.last) as f64) / 604800.)
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct History {
    uses: HashMap<String, Usage>,
    learned: HashMap<String, (String, u32, u64)>,
}
pub fn private(s: &str, c: &Config) -> bool {
    c.private.iter().any(|p| {
        !p.is_empty() && (s.to_lowercase().contains(&expand(p).to_lowercase()) || glob(p, s))
    })
}
impl History {
    pub fn score(&self, id: &str, t: u64) -> f64 {
        self.uses.get(id).map_or(0., |v| v.at(t))
    }
    pub fn bonus(&self, q: &str, id: &str) -> u32 {
        self.learned.get(q).filter(|x| x.0 == id).map_or(0, |x| x.1)
    }
    pub fn record(&mut self, id: &str, q: &str, t: u64, c: &Config) {
        if private(id, c) || private(q, c) {
            return;
        }
        let u = self.uses.entry(id.into()).or_default();
        u.score = u.at(t) + 1.;
        u.last = t;
        u.count += 1;
        if c.learn && !q.is_empty() && q.len() <= 160 && !q.contains(['\\', '/', ':']) {
            let k = fold(q);
            let n = self.bonus(&k, id).saturating_add(1);
            self.learned.insert(k, (id.into(), n, t));
            if self.learned.len() > 1000
                && let Some((k, _)) = self.learned.iter().min_by_key(|x| x.1.2)
            {
                let k = k.clone();
                self.learned.remove(&k);
            }
        }
    }
    pub fn clear(&mut self, learning: bool) {
        if learning {
            self.learned.clear()
        } else {
            self.uses.clear()
        }
    }
    pub fn prune(&mut self, t: u64, c: &Config) {
        self.uses.retain(|id, v| v.at(t) >= 0.01 && !private(id, c));
        self.learned
            .retain(|q, x| !private(&x.0, c) && !private(q, c))
    }
    pub fn recent(&self, t: u64) -> Vec<&str> {
        let mut v: Vec<_> = self.uses.keys().map(|x| x.as_str()).collect();
        v.sort_by(|a, b| self.score(b, t).total_cmp(&self.score(a, t)).then(a.cmp(b)));
        v
    }
    pub fn active(&self) -> bool {
        !self.uses.is_empty()
    }
}
impl History {
    pub fn has_learning(&self) -> bool {
        !self.learned.is_empty()
    }
}
