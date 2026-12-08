# ARCHITECTURE.md — BULL

> Status: **Implemented (v1.0.0).** Three-crate workspace (`bull-core`, `bull-win`, `bull`) built and verified.

---

## 1. Shape

A single always-running Windows process (`bull.exe`, GUI subsystem, no console). It starts hidden with a tray icon. The window is created once at startup and then only shown or hidden, never recreated. That is what makes the hotkey feel instant.

```mermaid
flowchart LR
    HK["global-hotkey (Alt+Space)"] --> APP
    TRAY["tray-icon menu"] --> APP
    INST["2nd launch (named event)"] --> APP
    subgraph APP["bull (eframe/egui, UI thread)"]
        UI["ui: bar, dock, results, footer"]
        ST["state machines"]
    end
    APP -- "query text" --> CAT["bull-core::catalog (nucleo, worker threads)"]
    CAT -- "matches" --> APP
    IDX["bull::index (bg threads: ignore walker + notify)"] -- "inject items" --> CAT
    WIN["bull-win (Win32: AppsFolder, ShellExecute, windows, icons)"] -- "app entries" --> IDX
    APP -- "launch / focus / reveal" --> WIN
    APP -- "icon requests" --> ICO["bull::icons (bg thread)"] --> WIN
    APP -- "launch events" --> HIST["history.json (frecency)"]
```

---

## 2. Workspace Layout

```
BULL/
├─ Cargo.toml                    # workspace, [workspace.lints], release profile
├─ crates/
│  ├─ bull-core/                 # PURE: no OS, no UI, forbid(unsafe_code)
│  │  ├─ src/lib.rs
│  │  ├─ src/item.rs             # Item, ItemId, ItemKind, Target, item_id() (FNV-1a 64)
│  │  ├─ src/query.rs            # classify() -> Intents {calc, url, path, text}
│  │  ├─ src/calc.rs             # Pratt parser + format_number()
│  │  ├─ src/engines.rs          # Engine, search_url(), detect_url(), default_engines()
│  │  ├─ src/frecency.rs         # exponential-decay frecency (now injected)
│  │  ├─ src/rank.rs             # final_score(), rank()
│  │  ├─ src/normalize.rs        # Turkish-aware folding (ı/İ → i) before matching
│  │  ├─ src/catalog.rs          # wrapper over nucleo::Nucleo<Item>
│  │  ├─ src/config.rs           # Config (serde + toml), validate()
│  │  ├─ src/error.rs            # CoreError (thiserror, code())
│  │  └─ benches/match.rs        # criterion, 100k synthetic paths
│  ├─ bull-win/                  # ALL unsafe Win32 lives here
│  │  ├─ src/lib.rs
│  │  ├─ src/apps.rs             # enumerate shell:AppsFolder (Win32 + UWP in one list)
│  │  ├─ src/launch.rs           # ShellExecuteW open/runas, explorer /select
│  │  ├─ src/windows.rs          # find running top-level window, restore + focus
│  │  ├─ src/foreground.rs       # reliably bring BULL's own window to foreground
│  │  ├─ src/icons.rs            # IShellItemImageFactory -> RGBA
│  │  ├─ src/instance.rs         # named mutex + named event (single instance, "show")
│  │  ├─ src/autostart.rs        # HKCU\...\Run value
│  │  ├─ src/display.rs          # monitor under cursor, work area, DPI
│  │  ├─ src/system.rs           # animations_enabled() via SPI_GETCLIENTAREAANIMATION
│  │  └─ src/error.rs            # WinError (thiserror, code(), HRESULT cause)
│  └─ bull/                      # binary crate (eframe app)
│     ├─ build.rs                # embed exe icon + manifest (PerMonitorV2 DPI, asInvoker)
│     ├─ src/main.rs             # single instance, logging, eframe::run_native
│     ├─ src/app.rs              # BullApp: owns state machines, wires everything
│     ├─ src/visibility.rs       # Visibility state machine + show/hide animation
│     ├─ src/focus.rs            # FocusZone state machine + key routing
│     ├─ src/results.rs          # merges synthetic rows + catalog matches -> Vec<Row>
│     ├─ src/actions.rs          # Row + Chord -> side effect (launch, copy, open url)
│     ├─ src/theme.rs            # flat-dense Theme (the ONLY place colors exist)
│     ├─ src/fonts.rs            # embed Inter + JetBrains Mono
│     ├─ src/ui/bar.rs           # search input + left icon
│     ├─ src/ui/dock.rs          # engine buttons inside the bar
│     ├─ src/ui/list.rs          # result rows, match highlighting, running badge
│     ├─ src/ui/footer.rs        # context-sensitive key hints
│     ├─ src/hotkey.rs           # global-hotkey registration + event bridge
│     ├─ src/tray.rs             # tray icon + menu
│     ├─ src/index/mod.rs        # spawns sources, feeds the catalog injector
│     ├─ src/index/files.rs      # ignore::WalkParallel over roots
│     ├─ src/index/watch.rs      # notify + debouncer, incremental updates
│     ├─ src/index/apps.rs       # bull-win apps -> Items
│     ├─ src/icons.rs            # async icon cache -> egui textures (+ disk cache)
│     ├─ src/history.rs          # load/save history.json atomically
│     └─ src/config_watch.rs     # hot-reload config.toml, keep last valid
├─ assets/
│  ├─ logo/                      # brand concepts (see docs/brand/README.md)
│  ├─ engines/*.svg              # brand glyphs copied from LOGS (Simple Icons, CC0)
│  └─ fonts/                     # Inter, JetBrains Mono (OFL)
├─ docs/PLAN.md                  # phased implementation plan
├─ docs/brand/README.md
├─ .agents/skills/rust-best-practices/
└─ IDEAS.md                      # parking lot, frozen until v1.0.0
```

