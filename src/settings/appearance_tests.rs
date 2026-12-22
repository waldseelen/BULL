use super::*;

#[test]
fn defaults_and_presets_share_layout_source_of_truth() {
    let d = Config::default();
    let st = AppearanceState::default();
    assert_eq!(st.position, d.position);
    assert_eq!((st.pos_x, st.pos_y), (50, 12));
    assert_eq!((st.pos_x as usize, st.pos_y as usize), effective_xy(&d));
    assert_eq!(st.opacity, d.opacity as i32);
    assert_eq!(st.scale_pct, 100);
    assert_eq!(st.active_preset(), None);

    for (idx, &(_id, x, y)) in POSITION_PRESETS.iter().enumerate() {
        let mut s = AppearanceState::default();
        s.set_preset(idx);
        let applied = s.apply_to(&d).unwrap();
        assert_eq!(effective_xy(&applied), (x, y), "preset {idx}");
        assert_eq!(s.active_preset(), Some(idx), "preset {idx}");

        let mut reloaded = AppearanceState::default();
        reloaded.sync_from(&applied);
        assert_eq!((reloaded.pos_x as usize, reloaded.pos_y as usize), (x, y));
        assert_eq!(reloaded.active_preset(), Some(idx));
    }
}

#[test]
fn legacy_named_positions_sync_and_preserve_unrelated_settings() {
    for (name, expected_xy) in [
        ("top", (50, 12)),
        ("center", (50, 50)),
        ("bottom", (50, 100)),
    ] {
        let base = Config {
            position: name.into(),
            position_x: 77,
            position_y: 88,
            hotkey: "Ctrl+Shift+Space".into(),
            retain_seconds: 42,
            max_results: 10,
            ..Config::default()
        };
        let mut st = AppearanceState::default();
        st.sync_from(&base);
        assert_eq!(
            (st.pos_x as usize, st.pos_y as usize),
            expected_xy,
            "legacy {name}"
        );
        st.set_slider(SliderKind::Scale, 65);
        st.set_slider(SliderKind::Opacity, 74);
        let next = st.apply_to(&base).unwrap();
        assert_eq!(next.hotkey, "Ctrl+Shift+Space");
        assert_eq!(next.retain_seconds, 42);
        assert_eq!(next.max_results, 10);
        assert!((next.ui_scale - 0.65).abs() < 1e-6);
        assert_eq!(next.opacity, 74);
        assert_eq!(effective_xy(&next), expected_xy);
    }
}

#[test]
fn reset_matches_config_default_and_preserves_focus() {
    let mut st = AppearanceState {
        focus: Some(AppFocus::Reset),
        ..AppearanceState::default()
    };
    st.set_slider(SliderKind::Scale, 55);
    st.set_slider(SliderKind::Opacity, 60);
    st.set_preset(0);
    st.transparency = false;
    st.theme = "dark".into();
    st.reset_defaults();

    assert_eq!(st.focus, Some(AppFocus::Reset));
    let out = st.apply_to(&Config::default()).unwrap();
    assert_eq!(out, Config::default());
}

#[test]
fn keyboard_tab_arrows_and_activate_flow() {
    let mut st = AppearanceState {
        focus: Some(AppFocus::Scale),
        ..AppearanceState::default()
    };
    // Shift+Tab from first control exits to previous native control.
    assert_eq!(st.handle_key(9, true), KeyOutcome::ExitPrev);
    assert_eq!(st.focus, None);

    // Re-enter at Scale and adjust with arrows.
    st.focus = Some(AppFocus::Scale);
    assert_eq!(st.handle_key(37, false), KeyOutcome::Preview);
    assert_eq!(st.scale_pct, 95);
    assert_eq!(st.handle_key(39, false), KeyOutcome::Preview);
    assert_eq!(st.scale_pct, 100);

    // Walk full tab sequence to Reset and exit forward.
    for expected in [
        AppFocus::Transparency,
        AppFocus::Opacity,
        AppFocus::PosX,
        AppFocus::PosY,
        AppFocus::Preset(0),
    ] {
        assert_eq!(st.handle_key(9, false), KeyOutcome::Redraw);
        assert_eq!(st.focus, Some(expected));
    }

    // Move right and down inside the 3x3 preset grid, then activate with Enter.
    assert_eq!(st.handle_key(39, false), KeyOutcome::Redraw);
    assert_eq!(st.handle_key(40, false), KeyOutcome::Redraw);
    assert_eq!(st.focus, Some(AppFocus::Preset(4)));
    assert_eq!(st.handle_key(13, false), KeyOutcome::Preview);
    assert_eq!((st.pos_x, st.pos_y), (50, 50));

    // Step through Theme, Accent, Motion, Reset and exit.
    assert_eq!(st.handle_key(9, false), KeyOutcome::Redraw);
    assert!(matches!(st.focus, Some(AppFocus::Theme(_))));
    assert_eq!(st.handle_key(39, false), KeyOutcome::Redraw);
    assert_eq!(st.handle_key(32, false), KeyOutcome::Preview);
    assert_eq!(st.theme, "light");

    assert_eq!(st.handle_key(9, false), KeyOutcome::Redraw);
    assert!(matches!(st.focus, Some(AppFocus::Accent(_))));
    assert_eq!(st.handle_key(9, false), KeyOutcome::Redraw);
    assert!(matches!(st.focus, Some(AppFocus::Motion(_))));
    assert_eq!(st.handle_key(9, false), KeyOutcome::Redraw);
    assert_eq!(st.focus, Some(AppFocus::Reset));
    assert_eq!(st.handle_key(9, false), KeyOutcome::ExitNext);
    assert_eq!(st.focus, None);
}
