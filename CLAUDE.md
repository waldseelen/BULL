# CLAUDE.md — BULL Binding Rules

BULL is a keyboard-first Windows launcher written in pure Rust. One hotkey opens a notch-style search bar that finds apps and files, does quick math, and sends the query to web engines through a dock of icons inside the bar.

This file holds rules only. Behavior lives in `SPEC.md`, structure in `ARCHITECTURE.md`, traps in `MEMORY.md`, dates and gate results in `PROGRESS.md`, and the build order in `docs/PLAN.md`.

---

## 0. Read Order (every session)

1. This file, in full.
2. `ARCHITECTURE.md` → `SPEC.md` → `MEMORY.md` → `PROGRESS.md` (top entry) → `docs/PLAN.md` (current phase only).
3. Global constitution: `D:\BRAINV\brain\CODE.md` plus the modules `rules/systems-hw.md` (Rust/Win32), `rules/design-visual.md`, and `design/platforms/rust.md`.
4. Project skill: `.agents/skills/rust-best-practices/SKILL.md`. Read it before writing or reviewing any `.rs` file.

---

## 1. Scope Lock (anti-ADHD guardrail)

BULL v1 does exactly five things:

1. Global hotkey → animated notch search bar.
2. Search Windows apps (Start menu + Store apps). If the app is already running, bring its window to the front.
3. Search files and folders under configured roots.
4. Inline calculator.
5. Web dock: engine icons inside the bar open the engine's home page, or the typed query on that engine.

**Hard non-goals for v1:** plugins or extension APIs, scripting runtimes, WebView/Electron/Tauri or any HTML renderer, network calls made by BULL itself, telemetry, auto-update, cloud sync, LOGS integration, clipboard history, window switcher, file content search, AI features, a settings GUI.

**Idea parking rule:** any new idea goes to `IDEAS.md` as one line and is not touched until `v1.0.0` is tagged. Adding a feature that is not in `SPEC.md` requires explicit approval and a `SPEC.md` change first.

---

## 2. Approval Protocol

Follows the global 2-tier gate (`CODE.md` §1). Writes, dependency additions, builds that change artifacts, and any `git commit/push` require explicit approval (`başla`, `uygula`, `onaylıyorum`). Approval covers only the current `docs/PLAN.md` phase. Never run `git rm`.

---

## 3. Architecture Invariants

1. **Three crates, one direction:** `bull` (app) → `bull-win` → `bull-core`. `bull-core` never depends on the others.
2. **`bull-core` is pure.** No Win32, no UI, no filesystem walking, no clocks. `#![forbid(unsafe_code)]`. Time is passed in as `now: i64` (unix seconds).
3. **All `unsafe` lives in `bull-win`.** Every `unsafe` block has a `// SAFETY:` comment that names the invariant. `bull` and `bull-core` use `#![forbid(unsafe_code)]`.
4. **The UI thread never blocks.** No disk I/O, no Win32 enumeration, no icon extraction, no process spawning that waits, and no sleeping on the UI thread. Background work talks to the UI through channels plus `egui::Context::request_repaint()`.
5. **Zero network.** BULL never opens a socket. Web results are handed to the default browser through `ShellExecuteW`. Brand icons are embedded at compile time, so there is no favicon fetching.
6. **Launch only what is known.** BULL launches only indexed items, existing paths, or validated `http`/`https` URLs, always through `ShellExecuteW` with an explicit verb. Never build a `cmd.exe` command line from user text.
7. **Disabled source = zero side effects.** A source with `enabled = false` does no walking, no watching, and no icon extraction.
8. **State machines, not flags.** Window visibility, keyboard focus zone, and search status are each one `enum` (see `SPEC.md` §6). Parallel booleans such as `is_visible` + `is_animating` are forbidden.
9. **Stable IDs.** Item IDs use the in-house FNV-1a 64 hash (`bull_core::item::item_id`). Never use `std::collections::hash_map::DefaultHasher` or `RandomState` for anything that gets persisted.

---

## 4. Coding Rules

