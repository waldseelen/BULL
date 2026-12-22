use super::*;
pub fn capture_themes(a: &mut App) {
    let original = a.c.clone();
    a.focus = Focus::Row(1);
    for theme in ["dark", "light"] {
        for scale in [0.5, 1., 1.5] {
            let config = Arc::make_mut(&mut a.c);
            config.theme = theme.into();
            config.ui_scale = scale;
            a.assets();
            a.draw();
            a.canvas
                .capture(&store::file(&format!("launcher-{theme}-{scale}.png")));
        }
    }
    a.focus = Focus::Input;
    a.c = original;
    a.assets();
    a.draw();
}

pub fn verify_engine_order(s: &mut settings::Settings, c: &Config) {
    let ids: Vec<_> = c.dock().into_iter().map(|e| e.id).collect();
    unsafe {
        SendMessageW(s.nav_hwnd(), LB_SETCURSEL, 5, 0);
    }
    s.refresh(c);
    let rows = unsafe { GetDlgItem(s.w, 14) };
    let count = unsafe { SendMessageW(rows, LB_GETCOUNT, 0, 0) };
    for i in 0..count {
        unsafe {
            SendMessageW(rows, LB_SETCURSEL, i as usize, 0);
        }
        s.pick();
        if s.field.as_ref().unwrap().key == format!("Engine:{}", ids[0]) {
            break;
        }
    }
    unsafe {
        ShowWindow(s.w, SW_SHOWNOACTIVATE);
        UpdateWindow(s.w);
        assert_ne!(IsWindowVisible(GetDlgItem(s.w, 74)), 0);
        capture_hwnd(s.w, &store::file("engines.png"));
        ShowWindow(s.w, SW_HIDE);
    }
    assert!(s.edit(c, 73).is_err());
    let next = s.edit(c, 74).unwrap();
    let saved = Config::parse(&toml::to_string(&next).unwrap()).unwrap();
    assert_eq!(saved.dock()[0].id, ids[1]);
    assert_eq!(saved.dock()[1].id, ids[0]);
    assert_eq!(s.edit(&saved, 73).unwrap().dock()[0].id, ids[0]);
    let mut custom = saved.clone();
    custom.web.engines.push(Engine {
        id: "docs".into(),
        label: "Docs".into(),
        home: "https://docs.rs".into(),
        search: "https://docs.rs/releases/search?query={q}".into(),
        icon: String::new(),
    });
    custom.web.order.push("docs".into());
    set(s.filter, "Engine:docs");
    s.refresh(&custom);
    let deleted = s.edit(&custom, 62).unwrap();
    assert_eq!(deleted.dock(), saved.dock());
    set(s.filter, "");
}
