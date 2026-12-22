# Implementation ledger

## 2026-12-22 — BULL v1.1.1: launcher composition
- Cause of the v1.1.0 grey rectangle: the backdrop window used a DWM system backdrop. It is never active, so DWM painted the solid fallback over its whole rectangle, ignoring the window region. Canvas captures and DWM attribute checks could not see it. `tests/composition.rs` reproduced it on the shipped v1.1.0 EXE (glass scenarios leaked, `transparency = false` scenarios did not).
- Fix: composition host-backdrop visuals clipped to the two rounded surfaces. Also refined surfaces, type floors at small scales, ellipsis, caret scrolling, selection, row actions and icon downsampling.
- Windows 11 x64, build 26200, one 1920×1080 monitor. `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets -- -D warnings` exited 0. `cargo test --locked`: 30 passed. The isolated native_profile and instance tests and the release search benchmark passed (ranking p50 1.20 ms, p95 1.97 ms).
- Release EXE: `dist/BULL.exe`, 7,531,520 bytes, SHA256 `8BEBF60DDDB85EC7469883089AD421E151D49BDB8E663EC2312072AC5B48F9A4`.
- Composition matrix on a build before the last small-scale text, badge and selection-strength edits: 24 scenarios (dark and light; 50, 75, 100 and 150 %; blur, solid, forced no-blur). No pixel outside the surfaces changed and nothing remained after hiding. One scenario (light 100 % blur) differed in 8 pixels inside the dock between first show and reopen; it passed twice on rerun. The reopen check now allows 64 blurred pixels.
- Composition matrix on the release EXE: stopped at the owner's request after 11 of 24 scenarios (dark only), so its assertions were not reported. Logged frame counts: with blur, one of 37 frames captured while opening at 75 % was translucent and not yet blurred; none during list growth.
- Idle, measured before the last layout edits: 0 ms CPU over 30 s both visible and hidden; private working set 8.5 MB (v1.1.0: 7.4 MB).
- Not tested: real Windows 10 (fallback was forced with `BULL_TEST_NO_BLUR`), the system transparency toggle, energy saver, remote sessions, multiple monitors.

## 2026-12-22 — BULL v1.1.0
- Dock reorder actions persist IDs, preserve selection, and remove stale order entries when deleting a custom engine. The launcher uses native acrylic where supported, thin outlines, category labels and keyboard-selectable action icons.
- Windows 11 x64, build 26200. A live isolated profile reported DWM backdrop type 3 while visible and no visible backdrop after hiding. Ctrl+Down changed the first two engine IDs on disk and Move up restored them. Checked native light and dark frames at 50%, 100%, and 150% requested scale.
- `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo build --release --locked` exited 0.
- `cargo test --locked` passed 29 tests. The isolated native_profile and instance suites and the release search performance test passed separately (32 total).
- `cargo test --release --locked --test search performance -- --ignored --nocapture` measured ranking only across 200,000 synthetic paths. Median 1.2661 ms, p95 2.2452 ms. This excludes rendering and disk traversal.
- Physical multi-monitor behavior and older Windows backdrop fallback were not tested in this pass.
## 2026-12-22 — Native Windows launcher handoff
- Preserve the previous main tip as legacy. Exclude generated test profiles and local build outputs.
- Settings now save on form exit or slider release. Win+Space is opt-in.
- cargo fmt --all -- --check, cargo clippy --locked --all-targets -- -D warnings and cargo build --release --locked exited 0.
- cargo test --locked passed 29 tests. The isolated native_profile and instance tests passed separately. The search benchmark was not rerun.
## 2026-12-21 — First local build
Plan: docs/superpowers/plans/2026-12-21-bull-implementation.md
- Isolated, initially unversioned project. No existing Git branch, base commit or worktree. Keep verification here without making commits.
- Shared contracts: settings feed keys, search and actions. Catalog identities feed ranking, switching, pins and learning. Focus state routes keys before commands. Tests isolate OS effects.
- Approved addition: a keyboard-accessible Keybindings page for global and context-specific actions.

