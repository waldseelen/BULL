//! Desktop-composited check of the running launcher. The test covers the primary
//! monitor with its own pattern, so captures hold no other desktop content, and
//! every pixel outside the two surfaces must equal the pattern alone.
//!
//! Needs an unlocked interactive desktop. It waits until nobody has touched the
//! keyboard or mouse for `BULL_QUIET_SECONDS` (default 15), and discards and
//! repeats a scenario as soon as someone does. `BULL_EXE` overrides the binary
//! under test, `BULL_EVIDENCE` the capture folder, `BULL_SCENARIO` a name filter.
#[path = "composition/desktop.rs"]
mod desktop;
#[path = "composition/launcher.rs"]
mod launcher;

use bull::{DOCK_TOTAL, Surface, WIDTH, surfaces};
use desktop::*;
use launcher::Launcher;
use std::path::PathBuf;

const VK_TAB: u16 = 9;
const VK_ESCAPE: u16 = 27;
const VK_RIGHT: u16 = 39;
const VK_DOWN: u16 = 40;

#[derive(Clone, Copy)]
struct Scenario {
    theme: &'static str,
    scale: f32,
    surface: Glass,
}

/// Screen-space test for "inside a surface", grown by `grow` pixels.
fn inside(shapes: &[Surface], origin: (i32, i32), scale: f32, x: i32, y: i32, grow: f32) -> bool {
    let (px, py) = ((x - origin.0) as f32 + 0.5, (y - origin.1) as f32 + 0.5);
    shapes.iter().any(|&([sx, sy, w, h], r)| {
        let (l, t) = (sx * scale - grow, sy * scale - grow);
        let (rt, b) = ((sx + w) * scale + grow, (sy + h) * scale + grow);
        let radius = (r * scale + grow).max(0.);
        if px < l || px > rt || py < t || py > b {
            return false;
        }
        let dx = (l + radius - px).max(px - (rt - radius)).max(0.);
        let dy = (t + radius - py).max(py - (b - radius)).max(0.);
        dx * dx + dy * dy <= radius * radius
    })
}

/// Pixels outside both surfaces that differ from the bare pattern.
fn leaks(base: &Frame, frame: &Frame, win: Rect) -> usize {
    let scale = (win.right - win.left) as f32 / WIDTH;
    let panel_h = (win.bottom - win.top) as f32 / scale - DOCK_TOTAL;
    let shapes = surfaces(panel_h, 8);
    let mut count = 0;
    for y in (win.top - 40).max(0)..(win.bottom + 40).min(frame.h) {
        for x in (win.left - 40).max(0)..(win.right + 40).min(frame.w) {
            if !inside(&shapes, (win.left, win.top), scale, x, y, 1.5)
                && base.at(x, y) != frame.at(x, y)
            {
                count += 1;
            }
        }
    }
    count
}

/// How much of the pattern's pixel-to-pixel detail survives in the panel's bare
/// left edge strip: near zero means blurred, the surface's transparency means not,
/// one means nothing has been drawn there.
fn detail(base: &Frame, frame: &Frame, win: Rect, rows: (f32, f32)) -> f64 {
    let scale = (win.right - win.left) as f32 / WIDTH;
    let step = |f: &Frame, x: i32, y: i32| {
        let lum = |p: u32| ((p >> 16 & 255) * 3 + (p >> 8 & 255) * 6 + (p & 255)) as i64;
        (lum(f.at(x, y)) - lum(f.at(x + 1, y))).abs()
    };
    let (mut kept, mut total) = (0i64, 0i64);
    for y in win.top + (rows.0 * scale) as i32..win.top + (rows.1 * scale) as i32 {
        for x in win.left + (3. * scale) as i32 + 1..win.left + (9. * scale) as i32 {
            kept += step(frame, x, y);
            total += step(base, x, y);
        }
    }
    kept as f64 / total.max(1) as f64
}

/// Anything that changed far from the launcher belongs to someone else (a menu, a
/// toast). Such a frame proves nothing and must not be written to disk.
fn disturbed(base: &Frame, frame: &Frame, win: Rect) -> Option<[i32; 4]> {
    let mut area: Option<[i32; 4]> = None;
    for y in (0..frame.h).step_by(2) {
        for x in (0..frame.w).step_by(2) {
            let near = x >= win.left - 96
                && x < win.right + 96
                && y >= win.top - 96
                && y < win.bottom + 96;
            if !near && base.at(x, y) != frame.at(x, y) {
                let [l, t, r, b] = area.unwrap_or([x, y, x, y]);
                area = Some([l.min(x), t.min(y), r.max(x), b.max(y)]);
            }
        }
    }
    area
}

