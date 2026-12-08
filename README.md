<p align="center">
  <img src="assets/logo/bull.svg" alt="BULL" width="88" height="88" />
</p>

<h1 align="center">BULL</h1>

<p align="center">
  Fast, native Windows search launcher written in pure Rust.
</p>

---

BULL is a keyboard-driven Windows application and file launcher built with `egui`/`eframe` (`glow`), `nucleo`, and `windows-rs`. It compiles to a single native executable with no bundled browser runtime, no background network sockets, and zero idle CPU overhead while hidden in the system tray.

## Benchmarks

Measured on Windows 11 (`x86_64`, release profile with `LTO = "fat"`):

| Metric | Measured |
| :--- | :--- |
| Standalone executable size (`bull.exe`) | **6.91 MB** |
| Fuzzy query across 100,000 indexed paths (`criterion`) | **5.91 ms** median |
| Cold `shell:AppsFolder` enumeration | **~110 ms** |
| CPU usage while hidden in tray | **0.0%** |

## Features

- **Unified Application Search & Window Switching** — Enumerates `shell:AppsFolder` (classic Win32 Start Menu shortcuts and Store/UWP packages in a single deduplicated index). Selecting a running application restores and focuses its top Z-order window; `Shift+Enter` forces a new instance.
- **Parallel File & Folder Indexing** — Traverses configured roots concurrently via `ignore::WalkParallel` with glob exclusions, depth/entry caps, silent handling of offline drives, and 500 ms debounced incremental updates via `notify`.
- **Unicode & Diacritic-Aware Fuzzy Matching** — Powered by `nucleo` with case/diacritic folding and deterministic ranking combining fuzzy score, configurable source weights, and 7-day half-life exponential frecency.
- **Inline Expression Evaluator** — Zero-dependency Pratt parser supporting `+ - * / % ^`, parentheses, `pi`/`e`, standard math functions (`sqrt`, `sin`, `cos`, `tan`, `ln`, `log`, `abs`, `round`, `floor`, `ceil`), and both `.` and `,` decimal separators.
- **Embedded Web Search Dock** — Compact 8-engine icon dock inside the search bar (`YouTube`, `YouTube Music`, `Google`, `Gemini`, `Claude`, `ChatGPT`, `Perplexity`, `GitHub`). Activate with an empty input to open the home page, or with a query to search in the default browser.
- **System Commands** — `/t` toggles Windows and BULL between Dark and Light mode immediately; `/sd <min>` / `/sd <sec>s` / `/sd a` schedules or cancels system shutdown; `BULL: Settings`, `BULL: Reindex`, and `BULL: Quit` manage runtime state.
- **Live Configuration Reload** — Edits to `%APPDATA%\BULL\config.toml` apply within 1 second. Syntax or schema errors preserve the last valid configuration and surface an inline diagnostic with the offending line number.

## Keyboard Navigation

| Shortcut | Context | Action |
| :--- | :--- | :--- |
| `Alt+Space` | Global | Toggle BULL (configurable) |
| `↓` / `↑`, `Ctrl+J` / `Ctrl+K` | Input / List | Move selection |
| `PgDn` / `PgUp` | List | Jump to bottom / top row |
| `Enter` | Input (no row selected) | Search default web engine (`auto_select_first = false`) |
| `Enter` | Selected row | Switch to running window / open target / copy calc result |
| `Shift+Enter` | Application row | Launch a new instance |
| `Ctrl+Shift+Enter` | App / File row | Run as administrator (`runas`) |
| `Ctrl+O` | File / App / Path | Reveal in File Explorer |
| `Ctrl+Shift+C` | File / App / Path | Copy full path or URL |
| `Tab` / `Shift+Tab` | Any | Move focus into / out of the web dock |
| `←` / `→` | Dock | Navigate dock engines |
| `Ctrl+1` … `Ctrl+8` | Any | Activate dock engine 1–8 directly |
| `Esc` | Dock → Input → Empty | Return to input → clear query → hide window |

## Configuration

On first run, BULL writes default settings to `%APPDATA%\BULL\config.toml`:

```toml
hotkey            = "Alt+Space"
shutdown_prefix   = "/sd"
launch_at_startup = true
theme             = "dark"        # dark | light
accent            = "green"       # green | blue | rose | purple | orange
reduced_motion    = "system"      # system | on | off
ui_scale          = 1.0           # 0.8 – 1.5
position          = "top"         # top | center | bottom
auto_select_first = false         # false: press Down to select local matches
max_results       = 8             # 4 – 12

[sources.apps]
enabled  = true
priority = 100
exclude  = ["Uninstall*", "*Uninstall", "*Readme*", "*Help*", "*Documentation*", "*Release Notes*"]

[sources.files]
enabled           = true
priority          = 70
roots             = ['C:\Users\you\Projects', 'C:\Users\you\Documents']
exclude           = ["node_modules", ".git", "target", ".next", "dist", "build", "__pycache__", ".venv", "*.tmp", "~$*"]
include_folders   = true
respect_gitignore = false
max_depth         = 12
max_entries       = 200000

[sources.calculator]
enabled = true

[web]
default_engine = "google"
```

## Architecture

BULL is structured as a three-crate Rust workspace (`edition = "2024"`) with strict one-way dependencies (`bull` → `bull-win` → `bull-core`):

| Crate | Safety | Responsibility |
| :--- | :--- | :--- |
| `bull-core` | `#![forbid(unsafe_code)]` | Pure domain engine: FNV-1a 64 `ItemId`, text folding, Pratt calculator, URL/engine routing, frecency, ranking, `nucleo` catalog, TOML validation. |
| `bull-win` | Isolated `unsafe` with `// SAFETY:` invariants | Win32/COM/Shell integration: `FOLDERID_AppsFolder`, Z-order window matching (`IPropertyStore` AUMID + image path), `ShellExecuteW`, `IShellItemImageFactory`, single-instance mutex/event, autostart, monitor work-area, and theme broadcast. |
| `bull` | `#![forbid(unsafe_code)]` | Native `eframe`/`egui` (`glow` + `accesskit`) shell, `flat-dense` theme tokens, explicit visibility/focus state machines, system tray, global hotkey, parallel indexer, and debounced watcher. |

## Building from Source

Requires Rust (`edition = "2024"`, `rustc 1.85+`) on Windows:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo bench -p bull-core --bench match
cargo build --release -p bull
```

The compiled executable is written to `target\release\bull.exe`.

## License

MIT
