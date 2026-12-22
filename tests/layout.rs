use bull::*;

const FHD: WorkArea = WorkArea {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1032,
};

#[test]
fn config_backward_compat_and_bounds() {
    let old = "position = 'top'\nui_scale = 0.8\n";
    let c = Config::parse(old).unwrap();
    assert_eq!(c.position_x, 50);
    assert_eq!(c.position_y, 12);
    assert_eq!(c.opacity, 92);
    assert_eq!(c.ui_scale, 0.8);

    for scale in [0.50, 0.75, 1.0, 1.50] {
        assert!(Config::parse(&format!("ui_scale = {scale}")).is_ok());
    }
    for bad in ["ui_scale = 0.49", "ui_scale = 1.51", "ui_scale = nan"] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
    for pos in ["top", "center", "bottom", "custom"] {
        assert!(Config::parse(&format!("position = '{pos}'")).is_ok());
    }
    assert!(Config::parse("position = 'left'").is_err());

    assert!(Config::parse("position_x = 0\nposition_y = 100").is_ok());
    assert!(Config::parse("position_x = 101").is_err());
    assert!(Config::parse("position_y = 101").is_err());

    for opacity in [50, 75, 100] {
        assert!(Config::parse(&format!("opacity = {opacity}")).is_ok());
    }
    assert!(Config::parse("opacity = 49").is_err());
    assert!(Config::parse("opacity = 101").is_err());
}

#[test]
fn prefs_include_layout_controls() {
    let pos = PREFS.iter().find(|p| p.1 == "position").unwrap();
    assert_eq!(pos.3, "top|center|bottom|custom");
    for key in ["position_x", "position_y", "opacity", "ui_scale"] {
        assert!(PREFS.iter().any(|p| p.1 == key), "missing {key}");
    }
}

#[test]
fn search_bar_never_jumps_when_results_change() {
    for (pos, px, py) in [
        ("top", 50, 12),
        ("center", 50, 50),
        ("bottom", 50, 100),
        ("custom", 25, 30),
        ("custom", 80, 88),
    ] {
        let c = Config {
            position: pos.into(),
            position_x: px,
            position_y: py,
            ..Config::default()
        };
        let base = place(FHD, 1.0, &c, 0, false, None);
        for rows in 1..=c.max_results {
            for notice in [false, true] {
                let p = place(FHD, 1.0, &c, rows, notice, None);
                assert_eq!(p.scale, base.scale, "{pos} rows={rows}");
                assert_eq!(p.anchor_y, base.anchor_y, "{pos} rows={rows}");
                assert_eq!(p.flip, base.flip, "{pos} rows={rows}");
                let bar_screen_y = p.y + (p.bar_y * p.scale).round() as i32;
                let total_px = (p.total_h * p.scale).ceil() as i32;
                assert!(p.y >= FHD.top + WORK_PAD as i32, "{pos} rows={rows}");
                assert!(
                    p.y + total_px <= FHD.bottom - WORK_PAD as i32,
                    "{pos} rows={rows}"
                );
                if !(pos == "center" && base.anchor_y + total_px > FHD.bottom - WORK_PAD as i32) {
                    assert_eq!(
                        bar_screen_y, base.anchor_y,
                        "{pos} rows={rows} notice={notice}"
                    );
                }
            }
        }
    }
}

#[test]
fn bottom_and_near_bottom_flip_above_with_dock_below() {
    let mut c = Config {
        position: "bottom".into(),
        ..Config::default()
    };
    let p = place(FHD, 1.0, &c, 5, false, None);
    assert!(p.flip);
    assert!(p.rows_y < p.bar_y);
    assert!(p.dock_y > p.bar_y + HEAD);
    assert!(p.y >= FHD.top + WORK_PAD as i32);
    assert!(p.y + (p.total_h * p.scale).ceil() as i32 <= FHD.bottom - WORK_PAD as i32);

    c.position = "custom".into();
    c.position_y = 85;
    let p2 = place(FHD, 1.0, &c, 4, true, None);
    assert!(p2.flip);
    assert!(p2.notice_y < p2.bar_y);
    assert_eq!(p2.dock_y, p2.bar_y + HEAD + DOCK_GAP);
}

#[test]
fn all_nine_presets_stay_in_bounds_and_roundtrip() {
    assert_eq!(POSITION_PRESETS.len(), 9);
    let secondary = WorkArea {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1040,
    };
    for &(name, px, py) in POSITION_PRESETS {
        assert_eq!(preset_xy(name), Some((px, py)));
        let c = Config {
            position: "custom".into(),
            position_x: px,
            position_y: py,
            ..Config::default()
        };
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            let p = place(secondary, dpi, &c, 4, false, None);
            assert!(p.x >= secondary.left + WORK_PAD as i32, "{name} dpi={dpi}");
            assert!(
                p.x + (WIDTH * p.scale).ceil() as i32 <= secondary.right - WORK_PAD as i32,
                "{name} dpi={dpi}"
            );
            assert!(p.y >= secondary.top + WORK_PAD as i32, "{name} dpi={dpi}");
            assert!(
                p.y + (p.total_h * p.scale).ceil() as i32 <= secondary.bottom - WORK_PAD as i32,
                "{name} dpi={dpi}"
            );
            let (rx, ry) = window_to_percent(secondary, p.scale, p.x, p.anchor_y);
            assert_eq!((rx, ry), (px, py), "{name} dpi={dpi}");
        }
    }
}

#[test]
fn adaptive_opacity_behavior() {
    let mut c = Config {
        opacity: 60,
        transparency: true,
        ..Config::default()
    };
    assert!((effective_opacity(&c, true) - 0.60).abs() < 1e-6);
    assert_eq!(effective_opacity(&c, false), 1.0);
    c.transparency = false;
    assert_eq!(effective_opacity(&c, true), 1.0);
    assert!(edge_alpha(0.50) > edge_alpha(1.0));
}