---

## 3. Data Flow per Keystroke

1. `egui::TextEdit` changes → `app.rs` calls `bull_core::query::classify(&text, &|p| p.exists())` on the UI thread. That is pure string work plus at most one `Path::exists` call on an absolute path, so it stays well under 1 ms.
2. Normalized text goes to `Catalog::set_query(&str)`. nucleo re-matches incrementally on its own worker pool.
3. Every frame, `Catalog::tick(10)` (10 ms max) collects a snapshot: the top 200 matches with fuzzy scores and match indices.
4. `results.rs` merges synthetic rows (calculator, URL, path, web fallback) with catalog matches, re-ranks with `bull_core::rank::rank` (fuzzy × source weight + frecency + prefix bonus), and trims to `max_results`.
5. `ui/list.rs` paints. Missing icons are requested from `icons.rs` and shown as a kind glyph until they arrive.

---

## 4. Dependencies (approved list)

| Crate | Where | Why |
| :--- | :--- | :--- |
| `eframe` / `egui` (renderer `glow`, features `accesskit`, `default_fonts` off) | bull | Native immediate-mode UI. glow keeps the binary and RAM smaller than wgpu |
| `egui_extras` (feature `svg`, uses `resvg`) | bull | Render the embedded brand SVGs |
| `global-hotkey` | bull | System-wide hotkey (pure Win32 `RegisterHotKey`) |
| `tray-icon` | bull | Tray icon + native menu (pure Win32 `Shell_NotifyIcon`) |
| `nucleo` | bull-core | Helix's fuzzy engine: parallel, incremental, path-aware scoring |
| `ignore` | bull | ripgrep's parallel directory walker with glob excludes |
| `notify` + `notify-debouncer-full` | bull | Filesystem watching for indexed roots and Start menu folders |
| `windows` (windows-rs) | bull-win | Shell, COM, Win32 APIs |
| `serde`, `toml`, `serde_json` | core, bull | Config + history |
| `percent-encoding` | bull-core | Encoding query strings for engine URLs |
| `thiserror` | core, win | Typed errors |
| `anyhow` | bull (main only) | Top-level error reporting |
| `arboard` | bull | Clipboard (copy calculator result / path) |
| `tracing`, `tracing-subscriber`, `tracing-appender` | bull | Latency spans + rolling log file |
| `criterion` (dev) | bull-core | Matcher benchmark |
| `winresource` (build) | bull | Exe icon + manifest |

> [!NOTE]
> `global-hotkey` and `tray-icon` are published by the tauri-apps organization but are standalone Win32 crates. They pull in no WebView, no Tauri runtime, and no HTML. The no-WebView rule is intact.

---

## 5. Runtime Files

| Path | Content | Written by |
| :--- | :--- | :--- |
| `%APPDATA%\BULL\config.toml` | user settings (created from defaults on first run) | user; BULL only on first run |
| `%LOCALAPPDATA%\BULL\history.json` | frecency per `ItemId` | BULL (atomic: write `.tmp`, then rename) |
| `%LOCALAPPDATA%\BULL\icons\*.png` | extracted app/file-type icons, keyed by id + mtime | BULL |
| `%LOCALAPPDATA%\BULL\logs\bull.log` | rolling daily log, 3 files kept | BULL |

The file index is **not** persisted. It is rebuilt in the background at every launch, because roots are small enough and a stale index is worse than a 1–3 s warm-up. Apps are indexed first, so they are searchable within the 300 ms budget.

---

## 6. Release Profile

`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`. A panic hook writes the panic message and location to the log before aborting. `#![windows_subsystem = "windows"]` in `main.rs`.