1. Maximum 400 lines per source file. Split by responsibility before that limit.
2. No `unwrap()` / `expect()` outside `main.rs` startup and tests. Use `?` and typed errors.
3. Library crates (`bull-core`, `bull-win`) use `thiserror` enums with a stable `code()` string. `anyhow` is allowed only in the `bull` binary's top level.
4. `cargo clippy --workspace --all-targets -- -D warnings` must be clean. No `#[allow(...)]` added to silence a lint; fix the code instead.
5. Prefer `&str` / `&Path` / `&[T]` parameters. No `.clone()` inside per-keystroke or per-frame hot paths unless a comment justifies it.
6. Comments explain *why*. `TODO`s carry an ID: `// TODO(P5-watch): ...`.
7. Deliberate shortcuts are tagged: `// shortcut: <limit>, <when to upgrade>`.
8. Dependencies: only the crates listed in `ARCHITECTURE.md` §4. Adding one requires approval and an `ARCHITECTURE.md` update in the same change.

---

## 5. Visual Rules

- **Declared preset: `flat-dense`** (`D:\BRAINV\brain\design\presets\flat-dense.md`, sourced from LOGS). Dark mode first; light mode is a second `Theme` constructor.
- **Accent: green `#22c55e`**, used only for state (selection marker, focus ring, intent signal). The accent is configurable to the preset's alternates.
- All colors, radii, durations, and font sizes come from `bull::theme::Theme`. A hex literal or `Color32::from_*` call outside `theme.rs` is a defect (grep gate in §8).
- **Documented exception:** third-party brand glyphs in the web dock keep their brand colors, as in LOGS. They are content, not UI chrome, and they render at reduced opacity until hovered or focused.
- Motion: 150–300 ms, opacity and translate only, `ease-enter = cubic-bezier(.32,.72,0,1)`. No idle animation. Reduced motion sets every duration to 0.

---

## 6. Accessibility Floor

1. Every feature is reachable by keyboard alone. The mouse is optional.
2. A visible 2 px focus ring appears on the input, every dock button, and the selected row while keyboard focus is in the list.
3. Selection is never shown by color alone: a selected row gets a fill and a 2 px left marker.
4. AccessKit stays enabled (eframe `accesskit` feature). Rows expose name, kind, and "running" state, and Narrator must read the selected row.
5. `text-muted` and `text-subtle` meet WCAG AA on `surface` (preset values satisfy this; do not darken them).
6. Reduced motion defaults to the Windows "Show animations" setting, and the config can override it.

---

## 7. Performance Budgets (release build, hard gates)

| Metric | Budget | How it is measured |
| :--- | :--- | :--- |
| Hotkey press → first visible frame | ≤ 50 ms p95 | `tracing` span `show_latency`, 20 samples |
| Keystroke → results painted (100k items) | ≤ 16 ms p95 | `tracing` span `query_to_paint` |
| App index ready after launch | ≤ 300 ms | `tracing` span `apps_indexed` |
| File index, 100k entries | ≤ 3 s, UI never stalls | `tracing` span `files_indexed` |
| CPU while hidden | 0.0 % | Task Manager, 60 s observation |
| Working set while hidden, 20k files | ≤ 40 MB | Task Manager "Memory (private working set)" |
| Working set while hidden, 100k files | ≤ 70 MB | same |
| `bull.exe` release size | ≤ 12 MB | `(Get-Item target\release\bull.exe).Length` |
| Matcher bench, 100k paths | ≤ 8 ms per query | `cargo bench -p bull-core` |

A change that breaks a budget does not merge. Fix it or get an approved budget change.

---

## 8. Verification Gates

Run these before claiming any phase done. Paste the raw results into `PROGRESS.md`.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p bull
# no inline colors outside theme.rs (expect no output):
Get-ChildItem -Recurse crates\bull\src -Filter *.rs | Where-Object Name -ne 'theme.rs' | Select-String -Pattern 'Color32::from_|#[0-9a-fA-F]{6}\b'
# size budget:
(Get-Item target\release\bull.exe).Length / 1MB
```

UI phases also need the manual checklist in `docs/PLAN.md` §QA. A static code read is not proof that the UI looks or behaves right.

---

## 9. Git

Conventional Commits in English (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`, `perf:`), one change per commit. Update `PROGRESS.md` before every commit. No drive-by refactors.
