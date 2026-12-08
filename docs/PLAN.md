# BULL Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` (recommended) or `superpowers:executing-plans` to implement this plan task-by-task. Also read `.agents/skills/rust-best-practices/SKILL.md` before writing or reviewing Rust code. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `BULL`, a pure-Rust, zero-WebView Windows notch search launcher for apps (with switch-to-running-window), indexed folders/files, inline calculator, and an embedded web-engine dock.

**Architecture:** Three-crate Cargo workspace (`bull-core` pure domain & `nucleo` catalog, `bull-win` isolated Win32/COM/Shell layer, `bull` `eframe`/`egui` binary). The window is created once at startup and toggled via `Visibility`/`FocusZone`/`SearchStatus` state machines; all I/O, walking, watching, and icon extraction run on background threads.

**Tech Stack:** Rust (edition 2024, `cargo 1.100+`), `eframe`/`egui` (`glow` + `accesskit`), `egui_extras` (`svg`), `nucleo`, `ignore`, `notify` + `notify-debouncer-full`, `windows`, `global-hotkey`, `tray-icon`, `serde`/`toml`/`serde_json`, `thiserror`, `anyhow`, `arboard`, `tracing`, `criterion`.

**Spec:** [`../SPEC.md`](../SPEC.md) · [`../ARCHITECTURE.md`](../ARCHITECTURE.md) · [`../CLAUDE.md`](../CLAUDE.md)

## Global Constraints

- Zero WebView, Electron, Tauri runtime, or HTML rendering. Zero network sockets opened by BULL.
- `#![forbid(unsafe_code)]` in `bull-core` and `bull`; all `unsafe` isolated in `bull-win` with `// SAFETY:` comments.
- Max 400 lines per `.rs` file; no `unwrap()`/`expect()` outside `main.rs` startup and tests; no `#[allow(...)]` lint suppressions.
- `flat-dense` preset only; all colors/radii/durations from `crates/bull/src/theme.rs` (zero inline hex/`Color32::from_*` outside `theme.rs`).
- Budgets (release): hotkey→paint ≤ 50 ms p95; keystroke→paint ≤ 16 ms p95; idle CPU 0.0%; hidden RAM ≤ 40 MB (20k files) / ≤ 70 MB (100k files); `bull.exe` ≤ 12 MB; matcher bench (100k paths) ≤ 8 ms.
- Scope lock: only features in `SPEC.md` are built; any new idea is appended as one line to `IDEAS.md`.

## Review Focus

1. **Turkish character folding (`ı`/`İ`/`ş`/`ğ`/`ç`/`ö`/`ü`):** Typing `bugra cikmis` or `istanbul` must match `Buğra Çıkmış` and `İstanbul` without panicking on byte-index slicing during highlight rendering. *(Pinned in Task P1)*
2. **Bare-domain vs local filename collision (`notes.md`, `main.rs`, `3.14`):** `3.14` must not be classified as a URL; `notes.md` must rank local file matches above any bare-domain URL row. *(Pinned in Task P1)*
3. **Hotkey conflict (`Alt+Space` taken by PowerToys Run):** `RegisterHotKey` failure must not crash or exit BULL; tray icon, warning tooltip/balloon, and `Show BULL` menu item must stay functional. *(Pinned in Task P3)*
4. **Multi-process & minimized running window switch (VS Code / Antigravity / UWP):** Selecting an already-running app must ignore hidden/cloaked/tool windows, restore if minimized (`IsIconic`), and bring the top Z-order window to the foreground; `Shift+Enter` must bypass switching and spawn a new instance. *(Pinned in Task P4)*
5. **Bad `config.toml` on hot reload & missing USB root (`D:\MEPHISTO` unplugged):** Invalid TOML must keep the last valid config and show a pinned `danger` row with line number; a missing root must be skipped silently without crashing or blocking other roots. *(Pinned in Task P2 & P5)*

---

### Task P0: Workspace Scaffold, Lints & Core Types

