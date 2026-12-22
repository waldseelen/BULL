use super::*;
#[path = "acceptance_dock.rs"]
mod dock;
use dock::verify_engine_order;
use native::*;
use state::{App, Focus};
#[test]
#[ignore]
fn native_profile() {
    assert!(isolated(), "run with an isolated profile");
    unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let cls = class("Bull.NativeTest");
        let w = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            cls.as_ptr(),
            wide("BULL test").as_ptr(),
            WS_POPUP,
            0,
            0,
            600,
            220,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!w.is_null());
        let mut a = App::new(w).unwrap();
        assert_eq!(a.canvas.images.len(), 9);
        a.visible = true;
        a.q = "discord".to_owned();
        set(a.edit, &a.q);
        select(a.edit, 7, 7);
        a.results.rows = vec![
            Row::new(Kind::App, "Discord", "discord"),
            Row::new(Kind::File, "Discord.md", "Discord.md").info("Notes / Apps"),
            Row::new(Kind::Folder, "Discord Bots", "Bots").info("Projects"),
        ];
        a.running = vec![1, 0, 0];
        a.fresh = true;
        a.draw();
        assert!(a.visible);
        let p = store::file("frame.png");
        a.canvas.capture(&p);
        dock::capture_themes(&mut a);
        assert!(a.key(40, 0));
        assert!(a.focus == Focus::Row(0));
        a.key(9, 0);
        assert!(a.focus == Focus::Dock(0));
        a.key(37, 0);
        assert!(a.focus == Focus::Input);
        a.key(37, 0);
        let mut settings = settings::Settings::new();
        settings.refresh(&a.c);
        assert!(!settings.w.is_null());
        let nav = GetDlgItem(settings.w, 12);
        assert!(
            !GetDlgItem(w, 102).is_null(),
            "Missing accessible result list"
        );
        for i in 0..9 {
            SendMessageW(nav, LB_SETCURSEL, i, 0);
            settings.refresh(&a.c);
            assert!(settings.field.is_some(), "category {i}");
        }
        verify_engine_order(&mut settings, &a.c);
        verify_settings_appearance(&mut a, &mut settings);
        settings.new_entry(64, "https://github.com");
        set(settings.edits[0], "gh");
        let mut cfg = settings.edit(&a.c, 60).unwrap();
        assert_eq!(cfg.aliases.get("gh").unwrap(), "https://github.com");
        cfg.bindings.insert("actions".into(), "Ctrl+Space".into());
        let config = store::file("config.toml");
        std::fs::write(&config, "broken = [").unwrap();
        assert!(
            a.apply(cfg.clone(), true).is_err(),
            "must not overwrite invalid config"
        );
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "broken = [");
        store::save(&a.c).unwrap();
        a.settings = Some(settings);
        a.setting_message(40 | ((EN_CHANGE as usize) << 16), 0);
        assert!(a.settings.as_ref().unwrap().dirty);
        a.setting_message(12 | ((LBN_SELCHANGE as usize) << 16), 0);
        assert_eq!(store::load().unwrap().aliases["gh"], "https://github.com");
        let settings = a.settings.take().unwrap();
        a.apply(cfg.clone(), true).unwrap();
        assert_eq!(store::load().unwrap(), cfg);
        let path = store::file("Projects");
        std::fs::create_dir_all(&path).unwrap();
        cfg.sources.files.roots = vec![path.display().to_string()];
        a.apply(cfg, true).unwrap();
        a.visible = false;
        wait(&mut a, |a| {
            a.apps > 0 && a.workers.db.read().unwrap().files.iter().any(|f| f.folder)
        });
        println!("AppsFolder returned {} apps", a.apps);
        let file = path.join("added.md");
        std::fs::write(&file, "hello").unwrap();
        wait(&mut a, |a| {
            a.workers
                .db
                .read()
                .unwrap()
                .files
                .iter()
                .any(|f| f.path.ends_with("added.md"))
        });
        std::fs::remove_file(&file).unwrap();
        wait(&mut a, |a| {
            !a.workers
                .db
                .read()
                .unwrap()
                .files
                .iter()
                .any(|f| f.path.ends_with("added.md"))
        });
        a.visible = true;
        a.set_query("/sd 5");
        a.click(110, 100);
        assert!(a.deferred.is_empty());
        a.set_query("cd Pro");
        a.key(9, 0);
        wait(&mut a, |a| a.fresh);
        assert_eq!(a.q, "cd Projects\\");
        a.set_query("nothing");
        a.key(13, 0);
        a.set_query("different");
        wait(&mut a, |a| a.fresh);
        assert!(a.visible, "stale Enter ran a different query");
        a.set_query("app: ");
        a.key(40, 0);
        wait(&mut a, |a| a.fresh);
        assert!(a.focus == Focus::Row(0));
        let mut alt = (*a.c).clone();
        alt.retain_seconds = 19;
        std::fs::write(&config, toml::to_string(&alt).unwrap()).unwrap();
        wait(&mut a, |a| a.c.retain_seconds == 19);
        assert_eq!(
            Config::parse(&std::fs::read_to_string(store::file("last-good.toml")).unwrap())
                .unwrap(),
            alt
        );
        // Exercise the actual Direct2D surface and worker without taking foreground focus.
        a.light = false;
        Arc::make_mut(&mut a.c).theme = "dark".into();
        a.assets();
        a.draw();
        a.canvas.capture(&store::file("dark.png"));
        if std::env::var_os("BULL_BENCH").is_some() {
            timings(&mut a)
        }
        drop(settings);
        drop(a);
        DestroyWindow(w);
        CoUninitialize();
    }
}
fn verify_settings_appearance(a: &mut App, settings: &mut settings::Settings) {
    let dir = std::path::PathBuf::from(r"target\settings-check");
    let _ = std::fs::create_dir_all(&dir);
    let nav = settings.nav_hwnd();
    unsafe {
        // Save General page screenshot first.
        SendMessageW(nav, LB_SETCURSEL, 0, 0);
        settings.refresh(&a.c);
        ShowWindow(settings.w, SW_SHOWNOACTIVATE);
        UpdateWindow(settings.w);
        capture_hwnd(settings.w, &dir.join("general-light.png"));

        // Switch to Appearance (index 7) without search.
        SendMessageW(nav, LB_SETCURSEL, 7, 0);
        settings.refresh(&a.c);
        assert!(settings.on_appearance(), "Appearance page must be active");
        UpdateWindow(settings.w);
        capture_hwnd(settings.w, &dir.join("appearance-default.png"));

        // Enter Appearance keyboard focus at Scale and verify visible focus ring screenshot.
        settings.enter_appearance_focus(false);
        assert!(settings.has_appearance_focus());
        assert_eq!(
            settings.appearance_key(37, false),
            settings::KeyOutcome::Preview
        );
        assert_eq!(settings.appearance_state().scale_pct, 95);
        // Tab -> Transparency -> Space toggles off.
        assert_eq!(
            settings.appearance_key(9, false),
            settings::KeyOutcome::Redraw
        );
        assert_eq!(
            settings.appearance_key(32, false),
            settings::KeyOutcome::Preview
        );
        assert!(!settings.appearance_state().transparency);
        // Re-enable transparency so opacity slider shows live blend.
        assert_eq!(
            settings.appearance_key(32, false),
            settings::KeyOutcome::Preview
        );
        // Tab -> Opacity -> PosX -> PosY -> Preset grid.
        for _ in 0..4 {
            assert_eq!(
                settings.appearance_key(9, false),
                settings::KeyOutcome::Redraw
            );
        }
        // Move to center preset (4) with Right + Down and activate with Enter.
        assert_eq!(
            settings.appearance_key(39, false),
            settings::KeyOutcome::Redraw
        );
        assert_eq!(
            settings.appearance_key(40, false),
            settings::KeyOutcome::Redraw
        );
        assert_eq!(
            settings.appearance_key(13, false),
            settings::KeyOutcome::Preview
        );
        let st = settings.appearance_state();
        assert_eq!((st.pos_x, st.pos_y), (50, 50));
        UpdateWindow(settings.w);
        capture_hwnd(settings.w, &dir.join("appearance-focused-preset.png"));

        // Apply through App, verify save/reload and restore defaults via Reset.
        let base_retain = a.c.retain_seconds;
        let next = st.apply_to(&a.c).unwrap();
        assert_eq!(next.retain_seconds, base_retain);
        a.settings = Some(settings::Settings::new());
        std::mem::swap(settings, a.settings.as_mut().unwrap());
        let original = a.c.clone();
        let win = a.settings.as_ref().unwrap().w;
        let mut rc = RECT::default();
        GetClientRect(win, &mut rc);
        let point = |x: i32| ((x * rc.right / 960) | ((273 * rc.bottom / 602) << 16)) as isize;
        let backup = store::file("last-good.toml");
        let prior = std::fs::read(&backup).unwrap();
        SendMessageW(win, WM_LBUTTONDOWN, 1, point(512));
        SendMessageW(win, WM_MOUSEMOVE, 1, point(402));
        assert_eq!(
            a.settings.as_ref().unwrap().appearance_state().scale_pct,
            50
        );
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, win, USER, USER, PM_REMOVE) != 0 {
            if msg.wParam == settings::APP_PREVIEW {
                a.setting_message(msg.wParam, msg.lParam);
            }
        }
        assert_eq!(std::fs::read(&backup).unwrap(), prior);
        assert!(*a.c == *original, "preview replaced persisted state");
        SendMessageW(win, WM_LBUTTONUP, 0, point(402));
        assert_ne!(PeekMessageW(&mut msg, win, USER, USER, PM_REMOVE), 0);
        assert_eq!(msg.wParam, settings::APP_PREVIEW);
        a.setting_message(msg.wParam, msg.lParam);
        assert_eq!(store::load().unwrap().ui_scale, 0.5);
        SendMessageW(win, WM_LBUTTONDOWN, 1, point(512));
        ReleaseCapture();
        assert_ne!(PeekMessageW(&mut msg, win, USER, USER, PM_REMOVE), 0);
        assert_eq!((msg.wParam, msg.lParam), (settings::APP_PREVIEW, 0));
        a.setting_message(msg.wParam, msg.lParam);
        assert_eq!(
            a.settings.as_ref().unwrap().appearance_state().scale_pct,
            50
        );
        assert_eq!(store::load().unwrap().ui_scale, 0.5);
        a.apply(next.clone(), true).unwrap();
        *settings = a.settings.take().unwrap();
        assert!(*a.c == next);
        let reloaded = store::load().unwrap();
        assert_eq!(effective_xy(&reloaded), (50, 50));
        assert!((reloaded.ui_scale - 0.95).abs() < 1e-6);

        // Dark mode screenshot of Appearance.
        let dark = Config {
            theme: "dark".into(),
            ..reloaded
        };
        a.apply(dark.clone(), true).unwrap();
        settings.sync_theme(&a.c);
        UpdateWindow(settings.w);
        capture_hwnd(settings.w, &dir.join("appearance-dark.png"));

        // Reset defaults and verify clean exit with Tab/Shift+Tab.
        let mut r = settings.appearance_state();
        r.reset_defaults();
        let def = r.apply_to(&a.c).unwrap();
        a.apply(def, true).unwrap();
        settings.refresh(&a.c);
        settings.enter_appearance_focus(true);
        assert_eq!(
            settings.appearance_key(9, false),
            settings::KeyOutcome::ExitNext
        );
        assert!(!settings.has_appearance_focus());
        ShowWindow(settings.w, SW_HIDE);
    }
}

