use bull::*;
#[test]
fn custom_search_is_explicit() {
    let mut c = Config::default();
    let custom = Engine {
        id: "sch".into(),
        label: "Scholar".into(),
        home: "https://scholar.google.com".into(),
        search: "https://scholar.google.com/scholar?q={q}".into(),
        icon: String::new(),
    };
    c.web.engines.push(custom);
    c.web.keywords.insert("sch".into(), "sch,google,sch".into());
    c.validate().unwrap();
    assert_eq!(
        route("sch C++", &c).unwrap().target,
        "https://scholar.google.com/scholar?q=C%2B%2B\nhttps://www.google.com/search?q=C%2B%2B"
    );
    for s in [" sch C++", "sch ", "Sch C++", "sch\tC++", "schx hello"] {
        assert!(route(s, &c).is_none())
    }
    c.web.engines[0].search = "http://example.org/{q}".into();
    assert!(c.validate().is_err());
    c.web.engines.clear();
    assert!(c.validate().is_err())
}
#[test]
fn record_and_reload_every_binding() {
    let mut c = Config::default();
    for (i, (key, _)) in ACTIONS.iter().enumerate() {
        c.bindings.insert(
            key.to_string(),
            format!("Ctrl+Alt+{}", keyname(65 + i as u32 % 26).unwrap()),
        );
        if i >= 26 {
            c.bindings
                .insert(key.to_string(), format!("Alt+Shift+{}", i - 26));
        }
    }
    assert_eq!(
        Config::parse(&toml::to_string_pretty(&c).unwrap()).unwrap(),
        c
    );
    for i in 112..=135 {
        assert_eq!(chord(&describe(0, i).unwrap()), Some((0, i)))
    }
}
#[test]
fn search_privacy() {
    let mut h = History::default();
    let mut c = Config::default();
    for i in 0..1010 {
        h.record("entry", &format!("q{i}"), i, &c)
    }
    assert_eq!(h.bonus("q0", "entry"), 0);
    assert_eq!(h.bonus("q1009", "entry"), 1);
    h.record("private", "q", 1011, &c);
    c.private.push("private".into());
    h.prune(1012, &c);
    assert_eq!(h.score("private", 1012), 0.);
    assert_eq!(h.bonus("q", "private"), 0);
    h.clear(true);
    assert_eq!(h.bonus("q1009", "entry"), 0);
    assert!(h.active())
}
#[test]
fn exact_shutdown_boundaries() {
    for (s, want) in [
        ("0", 0),
        ("0s", 0),
        ("5256000", 315360000),
        ("315360000 s", 315360000),
    ] {
        assert_eq!(shutdown(&format!("/sd {s}"), "/sd"), Some(Some(want)))
    }
    for s in ["315360001s", "5256001", "1.5", "-1", "1 ss", "abc", "+1"] {
        assert!(shutdown(&format!("/sd {s}"), "/sd").is_none())
    }
    for s in ["abort", "iptal", "A", "Cancel"] {
        assert_eq!(shutdown(&format!("/sd {s}"), "/sd"), Some(None))
    }
    assert!(shutdown("/sd 0", "").is_none())
}
#[test]
fn key_navigation() {
    for n in 1..20 {
        for i in 0..n {
            assert_eq!(dock_step(Some(i), 1, n), Some((i + 1) % n));
            assert_eq!(dock_step(Some(i), -1, n), i.checked_sub(1));
        }
    }
}
