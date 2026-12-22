use bull::*;
fn setup() -> Catalog {
    let mut c = Catalog::default();
    for p in [
        r"C:\Pictures",
        r"C:\Projects",
        r"C:\Projects\BULL",
        r"C:\Projects\BULL\çıkmış.md",
        r"C:\Pictures\çıkmış.md",
    ] {
        c.files
            .push(FileEntry::new(p.into(), 3, !p.ends_with(".md")));
    }
    c
}
#[test]
fn directory() {
    let cat = setup();
    let cfg = Config::default();
    let h = History::default();
    let a = cat.search("cd P", &cfg, &h, 0);
    assert_eq!(a.completions, vec![r"C:\Pictures", r"C:\Projects"]);
    let a = cat.search(r"cd Projects\cik", &cfg, &h, 0);
    assert_eq!(a.rows.len(), 1);
    assert_eq!(a.rows[0].target, r"C:\Projects\BULL\çıkmış.md");
    assert!(cat.search("cd missing", &cfg, &h, 0).rows.is_empty())
}
#[test]
fn routing() {
    let cat = setup();
    let mut c = Config::default();
    let h = History::default();
    c.aliases.insert("gh".into(), "https://github.com".into());
    c.web.keywords.insert("gh".into(), "github,google".into());
    let find = |s| cat.search(s, &c, &h, 0);
    assert_eq!(find("gh").rows[0].target, "https://github.com");
    assert_eq!(find("gh rust").rows[0].target.lines().count(), 2);
    assert!(find("g fft").primary);
    assert!(!find(" g fft").primary);
    assert!(!find("discord").primary);
    assert!(find(r"\\server\missing").primary);
    assert_eq!(find("ext:md cikmis").rows.len(), 2);
    assert_eq!(find("app: foo").rows.len(), 0);
    assert!(
        find("file: cikmis")
            .rows
            .iter()
            .all(|r| r.kind == Kind::File)
    );
    assert!(!find("cd x").primary);
}
#[test]
fn glob_and_history() {
    assert!(glob("*Read?e*", "readme.doc"));
    let mut h = History::default();
    let cfg = Config::default();
    h.record("a", "co", 1, &cfg);
    assert_eq!(h.score("a", 604801), 0.5);
    assert_eq!(h.bonus("co", "a"), 1);
    assert_eq!(h.bonus("other", "a"), 0)
}
#[test]
#[ignore]
fn performance() {
    let mut c = Catalog::default();
    for i in 0..200000 {
        c.files.push(FileEntry::new(
            format!(r"C:\Projects\example{}\notes\lecture-{i}.md", i % 500),
            3,
            false,
        ));
    }
    let cfg = Config::default();
    let h = History::default();
    let mut timings = vec![];
    for i in 0..120 {
        let t = std::time::Instant::now();
        let r = c.search(
            ["lect", "ex 123", "notes", "l1", "nomatch", "lec 9"][i % 6],
            &cfg,
            &h,
            100,
        );
        std::hint::black_box(r);
        timings.push(t.elapsed())
    }
    timings.sort();
    println!(
        "Ranking only p50 {:?} p95 {:?} worst {:?}",
        timings[60], timings[114], timings[119]
    );
}
#[test]
fn local_only() {
    let mut c = Config::default();
    c.private.push("sensitive".into());
    for q in [
        r"C:",
        r"C:secret",
        r"\",
        r"\docs",
        "sensitive",
        "sensitive.md",
    ] {
        let r = setup().search(q, &c, &History::default(), 0);
        assert!(
            r.scoped
                && r.rows
                    .iter()
                    .all(|x| !matches!(x.kind, Kind::Web | Kind::Url)),
            "{q}"
        );
    }
}
#[test]
fn ambiguous_title() {
    let cat = Catalog {
        apps: vec![
            Row::new(Kind::App, "Example", "app1"),
            Row::new(Kind::App, "Example", "app2"),
        ],
        ..Catalog::default()
    };
    assert!(cat.lookup("Example").is_none());
    assert_eq!(cat.lookup("app2").unwrap().target, "app2")
}