/// Captures continuously for a moment and counts frames that show the surface at
/// `rows` translucent but not yet blurred.
fn unblurred(
    desk: &Desktop,
    base: &Frame,
    bull: &Launcher,
    rows: (f32, f32),
    millis: u128,
) -> Option<(usize, usize)> {
    let (mut sharp, mut frames) = (0, 0);
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < millis {
        let win = bull.rect();
        let frame = desk.grab(
            (win.left, win.top),
            (12. * (win.right - win.left) as f32 / WIDTH) as i32 + 2,
            win.bottom - win.top,
        )?;
        let kept = detail(base, &frame, win, rows);
        frames += 1;
        sharp += usize::from(kept > 0.15 && kept < 0.6);
    }
    Some((sharp, frames))
}

fn check(
    base: &Frame,
    frame: &Frame,
    win: Rect,
    out: &std::path::Path,
    name: &str,
    state: &str,
) -> Option<String> {
    if let Some(area) = disturbed(base, frame, win) {
        return Some(format!(
            "{name} {state}: desktop disturbed at {area:?} (left, top, right, bottom), rerun"
        ));
    }
    frame.save(&out.join(format!("{name}-{state}.png")), win, 48);
    let n = leaks(base, frame, win);
    (n != 0).then(|| format!("{name} {state}: {n} pixels outside the surfaces"))
}

