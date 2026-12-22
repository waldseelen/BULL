use bull::*;
#[test]
fn math() {
    for (input, want) in [
        ("2^3^2", "512"),
        ("-2^2", "4"),
        ("round(-2.5)", "-3"),
        ("0,1+0.2", "0.3"),
        ("cos(0)", "1"),
        ("0-0", "0"),
        ("10^-8", "1e-8"),
        ("3.5%2", "1.5"),
    ] {
        assert_eq!(calc(input).as_deref(), Some(want), "{input}")
    }
    for x in [
        "2pi", "7", "pi", "2(3)", "2/0", "999^999", "sqrt(-1)", "1..5+2",
    ] {
        assert_eq!(calc(x), None)
    }
}
#[test]
fn parse_web() {
    assert_eq!(encode("ğ +&"), "%C4%9F%20%2B%26");
    assert_eq!(fold("İIıiŞğÖÇÜ"), "iiiisgocu");
    for x in ["3.14", "foo:8080", "file://x", "x-.-y", "foo.1", "a b.com"] {
        assert!(web(x).is_none())
    }
    assert_eq!(
        web("example.org/page").unwrap().0,
        "https://example.org/page"
    );
    assert_eq!(shutdown("/SD 5", "/sd"), Some(Some(300)));
    assert_eq!(shutdown("/sd iptal", "/sd"), Some(None));
    assert_eq!(shutdown("/sd 5256001", "/sd"), None);
}
#[test]
fn config_roundtrip() {
    let c = Config::default();
    assert_eq!(
        Config::parse(&toml::to_string(&c).unwrap())
            .unwrap()
            .dock()
            .len(),
        8
    );
    assert!(!c.auto_select_first);
    assert!(Config::parse("hotkey='G'").is_err());
    assert!(Config::parse("web.default_engine='bad'").is_err());
    assert!(Config::parse("bindings.down='Ctrl+K'").is_err());
    assert_eq!(chord("Shift+Ctrl+Enter"), chord("Ctrl+Shift+Return"));
}
#[test]
fn lifecycle() {
    assert!(restore(29999, 30));
    assert!(!restore(30000, 30));
    assert!(!restore(0, 0));
    assert_eq!(dock_step(Some(7), 1, 8), Some(0));
    assert_eq!(dock_step(Some(0), -1, 8), None)
}
#[test]
fn invalid_key_or_url() {
    assert!(Config::parse("bindings.typo='Ctrl+M'").is_err());
    assert!(Config::parse("aliases.bad='javascript:alert(1)'").is_err());
    assert!(Config::parse("bindings.activate='Shift+A'").is_err());
    assert!(web("http://").is_none());
}