## 2026-12-21 — Release acceptance (Task 10)
Machine: Windows 11 Pro 10.0.26200 (25H2), AMD Ryzen 5 7640HS, 12 logical processors. Toolchain: Rust 1.100.1, windows-gnu.

### Gates
| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --locked --all-targets -- -D warnings` | exit 0, no `allow` attributes in the tree |
| `cargo test --locked --all-targets` (debug) | 18 passed, 0 failed, 3 ignored (interactive) |
| `cargo test --locked --release` | 18 passed, 0 failed, 3 ignored (interactive) |
| `cargo test --release --test instance -- --ignored` | ok: second activation reuses first window, first typed character kept |
| `acceptance::native_profile` (ignored, isolated profile) | ok: 76 AppsFolder apps, 9 Settings categories, alias save/reload, invalid config not overwritten, external edit reload + `last-good.toml`, live file add/remove, `cd Pro`+Tab → `cd Projects\`, stale Enter rejected, `/sd 5` click deferred, dark theme frame captured |
| `cargo build --locked --release` | exit 0 |

### Performance (release binary)
| Metric | Target | Measured |
|---|---:|---:|
| Hidden CPU, 5 min, 1,000-file root | ≤ 0.1 % | 0.0035 % (302 s) |
| Hidden private working set, 1,000 files | < 30 MB | 5.3 MB (peak working set incl. shared 39.5 MB) |
| Ranking only, 200,000 entries, p95 | — | 8.8 ms |
| Input → frame submission, 200,000 entries, 1,000 edits | p95 < 16 ms | median 8.1 ms, p95 12.8 ms, worst 24.6 ms |
| Repaint, 200 draws | — | median 2.4 ms, p95 4.0 ms, worst 5.7 ms |
| Private working set, 200,000 real indexed files (`tests/scale.ps1`) | < 100 MB | 53.3 MB (commit 60.7 MB; transient peak working set incl. shared 106.1 MB); index built in 1.2 s, last file searchable |
| Hotkey receipt → window visible (frame drawn before `ShowWindow`), 200 toggles, 200,000 files | p95 < 50 ms | median 2.2 ms, p95 3.3 ms, worst 9.5 ms |

### Distribution
`dist/BULL.exe`, 7,134,208 bytes, SHA256 `82536BB2A65E61D82AF9163223525BDE8E363F1C919FDBAFFD0002002011D1A5` (identical to `target/release/bull-native.exe`). Launched from a clean folder outside the source tree by `tests/idle.ps1`.

### Known gaps (not verified)
- Latency is measured to DWM submission / window visibility, not to the presented frame on the monitor; no Windows trace was taken. Hotkey timing posts `WM_HOTKEY` directly, so OS key-to-message delay is excluded.
- Sleep/resume, Explorer restart (tray recovery), high-DPI and multi-monitor, network-path Enter and full keyboard-only Settings walkthrough checked only by code path, not live.
- Network activity during idle not captured with a monitor (the binary has no HTTP client).

### Live install
- Installed `dist/BULL.exe` to `%LOCALAPPDATA%\Programs\BULL\BULL.exe`. Previous `%APPDATA%\BULL\config.toml` backed up as `config.pre-v0.1.0.toml`. First launch rewrote the stale `HKCU\...\Run\BULL` value (it pointed at the missing `target\release\bull.exe`) to the installed path with `--hidden`.

### Fix: tray clicks ignored
- Cause: Explorer delivers the tray callback as a sent message straight to the window procedure; BULL only handled it in the queued loop. Repro on the live build: `SendNotifyMessage` right-click opened no menu, `PostMessage` did.
- Fix: the window procedure re-posts the tray callback as `NOTIFY` (`WM_APP + 9`); `WM_NULL` posted after `TrackPopupMenu`.
- Verified: `cargo test --release --test instance -- --ignored` now sends left and right tray clicks via `SendNotifyMessage` (window shows, menu opens). fmt, Clippy `-D warnings` and `cargo test --all-targets` exit 0. Live installed build: right-click opens the menu.