unsafe fn capture_hwnd(hwnd: HWND, path: &std::path::Path) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: HWND, hdc_blt: HDC, flags: u32) -> i32;
    }
    unsafe {
        let mut rc = RECT::default();
        GetWindowRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bits: *mut std::ffi::c_void = null_mut();
        let bmi = bitmap_info(w, h);
        let bm = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(dc, bm);
        let _ = PrintWindow(hwnd, dc, 2); // PW_RENDERFULLCONTENT
        let mut map = resvg::tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
        let buf = map.data_mut();
        std::ptr::copy_nonoverlapping(bits.cast::<u8>(), buf.as_mut_ptr(), buf.len());
        for p in buf.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        map.save_png(path).unwrap();
        SelectObject(dc, old);
        DeleteObject(bm);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
    }
}

fn wait(a: &mut App, ready: impl Fn(&App) -> bool) {
    let start = Instant::now();
    loop {
        a.responses();
        if ready(a) {
            break;
        }
        assert!(
            start.elapsed().as_secs() < 15,
            "Timeout. Apps {} / {} / {}",
            a.apps,
            a.diagnostics,
            a.notice
        );
        std::thread::sleep(std::time::Duration::from_millis(35))
    }
}
fn timings(a: &mut App) {
    let paths: Vec<_> = (0..200000)
        .map(|i| {
            FileEntry::new(
                format!(r"C:\Projects\example{}\notes\lecture-{i}.md", i % 500),
                3,
                false,
            )
        })
        .collect();
    a.workers.db.write().unwrap().files = paths;
    let mut durations = Vec::new();
    let mut toggles = Vec::new();
    for _ in 0..200 {
        let start = Instant::now();
        a.draw();
        toggles.push(start.elapsed());
    }
    for i in 0..1000 {
        let start = Instant::now();
        a.set_query(["lect", "ex 123", "notes", "l1", "nomatch", "lec 9"][i % 6]);
        while !a.fresh {
            assert!(start.elapsed().as_secs() < 4);

            let mut message = MSG::default();
            unsafe {
                if PeekMessageW(&mut message, a.w, WAKE, WAKE, PM_REMOVE) != 0 {
                    a.responses()
                } else {
                    std::thread::yield_now()
                }
            }
        }
        durations.push(start.elapsed());
    }
    for (name, mut v) in [("Repaint", toggles), ("Input to submission", durations)] {
        v.sort();
        println!(
            "{name} median {:?} p95 {:?} worst {:?}",
            v[v.len() / 2],
            v[v.len() * 95 / 100],
            v.last().unwrap()
        );
    }
}
