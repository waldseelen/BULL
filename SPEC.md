# SPEC.md — BULL Intended Behavior

> Status: **Implemented (v1.0.0)** — automated gates verified; manual desktop QA checklist in `docs/PLAN.md` §QA pending user run.
> Items marked **(agent's call)** are design decisions made during planning that the owner has not explicitly reviewed. Change them freely.

---

## 1. Product in One Paragraph

Press `Alt+Space` anywhere. A dark search bar slides down from the top of the screen under your cursor. Type a few letters: apps, files, a math result, or a URL show up under the bar, best match first. `Enter` opens it, and if the app is already running its window comes to the front instead of a second copy opening. The bar holds a row of web engine icons (YouTube, YouTube Music, Google, ChatGPT, Claude, Perplexity, Gemini, GitHub). Click one with an empty bar and that site opens; click one after typing and the site opens with your text as the search. `Esc` and the bar is gone.

---

## 2. Layout (notch style, `flat-dense` preset)

```
                 ┌──────────────────────────────────────────────────────────────┐
  top of screen  │ ⌕  Search or open...                   ▶ ◉ G ✿ ✳ ⌘ ✦  ⊙      │  ← bar 44 px
                 ├──────────────────────────────────────────────────────────────┤
                 │▌ [ic] Visual Studio Code                       Running  ↵ Switch│  ← row 40 px (selected)
                 │  [ic] MT2_Cikmislar.md    D:\MEPHISTO\…\EEE 247\       ↵ Open │
                 │  [ic] = 91                12*7+3                       ↵ Copy │
                 │  …up to max_results rows (default 8)                          │
                 ├──────────────────────────────────────────────────────────────┤
                 │ ↵ open  ⇧↵ new  ^⇧↵ admin  ^O folder  ⇥ engines  esc close   │  ← footer 28 px
                 └──────────────────────────────────────────────────────────────┘
```

| Property | Value |
| :--- | :--- |
| Panel width | 680 logical px, clamped to 90 % of the work area width |
| Position | horizontally centered on the monitor under the mouse cursor; vertical placement configurable via `position` (`top` 12 px below top, `center` 22% from top, `bottom` 12 px above work-area bottom) |
| Panel radius | `radius-panel` 12 px; inner controls `radius-control` 6 px |
| Panel surface | `surface` with 1 px `border`, one shadow (`shadow` token, 24 px blur, y-offset 8) |
| Bar | 44 px; search glyph 16 px at left; input text 15 px `text-primary`; placeholder `text-subtle` "Search or open..." |
| Dock (inside bar, right) | 24 × 24 px hit targets, 16 px glyphs, 2 px gap, 75 % opacity at rest, 100 % on hover/focus, press scale 95 % |
| Row | 40 px; 20 px icon; title 13 px `text-primary` with matched chars in semibold; subtitle 11 px `text-subtle`, middle-ellipsized path; right side: optional `Running` label (`text-muted`) + action hint |
| Selected row | `surface-hover` fill + 2 px accent left marker |
| Footer | 28 px, `text-micro` hints for the selected row's kind only |
| Empty query | shows up to 6 "Recent" rows (top frecency) under a `text-micro` caption `RECENT` |
| No matches | one sentence row: `No local match. Enter searches Google.` (engine name = default engine) |

**Intent signal (agent's call):** the search glyph at the left of the bar turns `accent` when the top row is a calculator, URL, or path intent, like LOGS command mode. The accent is a state signal here, not decoration.

---

## 3. Sources

### 3.1 Apps — Status: Implemented
- Enumerate `shell:AppsFolder` (`FOLDERID_AppsFolder`). This one list contains classic Start-menu shortcuts **and** Store/UWP apps, each with a display name, an AppUserModelID when available, and a parsing path. Do **not** also scan `.lnk` files, which would duplicate entries.
- For each entry, resolve `exe_path` when the parsing path points to an `.exe` or `.lnk` target. It is used for running-window detection and for the exe stem alias (`code` → Visual Studio Code).
- Exclude by name glob (default: `Uninstall*`, `*Uninstall`, `*Readme*`, `*Help*`, `*Documentation*`, `*Release Notes*`).
- Dedupe by `ItemId` (see §7.1).
- Re-enumerate when either Start Menu `Programs` folder changes (watched with `notify`) and on the `BULL: Reindex` command.

### 3.2 Files & Folders — Status: Implemented
- Roots come from config. Walk with `ignore::WalkParallel`: hidden files are skipped, `.gitignore` is **not** honored by default (`respect_gitignore = false`), and config `exclude` globs are applied on top.
- Default excludes: `node_modules`, `.git`, `target`, `.next`, `dist`, `build`, `__pycache__`, `.venv`, `*.tmp`, `~$*`.
- Limits: `max_depth` (default 12) and `max_entries` (default 200 000 across all roots). Hitting the cap stops the walk, logs a warning, and changes the tray tooltip to `BULL — file index capped at N`.
- Match text is the path **relative to its root**, prefixed with the root's folder name (for example `MEPHISTO/5_EEE/EEE 247 - Programming-II/MT2_Cikmislar.md`). nucleo's path-aware scoring favors filename hits, so `mt2 cik` and `247 mt2` both find it.
- Folders are items too (`include_folders = true` default). Opening a folder opens it in Explorer.
- **Missing root** (for example, a USB drive that is not plugged in): skip it, log once, and show nothing else. Retry on `BULL: Reindex` and when the watcher's parent drive reappears (re-check every 60 s while missing; agent's call).
- A watcher per root applies incremental add/remove/rename through the catalog injector, debounced at 500 ms.

### 3.3 Calculator — Status: Implemented
- Triggers only when the input contains at least one digit **and** at least one operator (`+ - * / % ^ ( )`) or a known function. `7` alone or `e` alone is not a calculation, so app names are not hijacked.
- Grammar: numbers (`.` or `,` as decimal separator; the Turkish numpad types `,`), binary `+ - * / % ^`, unary `-`, parentheses, constants `pi` and `e`, unary functions `sqrt sin cos tan asin acos atan ln log abs round floor ceil`. Trig uses radians.
- The result row is pinned first while valid: title `= 91`, subtitle = the normalized expression, mono font. `Enter` copies the result (without `=`) to the clipboard and hides BULL.
- Output: up to 12 significant digits, trailing zeros trimmed, so `0.1+0.2` → `0.3`. Exponent form outside `[1e-6, 1e15)`. Division by zero, NaN, or overflow produce no row (never an "Error" row).

### 3.4 Web Dock — Status: Implemented
Default engines (URLs taken from LOGS `components/bookmarks/bookmarkUtils.ts`):

| id | label | home | search template |
| :--- | :--- | :--- | :--- |
| `youtube` | YouTube | `https://www.youtube.com/feed/subscriptions` | `https://www.youtube.com/results?search_query={q}` |
| `youtubemusic` | YouTube Music | `https://music.youtube.com/library/playlists` | `https://music.youtube.com/search?q={q}` |
| `google` | Google | `https://www.google.com/` | `https://www.google.com/search?q={q}` |
| `chatgpt` | ChatGPT | `https://chatgpt.com/` | `https://chatgpt.com/?q={q}` |
| `claude` | Claude | `https://claude.ai/new` | `https://claude.ai/new?q={q}` |
| `perplexity` | Perplexity | `https://www.perplexity.ai/` | `https://www.perplexity.ai/search?q={q}` |
| `gemini` | Gemini | `https://gemini.google.com/app` | `https://gemini.google.com/app?prompt={q}` |
| `github` | GitHub | `https://github.com/` | `https://github.com/search?q={q}` |

Behavior:
- Click or activate an engine with an **empty** query → open `home`.
- Click or activate with a **non-empty** query → open `search` with `{q}` replaced by the trimmed query, percent-encoded as a URL component (space → `%20`; `& # + ? / =` and non-ASCII such as `ğüşıöç` are all encoded).
- `Ctrl+1` … `Ctrl+8` activates engine N directly from anywhere.
- **Tab model (agent's call):** `Tab` moves keyboard focus from the input/list into the dock (first engine). `←`/`→` move between engines, `Enter`/`Space` activates, `Shift+Tab` or `Esc` returns to the input. A focused engine shows the focus ring and its tooltip (`Claude — Ctrl+5`).
- Fallback: `Enter` with no local match opens the **default engine** (`web.default_engine`, default `google`) with the query.
- Engine icons are embedded SVGs (the same Simple Icons paths LOGS inlines). A user-added engine can set `icon` to a local `.svg`/`.png` path. Otherwise it shows a 2-letter monogram, the same idea as LOGS `fallbackLabel`.
- Config validation: `home` and `search` must be `https://`, `search` must contain `{q}` exactly once, and ids must be unique. Invalid engines are dropped with an error row (§9).

### 3.5 URL and Path Intents — Status: Implemented
- **URL:** input that starts with `http://` or `https://`, or `www.`, or matches `label(.label)+` whose **last label is alphabetic, 2–24 chars** (so `3.14` and `v1.2` are not URLs). Bare domains get `https://` prepended.
- Ranking guard: a URL row is pinned first only when the input has an explicit scheme or `www.`. Otherwise (for example `notes.md`, `main.rs`) the URL row is placed **after** local matches, so file names are never hijacked.
- **Path:** input that is an absolute Windows path (`C:\…`, `\\server\…`, or `%VAR%`-expanded) and exists → pinned row `Open <path>`. `Enter` opens it, `Ctrl+O` reveals it in Explorer.

### 3.6 Internal Commands — Status: Implemented
Exactly three rows, matched only when the query starts with `bull`: `BULL: Settings` (opens `config.toml` in the default editor), `BULL: Reindex`, `BULL: Quit`. Nothing else, and never extensible.

### 3.7 Shutdown Timer — Status: Implemented
- Triggered by the configured `shutdown_prefix` (default `"/sd"`, case-insensitive):
  - `/sd <minutes>` (e.g. `/sd 80`) schedules a Windows shutdown in `<minutes> * 60` seconds via `shutdown.exe /s /t <seconds>`.
  - `/sd <seconds>s` (e.g. `/sd 2000s`) schedules a shutdown in `<seconds>` seconds.
  - `/sd a` (also accepts `abort`, `cancel`, `iptal`) cancels any scheduled shutdown via `shutdown.exe /a`.
- Never invokes `cmd.exe`; passes only validated integer seconds or `/a` directly to `shutdown.exe` via `ShellExecuteW`.

---

## 4. Ranking

```
final = fuzzy_norm × source_weight
      + 0.35 × frecency_norm
      + 0.25 × [exact name match]
      + 0.10 × [name starts with query]
```
- `fuzzy_norm` = nucleo score / best nucleo score in the current snapshot (0..1).
- `source_weight` = `priority / 100` from config (defaults: apps 100, files 70; agent's call).
- `frecency_norm` = `ln(1 + f) / ln(1 + f_max)` over the candidate set, where `f` is the current decayed frecency (§5).
- Synthetic rows keep a fixed order: calculator → path → explicit URL → [ranked matches] → bare-domain URL → web fallback.
- Ties break by shorter title, then alphabetical order, so results are deterministic.

---

## 5. Frecency

- Per item: `{ score: f64, last_used: i64, count: u32 }`, stored in `history.json`.
- Exponential decay with a **7-day half-life**: `λ = ln 2 / (7 × 86400)`.
- On launch: `score_new = score_old × e^(−λ·(now − last_used)) + 1`, `last_used = now`, `count += 1`.
- Current value at query time: `score × e^(−λ·(now − last_used))`.
- Entries whose current value drops below `0.01` are pruned when the file is saved. The file is saved on a background thread, at most once per 2 s (debounced), and on quit.
- **Query memory is out of scope** (see `IDEAS.md`).

---

## 6. State Machines

```rust
enum Visibility { Hidden, Showing { since: f64 }, Shown, Hiding { since: f64 } }
enum FocusZone  { Input, List { index: usize }, Dock { index: usize } }
enum SearchStatus { Empty, Matching, Ready { total: u32 }, NoMatch }
```

```mermaid
stateDiagram-v2
    [*] --> Hidden
    Hidden --> Showing: hotkey / tray Show / 2nd launch
    Showing --> Shown: animation done
    Shown --> Hiding: hotkey / Esc on empty input / focus lost / action executed
    Showing --> Hiding: hotkey pressed again
    Hiding --> Showing: hotkey pressed again
    Hiding --> Hidden: animation done → ShowWindow(SW_HIDE)
```

- The hotkey **toggles**: `Hidden/Hiding → Showing`, `Showing/Shown → Hiding`. Spamming the hotkey can never create a second window or leave the window invisible but focused.
- Losing focus (clicking elsewhere, Alt+Tab) hides BULL.
- **Query persistence (agent's call):** reopening within 30 s restores the previous query with all text selected, so typing replaces it, like Spotlight. After 30 s the bar opens empty.

---

## 7. Keyboard Map

| Keys | Context | Action |
| :--- | :--- | :--- |
| `Alt+Space` (configurable) | global | toggle BULL |
| `↓` / `↑`, `Ctrl+J` / `Ctrl+K` | input or list | move selection (wraps) |
| `PgDn` / `PgUp` | list | move by `max_results` |
| `Enter` | row | primary action (open, switch to a running window, copy calc result) |
| `Shift+Enter` | app row | always start a new instance (skip switching) |
| `Ctrl+Shift+Enter` | app/file row | run as administrator (Windows Start menu convention) |
| `Ctrl+O` | file/app/path row | reveal in Explorer (`explorer.exe /select,"<path>"`) |
| `Ctrl+Shift+C` | file/app/path row | copy the full path |
| `Tab` / `Shift+Tab` | any | enter / leave the dock |
| `←` / `→` | dock | previous / next engine |
| `Ctrl+1`…`Ctrl+8` | any | activate engine N |
| `Esc` | input with text | clear the text |
| `Esc` | empty input / dock | hide BULL (dock: back to the input first) |

`Ctrl+Backspace`, `Home`/`End`, and selection inside the input use egui `TextEdit` defaults.

### 7.1 Item Identity
`ItemId = FNV-1a-64(kind_tag + ":" + lowercase(key))`, where the key is the AUMID for apps (or the parsing path when no AUMID exists) and the absolute path for files and folders. It is stable across runs and machines.

---

## 8. Launch & Switch Semantics

1. **Primary action on an app:** if a visible, non-tool top-level window belongs to the app (matched by AUMID through the window's property store, else by process image path equal to `exe_path`), restore it if minimized and bring it to the front. Otherwise launch it: `ShellExecuteW(open)` for paths, `shell:AppsFolder\<AUMID>` for apps that only have an AUMID.
2. If several windows match, the most recently active one (Z-order) wins.
3. Rows for running apps show a `Running` label and the action hint `Switch`.
4. **Files:** `ShellExecuteW(open)` uses the default handler. Folders open in Explorer.
5. After any successful action: record frecency, then hide BULL. On failure (file deleted, access denied): keep BULL open, replace the row's subtitle with the error in `danger` for 3 s, and remove stale file items from the catalog.

---

## 9. Configuration — `%APPDATA%\BULL\config.toml`

```toml
hotkey            = "Alt+Space"
shutdown_prefix   = "/sd"
launch_at_startup = true
theme             = "dark"        # dark | light
accent            = "green"       # green | blue | rose | purple | orange
reduced_motion    = "system"      # system | on | off
ui_scale          = 1.0           # 0.8 – 1.5, multiplies the monitor DPI scale
position          = "top"         # top | center | bottom
auto_select_first = false         # false = press Down to select local results; Enter searches web
max_results       = 8             # 4 – 12

[sources.apps]
enabled  = true
priority = 100
exclude  = ["Uninstall*", "*Uninstall", "*Readme*", "*Help*", "*Documentation*", "*Release Notes*"]

[sources.files]
enabled           = true
priority          = 70
roots             = ['C:\Users\HP\Projects', 'D:\MEPHISTO']
exclude           = ["node_modules", ".git", "target", ".next", "dist", "build", "__pycache__", ".venv", "*.tmp", "~$*"]
include_folders   = true
respect_gitignore = false
max_depth         = 12
max_entries       = 200000

[sources.calculator]
enabled = true

[web]
default_engine = "google"
# [[web.engines]] entries override/extend the built-in table in SPEC §3.4 by id.
# [[web.engines]]
# id = "maps"; label = "Maps"; icon = 'C:\icons\maps.svg'
# home = "https://maps.google.com/"; search = "https://www.google.com/maps/search/{q}"
```

- First run writes this file with defaults. BULL never rewrites it afterwards.
- **Hot reload:** saving the file re-applies it within 1 s. If parsing fails, BULL keeps the last valid config and shows a pinned `danger` row: `config.toml line 12: <message>`. BULL never crashes on bad config.
- If the hotkey cannot be registered (it is taken, for example by PowerToys Run on `Alt+Space`), BULL still starts. The tray tooltip and a tray balloon say `Hotkey Alt+Space is in use. Change it in config.toml.`, and the tray menu `Show` keeps working.

---

## 10. Motion

| Moment | Animation | Duration |
| :--- | :--- | :--- |
| Show | panel opacity 0→1 and translate-y −12 px→0 | `duration-base` 200 ms, `ease-enter` |
| Hide | opacity 1→0 and translate-y 0→−8 px, then `SW_HIDE` | `duration-fast` 150 ms |
| Result list grows/shrinks | content clip reveal; the OS window is resized once per row-count change, never per frame | 150 ms |
| Selection move | marker + fill interpolate to the new row | 120 ms |
| Dock hover / press | opacity 75 %→100 %; press scale 95 % | 150 ms |

- No idle, looping, or scroll-reveal animation. When nothing is animating, BULL requests no repaints, so the CPU stays at 0.
- `reduced_motion` makes every duration 0. `"system"` reads the Windows "Show animations in Windows" setting.

---

## 11. Accessibility Contract

- AccessKit tree: the bar is a `SearchBox` labelled "BULL search", the list is a `ListBox` and each row a `ListBoxOption` named `"<title>, <kind>[, running]"`, the dock is a `Toolbar` of `Button`s named by engine label. Selection changes are announced.
- Focus order: input → list (arrow keys) → dock (`Tab`). The focus ring is 2 px `focus-ring`, offset 2 px.
- Every dock button has a tooltip with its label and shortcut, shown after 400 ms of hover or immediately on keyboard focus.
- Fonts: Inter (UI) and JetBrains Mono (calculator, paths in tooltips) are embedded and cover Turkish glyphs. `ui_scale` stacks on top of per-monitor DPI.
- Matching folds Turkish characters (`ı İ → i`, `ş → s`, `ğ → g`, `ç → c`, `ö → o`, `ü → u`), so `bugra cikmis` finds `Buğra Çıkmış`.

---

## 12. Tray & Lifecycle

- Tray menu: `Show BULL` · `Reindex` · `Open config` · `Launch at startup ✓` · `Quit`.
- **Single instance:** a second `bull.exe` launch signals the first one to show itself, then exits with code 0.
- **Autostart:** `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\BULL = "<exe path>" --hidden`, written or removed to match `launch_at_startup`.
- The window has no taskbar button and does not appear in Alt+Tab (tool window).