/// Returns `None` when someone used the computer; nothing from that moment is kept.
fn run(s: Scenario, name: &str, out: &std::path::Path) -> Option<Vec<String>> {
    let desk = Desktop::new();
    pump(700);
    let base = desk.capture()?;
    pump(300);
    if base.differences(&desk.capture()?) != 0 {
        return Some(vec![format!("{name}: the bare pattern is not stable")]);
    }
    let mut failures = Vec::new();
    let mut bull = Launcher::start(name, s.theme, s.scale, s.surface);
    desk.behind(&bull);
    pump(900);
    let win = bull.rect();
    let empty = desk.capture()?;
    failures.extend(check(&base, &empty, win, out, name, "empty"));
    let kept = detail(&base, &empty, win, (24., 56.));
    println!(
        "{name}: window {}x{}, pattern detail kept in panel {kept:.3}",
        win.right - win.left,
        win.bottom - win.top,
    );
    // Plain alpha at 72 % keeps 0.28 of the pattern; blur and opaque keep almost none.
    let plain = matches!(s.surface, Glass::NoBlur);
    if plain != (kept > 0.15) {
        failures.push(format!("{name}: unexpected surface, detail kept {kept:.3}"));
    }
    // A click in the gap or just outside a corner must reach the window below.
    let scale = (win.right - win.left) as f32 / WIDTH;
    let gap_y = win.bottom - ((DOCK_TOTAL - 7.) * scale) as i32;
    for (what, x, y) in [
        ("gap", (win.left + win.right) / 2, gap_y),
        ("corner", win.left + 1, win.top + 1),
    ] {
        if !desk.receives(x, y) {
            failures.push(format!("{name}: the {what} blocks the pointer"));
        }
    }

    // Keyboard focus on the dock, then back to the input.
    bull.key(VK_TAB);
    pump(300);
    failures.extend(check(&base, &desk.capture()?, win, out, name, "dock"));
    bull.key(VK_ESCAPE);

    // Typed and never entered: the theme command must not run.
    bull.type_text("/t");
    let mut burst = 0;
    for _ in 0..12 {
        let live = bull.rect();
        burst = burst.max(leaks(&base, &desk.capture()?, live));
    }
    pump(400);
    failures.extend(check(
        &base,
        &desk.capture()?,
        bull.rect(),
        out,
        name,
        "theme",
    ));

    bull.key(VK_ESCAPE);
    pump(300);
    bull.type_text("ext:md");
    // A strip inside the rows that are about to appear.
    let growth = unblurred(&desk, &base, &bull, (110., 150.), 250)?;
    pump(700);
    bull.key(VK_DOWN);
    pump(300);
    let grown = bull.rect();
    failures.extend(check(&base, &desk.capture()?, grown, out, name, "list"));
    bull.key(VK_RIGHT);
    pump(300);
    failures.extend(check(&base, &desk.capture()?, grown, out, name, "action"));
    if grown.bottom - grown.top <= win.bottom - win.top {
        failures.push(format!("{name}: the result list did not grow"));
    }
    if burst != 0 {
        failures.push(format!(
            "{name}: {burst} leaked pixels while the list changed"
        ));
    }

    bull.key(VK_ESCAPE);
    pump(150);
    bull.key(VK_ESCAPE);
    pump(600);
    let left_over = base.differences(&desk.capture()?);
    if left_over != 0 {
        failures.push(format!("{name}: {left_over} pixels remain after hiding"));
    }
    if bull.visible_windows() != 0 {
        failures.push(format!("{name}: a window stays visible after hiding"));
    }

    bull.open();
    let opening = unblurred(&desk, &base, &bull, (24., 56.), 250)?;
    for (what, (sharp, frames)) in [("growth", growth), ("opening", opening)] {
        println!("{name}: {what}, {sharp} of {frames} frames translucent without blur");
        if matches!(s.surface, Glass::Blur) && sharp != 0 {
            failures.push(format!("{name}: {sharp} unblurred frames while {what}"));
        }
    }
    desk.behind(&bull);
    pump(900);
    let again = bull.rect();
    let reopened = desk.capture()?;
    failures.extend(check(&base, &reopened, again, out, name, "reopen"));
    // Blur sampling may move a few pixels inside a surface; stale content moves thousands.
    let noise = if matches!(s.surface, Glass::Blur) {
        64
    } else {
        0
    };
    if reopened.differences(&empty) > noise {
        failures.push(format!("{name}: reopening does not repeat the first frame"));
    }

    // Drag by the header: the blur must follow and the position must be saved.
    let before = bull.saved_config();
    bull.drag(&win, (60, 45));
    pump(700);
    let moved = bull.rect();
    failures.extend(check(&base, &desk.capture()?, moved, out, name, "moved"));
    // Positions are saved as whole percentages of the free travel, under 20 px here.
    let (dx, dy) = (moved.left - again.left, moved.top - again.top);
    if (dx - 60).abs() > 10 || (dy - 45).abs() > 10 {
        failures.push(format!(
            "{name}: dragged by ({dx}, {dy}) instead of (60, 45)"
        ));
    }
    if bull.saved_config() == before {
        failures.push(format!("{name}: the dragged position was not saved"));
    }

    // Number badges while Alt is held, a query longer than the field, and the
    // selected query kept across a hide.
    bull.alt(true);
    pump(300);
    failures.extend(check(&base, &desk.capture()?, moved, out, name, "alt"));
    bull.alt(false);
    bull.type_text("a long query that scrolls so the caret stays visible");
    pump(700);
    let long = bull.rect();
    failures.extend(check(&base, &desk.capture()?, long, out, name, "long"));
    bull.close();
    pump(400);
    bull.reopen();
    desk.behind(&bull);
    pump(900);
    let kept = bull.rect();
    failures.extend(check(&base, &desk.capture()?, kept, out, name, "selected"));
    Some(failures)
}

#[test]
#[ignore]
fn composition() {
    let out = std::env::var_os("BULL_EVIDENCE").map_or_else(
        || std::env::current_dir().unwrap().join("target/composition"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&out).unwrap();
    let quiet = std::env::var("BULL_QUIET_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let only = std::env::var("BULL_SCENARIO").unwrap_or_default();
    let mut failures = Vec::new();
    for theme in ["dark", "light"] {
        for scale in [0.5, 0.75, 1.0, 1.5] {
            for surface in [Glass::Blur, Glass::Solid, Glass::NoBlur] {
                let s = Scenario {
                    theme,
                    scale,
                    surface,
                };
                let kind = match surface {
                    Glass::Blur => "glass",
                    Glass::Solid => "solid",
                    Glass::NoBlur => "noblur",
                };
                let name = format!("{theme}-{}-{kind}", (scale * 100.).round() as u32);
                if !name.contains(&only) {
                    continue;
                }
                failures.extend(loop {
                    wait_until_quiet(quiet);
                    if let Some(result) = run(s, &name, &out) {
                        break result;
                    }
                    println!("{name}: interrupted by input, will retry");
                });
            }
        }
    }
    println!("Captures: {}", out.display());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