**Files:**
- Create: `Cargo.toml`
- Create: `crates/bull-core/Cargo.toml`, `crates/bull-core/src/lib.rs`, `crates/bull-core/src/error.rs`, `crates/bull-core/src/item.rs`, `crates/bull-core/src/normalize.rs`
- Create: `crates/bull-win/Cargo.toml`, `crates/bull-win/src/lib.rs`, `crates/bull-win/src/error.rs`
- Create: `crates/bull/Cargo.toml`, `crates/bull/src/main.rs`
- Create: `.gitignore`

**Interfaces:**
- Produces:
  - `bull_core::item::{ItemId, ItemKind, Target, Item, item_id(kind: ItemKind, key: &str) -> ItemId}`
  - `bull_core::normalize::fold_tr(input: &str) -> String`
  - `bull_core::error::CoreError` (`code(&self) -> &'static str`)
  - `bull_win::error::WinError` (`code(&self) -> &'static str`)

- [ ] **Step 1: Initialize git repo and workspace `Cargo.toml`**
  Configure `[workspace]` with members `crates/bull-core`, `crates/bull-win`, `crates/bull`; `[workspace.package]` edition `2024`; `[workspace.lints.clippy]` (`all = "warn"`, `pedantic = "warn"`); `[profile.release]` (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`).
- [ ] **Step 2: Write unit tests for `item_id` and `fold_tr`**
  In `crates/bull-core/src/item.rs` and `normalize.rs`:
  - `test_item_id_is_deterministic_and_case_insensitive`: same kind + `"C:\\Foo\\Bar.exe"` vs `"c:\\foo\\bar.exe"` produce identical `ItemId`; different `ItemKind` with same key produces different `ItemId`.
  - `test_fold_tr_handles_turkish_and_ascii`: `fold_tr("Buğra Çıkmış İstanbul İĞÜŞÖÇı") == "bugra cikmis istanbul igusoci"`.
- [ ] **Step 3: Implement `CoreError`, `WinError`, `Item`, `item_id` (FNV-1a 64), and `fold_tr`**
  Add `#![forbid(unsafe_code)]` to `bull-core/src/lib.rs` and `bull/src/main.rs`.
- [ ] **Step 4: Run verification gates**
  Run: `cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace`
  Expected: PASS, 0 warnings.
- [ ] **Step 5: Update `PROGRESS.md` and commit**
  Commit: `chore: scaffold BULL workspace with core types and lints`

---

### Task P1: Pure Domain Engine (`calc`, `engines`, `query`, `frecency`, `rank`, `catalog`)

**Files:**
- Create: `crates/bull-core/src/calc.rs`
- Create: `crates/bull-core/src/engines.rs`
- Create: `crates/bull-core/src/query.rs`
- Create: `crates/bull-core/src/frecency.rs`
- Create: `crates/bull-core/src/rank.rs`
- Create: `crates/bull-core/src/catalog.rs`
- Create: `crates/bull-core/benches/match.rs`

**Interfaces:**
- Consumes: `bull_core::item::*`, `bull_core::normalize::fold_tr`
- Produces:
  - `bull_core::calc::{eval(input: &str) -> Option<CalcResult>, format_number(v: f64) -> String}`
  - `bull_core::engines::{Engine, default_engines() -> Vec<Engine>, build_engine_url(engine: &Engine, query: &str) -> String, detect_url(input: &str) -> Option<UrlIntent>}`
  - `bull_core::query::{QueryIntents, classify(input: &str, path_exists: &dyn Fn(&str) -> bool) -> QueryIntents}`
  - `bull_core::frecency::{FrecencyEntry, FrecencyStore, record(&mut self, id: ItemId, now: i64), score(&self, id: ItemId, now: i64) -> f64, prune(&mut self, now: i64)}`
  - `bull_core::rank::{Candidate, RankedItem, rank(candidates: &[Candidate], query_folded: &str, now: i64, frecency: &FrecencyStore, weights: &SourceWeights) -> Vec<RankedItem>}`
  - `bull_core::catalog::{Catalog, MatchHit}` wrapping `nucleo::Nucleo<Item>`

- [ ] **Step 1: Write failing tests covering `SPEC.md` §3.3–§5 and Review Focus #1–#2**
  - `calc`: `test_eval_precedence_and_turkish_comma` (`"12*7+3"` → `"91"`, `"0,1+0,2"` → `"0.3"`, `"sqrt(9)+2^3"` → `"11"`), `test_eval_rejects_plain_number_and_div_zero` (`"7"` → `None`, `"1/0"` → `None`).
  - `engines`: `test_default_engines_match_logs_urls` (all 8 engines), `test_build_engine_url_empty_opens_home_and_encodes_turkish` (`""` → `home`, `"buğra c++ & rust"` → `%20`, `%2B`, `%26`, UTF-8 percent-encoded), `test_detect_url_guards_numbers_and_bare_domains` (`"3.14"` → `None`, `"v1.2"` → `None`, `"https://example.com"` → `Explicit`, `"notes.md"` → `Bare`).
  - `frecency`: `test_frecency_half_life_seven_days` (at `now + 7*86400`, score decays by 0.5 within `1e-6`), `test_prune_drops_below_0_01`.
  - `rank`: `test_rank_tie_breaks_shorter_then_alpha`, `test_rank_respects_source_priority_and_exact_bonus`.
  - `catalog`: `test_catalog_turkish_folding_matches_mt2_cikmislar` (`"247 cikmis"` finds `MEPHISTO/5_EEE/EEE 247/MT2_Cikmislar.md` with valid char indices).
- [ ] **Step 2: Run tests to verify failure**
  Run: `cargo test -p bull-core`
  Expected: FAIL (missing modules).
- [ ] **Step 3: Implement `calc`, `engines`, `query`, `frecency`, `rank`, `catalog`**
  - Pratt parser in `calc.rs` (no `evalexpr` bloat).
  - `catalog.rs` stores folded haystack column for `nucleo` while keeping original `Item` intact.
- [ ] **Step 4: Add `criterion` benchmark `benches/match.rs` with 100k synthetic paths**
  Run: `cargo test -p bull-core; cargo bench -p bull-core -- --quick`
  Expected: All unit tests PASS; 100k query latency ≤ 8 ms.
- [ ] **Step 5: Update `PROGRESS.md` and commit**
  Commit: `feat(core): implement calculator, web engines, frecency, ranking, and nucleo catalog`

---

### Task P2: Configuration Schema & Validation

**Files:**
- Create: `crates/bull-core/src/config.rs`
- Create: `crates/bull/src/config_watch.rs`
- Create: `crates/bull/src/history.rs`

**Interfaces:**
- Consumes: `bull_core::engines::{Engine, default_engines}`, `bull_core::frecency::FrecencyStore`
- Produces:
  - `bull_core::config::{Config, ThemeMode, Accent, ReducedMotion, SourcesConfig, WebConfig, ConfigError, parse_and_validate(toml_str: &str) -> Result<Config, ConfigError>, default_toml() -> String}`
  - `bull::config_watch::{ConfigHandle, ConfigReloadEvent}`
  - `bull::history::{load_history(path: &Path) -> FrecencyStore, save_history_atomic(path: &Path, store: &FrecencyStore) -> Result<(), CoreError>}`

- [ ] **Step 1: Write failing tests covering `SPEC.md` §9 and Review Focus #5**
  - `test_default_toml_parses_and_validates`
  - `test_invalid_engine_url_or_missing_placeholder_returns_error_with_code` (`http://` rejected, missing `{q}` rejected, duplicate `id` rejected)
  - `test_bad_toml_reports_line_number_and_preserves_previous_config`
  - `test_clamped_ranges_validate` (`ui_scale` 0.8..=1.5, `max_results` 4..=12)
  - `test_history_atomic_roundtrip` (writes `.tmp` then renames; corrupt JSON falls back to empty store without panic)
- [ ] **Step 2: Implement `config.rs`, `config_watch.rs` (debounced `notify` on `%APPDATA%\BULL\config.toml`), and `history.rs`**
- [ ] **Step 3: Run tests**
  Run: `cargo test --workspace`
  Expected: PASS.
- [ ] **Step 4: Update `PROGRESS.md` and commit**
  Commit: `feat(config): add config schema validation, hot-reload watcher, and atomic history store`

---

### Task P3: Native Window Shell, Theme, Tray, Single-Instance & Hotkey

**Files:**
- Create: `crates/bull-win/src/instance.rs`, `crates/bull-win/src/display.rs`, `crates/bull-win/src/foreground.rs`, `crates/bull-win/src/system.rs`, `crates/bull-win/src/autostart.rs`
- Create: `crates/bull/build.rs`
- Create: `crates/bull/src/theme.rs`, `crates/bull/src/fonts.rs`, `crates/bull/src/visibility.rs`, `crates/bull/src/focus.rs`, `crates/bull/src/hotkey.rs`, `crates/bull/src/tray.rs`, `crates/bull/src/app.rs`
- Create: `crates/bull/src/ui/bar.rs`, `crates/bull/src/ui/dock.rs`, `crates/bull/src/ui/list.rs`, `crates/bull/src/ui/footer.rs`
- Modify: `crates/bull/src/main.rs`
- Copy: 8 engine SVGs from `C:\Users\HP\Projects\LOGS\components\bookmarks\BookmarkSearchRow.tsx` into `assets/engines/*.svg`
- Add: Inter & JetBrains Mono fonts into `assets/fonts/`

**Interfaces:**
- Consumes: `bull_core::config::Config`, `bull_core::engines::Engine`
- Produces:
  - `bull_win::instance::{SingleInstance, acquire_or_signal() -> Result<Option<SingleInstance>, WinError>}`
  - `bull_win::display::{MonitorRect, monitor_under_cursor() -> Result<MonitorRect, WinError>}`
  - `bull_win::foreground::force_foreground(hwnd: isize) -> Result<(), WinError>`
  - `bull_win::system::animations_enabled() -> bool`
  - `bull_win::autostart::sync_autostart(enabled: bool, exe_path: &Path) -> Result<(), WinError>`
  - `bull::theme::Theme::{dark(accent: Accent) -> Self, light(accent: Accent) -> Self}`
  - `bull::visibility::Visibility`, `bull::focus::FocusZone`

- [ ] **Step 1: Write unit tests for `Visibility` and `FocusZone` state machines and `Theme` constructors**
  - `test_visibility_toggle_never_gets_stuck` (Hidden → Showing → Hiding → Showing → Shown → Hiding → Hidden)
  - `test_focus_tab_cycles_input_and_dock_and_esc_returns_to_input`
  - `test_reduced_motion_zeroes_all_durations`
- [ ] **Step 2: Implement `bull-win` lifecycle/display/foreground/autostart modules**
  Every `unsafe` block gets a `// SAFETY:` comment. Set `WS_EX_TOOLWINDOW` so BULL does not appear in Alt+Tab or Taskbar.
- [ ] **Step 3: Implement `Theme` (`flat-dense`), `fonts.rs`, `hotkey.rs` (non-fatal on conflict — Review Focus #3), `tray.rs`, and `ui/{bar,dock,list,footer}.rs`**
  - Notch position: centered on `monitor_under_cursor()`, `y = work_area.top + 12`, width `min(680, work_area.width * 0.9)`.
  - Embedded SVGs for all 8 dock engines at 75% opacity rest, 100% hover/focus, 95% active scale, 2 px focus ring.
  - AccessKit roles wired for search box, list box, list options, and dock toolbar buttons.
- [ ] **Step 4: Run verification gates + inline color grep gate**
  Run: `cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace; cargo build --release -p bull`
  And run the `theme.rs` grep gate from `CLAUDE.md` §8 (expect 0 hits).
  Manual check: press `Alt+Space`, verify smooth notch slide-in, 0.0% idle CPU when hidden, and tray `Show BULL` works even if `Alt+Space` is occupied.
- [ ] **Step 5: Update `PROGRESS.md` and commit**
  Commit: `feat(app): build frameless notch shell, flat-dense theme, web dock, tray, and hotkey`

---

### Task P4: Windows Apps Indexer, Running-Window Switcher & Launcher

**Files:**
- Create: `crates/bull-win/src/apps.rs`, `crates/bull-win/src/launch.rs`, `crates/bull-win/src/windows.rs`, `crates/bull-win/src/icons.rs`
- Create: `crates/bull/src/index/mod.rs`, `crates/bull/src/index/apps.rs`, `crates/bull/src/icons.rs`, `crates/bull/src/results.rs`, `crates/bull/src/actions.rs`
- Modify: `crates/bull/src/app.rs`

**Interfaces:**
- Consumes: `bull_core::catalog::Catalog`, `bull_core::rank::rank`, `bull_core::frecency::FrecencyStore`
- Produces:
  - `bull_win::apps::{AppEntry, enumerate_apps() -> Result<Vec<AppEntry>, WinError>}` (via `FOLDERID_AppsFolder`)
  - `bull_win::windows::{RunningWindow, find_running_window(aumid: Option<&str>, exe_path: Option<&Path>) -> Option<RunningWindow>, switch_to_window(hwnd: isize) -> Result<(), WinError>}`
  - `bull_win::launch::{open_target(target: &Target, as_admin: bool) -> Result<(), WinError>, reveal_in_explorer(path: &Path) -> Result<(), WinError>}`
  - `bull_win::icons::extract_icon_rgba(target: &Target, size: u32) -> Result<(u32, u32, Vec<u8>), WinError>`

- [ ] **Step 1: Write unit & integration tests (Review Focus #4)**
  - `test_apps_exclude_globs_filter_uninstallers_and_readmes`
  - `test_results_merge_order` (calc → path → explicit URL → ranked items → bare URL → web fallback)
  - `test_action_routing_keys` (`Enter` switches when running, `Shift+Enter` forces new instance, `Ctrl+Shift+Enter` passes `as_admin = true`, `Ctrl+O` reveals, `Ctrl+Shift+C` copies path)
  - `#[ignore]` live Windows test `test_enumerate_apps_returns_entries_under_300ms`
- [ ] **Step 2: Implement `apps.rs`, `windows.rs` (AUMID property store first, then normalized exe path, skipping cloaked/tool/owned windows, restoring if `IsIconic`), `launch.rs`, and `icons.rs` (`IShellItemImageFactory` + disk cache in `%LOCALAPPDATA%\BULL\icons\`)**
- [ ] **Step 3: Wire `results.rs`, `actions.rs`, and `Running` badge into `ui/list.rs`**
  Record `tracing` spans `apps_indexed`, `show_latency`, `query_to_paint`.
- [ ] **Step 4: Run verification gates**
  Run: `cargo test --workspace; cargo test -p bull-win -- --ignored --nocapture`
  Manual check: open Antigravity or Notepad, minimize it, search in BULL, confirm `Running` badge appears, press `Enter` → window restores and focuses; press `Shift+Enter` → new instance launches.
- [ ] **Step 5: Update `PROGRESS.md` and commit**
  Commit: `feat(apps): enumerate AppsFolder, switch to running windows, and extract icons`

---

### Task P5: Parallel Folder Indexer & Live Watcher

**Files:**
- Create: `crates/bull/src/index/files.rs`, `crates/bull/src/index/watch.rs`
- Modify: `crates/bull/src/index/mod.rs`, `crates/bull/src/app.rs`

**Interfaces:**
- Consumes: `bull_core::config::FilesSourceConfig`, `bull_core::catalog::Catalog`
- Produces:
  - `bull::index::files::walk_roots(cfg: &FilesSourceConfig, injector: Injector, cancel: Arc<AtomicBool>) -> WalkSummary`
  - `bull::index::watch::RootWatcher` (debounced 500 ms `notify`, plus 60 s retry loop for missing roots)

- [ ] **Step 1: Write tests covering `SPEC.md` §3.2 and Review Focus #5**
  - `test_walker_respects_excludes_max_depth_and_max_entries_cap`
  - `test_walker_skips_missing_root_without_failing_valid_roots`
  - `test_watcher_adds_and_removes_file_incrementally` (tempdir)
- [ ] **Step 2: Implement `files.rs` (`ignore::WalkParallel`, `respect_gitignore = false`, hidden skipped) and `watch.rs` (500 ms debounce + Start Menu watcher for app refresh)**
  When `max_entries` is hit, stop walking, log warning, and update tray tooltip to `BULL — file index capped at N`.
- [ ] **Step 3: Wire `BULL: Reindex`, `BULL: Settings`, `BULL: Quit` internal commands**
- [ ] **Step 4: Run verification gates**
  Run: `cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace`
  Manual check: index `C:\Users\HP\Projects` and `D:\MEPHISTO`, search `247 mt2`, create a new file in an indexed folder and confirm it appears within 1 s, delete it and confirm stale-file handling removes it cleanly.
- [ ] **Step 5: Update `PROGRESS.md` and commit**
  Commit: `feat(files): add parallel folder indexer, live watcher, and internal commands`

---

### Task P6: Packaging, Brand Icon, Budgets & `v1.0.0` Release

**Files:**
- Create: `assets/logo/bull.svg`, `assets/logo/bull.ico` (from user's selected logo concept)
- Modify: `crates/bull/build.rs` (embed `bull.ico` + PerMonitorV2 DPI `asInvoker` manifest)
- Modify: `crates/bull/src/tray.rs` (embed `bull.ico`)
- Modify: `PROGRESS.md`, `SPEC.md` (flip verified sections to `Implemented`)

- [ ] **Step 1: Trace chosen logo concept to `bull.svg` and generate multi-size `bull.ico` (`16..256` px)**
- [ ] **Step 2: Wire `winresource` in `build.rs` and release panic hook → `%LOCALAPPDATA%\BULL\logs\bull.log`**
- [ ] **Step 3: Measure every budget in `CLAUDE.md` §7 on `target\release\bull.exe`**
  Record raw numbers in `PROGRESS.md`:
  - `show_latency` p95 ≤ 50 ms (20 toggles)
  - `query_to_paint` p95 ≤ 16 ms
  - `apps_indexed` ≤ 300 ms
  - `files_indexed` (100k) ≤ 3 s
  - Hidden idle CPU = 0.0% (60 s)
  - Hidden private working set ≤ 40 MB (20k) / ≤ 70 MB (100k)
  - `bull.exe` size ≤ 12 MB
  - `cargo bench -p bull-core` ≤ 8 ms
- [ ] **Step 4: Run Manual QA Checklist (§QA below)**
- [ ] **Step 5: Update `PROGRESS.md` and commit**
  Commit: `release: package BULL v1.0.0 with icon, manifest, and verified budgets`

---

## §QA — Manual Verification Checklist (required before closing UI phases & `v1.0.0`)

- [ ] **Preset & theme:** Both dark (`#0a0a0d`) and light (`#ffffff`) modes render cleanly; zero inline color grep hits; accent `#22c55e` appears only as state signal.
- [ ] **Keyboard-only flow:** Open via `Alt+Space`, navigate rows (`↓/↑`, `Ctrl+J/K`), `Tab` into dock, `←/→` across all 8 engines (tooltip + 2 px focus ring visible on each), `Shift+Tab` back, `Ctrl+1..8` direct launch, `Esc` clears text then hides.
- [ ] **Accessibility:** Enable Windows Narrator; verify search box, selected row (`"<title>, <kind>[, running]"`), and dock buttons are announced accurately.
- [ ] **Reduced motion:** Toggle Windows "Show animations" off (and `reduced_motion = "on"`); confirm all slide/fade/press animations drop to 0 ms.
- [ ] **Multi-monitor & DPI:** Move cursor across monitors with different DPI scales (e.g. 100% and 125%/150%); confirm notch centers on the active monitor 12 px below work-area top with crisp text and icons.
- [ ] **Running-window switch:** Test with Antigravity, VS Code, Chrome, and a Store app — both backgrounded and minimized. Confirm `Enter` focuses and `Shift+Enter` spawns new.
- [ ] **Resilience:** Save invalid `config.toml` → pinned `danger` row with line number, app keeps running. Unplug USB root → skipped cleanly. Launch second `bull.exe` → shows first window and exits 0.
