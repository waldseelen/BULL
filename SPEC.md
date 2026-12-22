---
title: BULL — Product Feature Specification
tags:
  - specification
  - launcher
  - export
aliases:
  - BULL Spec
  - BULL Export
---

# BULL — Product Feature Specification

> [!IMPORTANT] Design Freedom
> Implement **BULL** in the programming language requested by the user. You have **full freedom** over architecture, libraries, UI toolkit, visual design, layout metrics, typography, animations, storage formats, concurrency model, and internal algorithms.
>
> Everything below describes **desired product features and user-facing behaviors**, not implementation prescriptions. Icon assets are provided in the sibling `assets/` directory.

---

## 1. Product Summary

**BULL** is a single-instance, always-resident keyboard launcher that stays hidden in the system tray until toggled by a global hotkey (default `Alt+Space`). When invoked, it opens on the monitor currently under the cursor and lets the user:

- Search and launch installed desktop and Store/UWP applications (switching to an already-running window instead of opening a duplicate).
- Search and open indexed local files and folders, reveal them in the file manager, copy paths, or copy text-file contents.
- Evaluate inline math expressions and copy the result.
- Run web searches via an 8-engine dock (buttons, `Ctrl+1`–`Ctrl+8`, `Tab` navigation, leading keyword aliases, or no-match fallback).
- Open explicit URLs, bare domains, or existing absolute filesystem paths directly.
- Toggle OS/app dark and light theme (`/t`), schedule or cancel system shutdown (`/sd`), and run internal commands (`BULL: Settings`, `BULL: Reindex`, `BULL: Quit`).
- Configure preferences through a Settings UI and/or live-reloaded configuration file.

### Core Product Guarantees
- **Zero idle overhead:** consumes virtually zero CPU while hidden.
- **Zero background networking:** the launcher opens no network sockets itself; web searches hand URLs to the default browser.
- **Instant toggle:** created once at startup and reused across show/hide cycles without duplicating windows.
- **Crash-resilient config:** invalid configuration edits never crash the app; preserve the last valid config and surface a clear inline diagnostic (with line number when applicable).
- **Hotkey-conflict resilience:** if the global hotkey is already taken by another app, stay running in the tray, notify the user clearly, and keep tray `Show` working.

---

## 2. Lifecycle, Window Behavior & Tray

### Startup & Single Instance
- **CLI flag:** `--hidden` starts hidden in the tray; launching without `--hidden` shows and focuses the launcher immediately.
- **Single instance:** a second launch signals the running instance to show itself and exits cleanly with code `0`.
- **Window behavior:** always-on-top, excluded from the taskbar and Alt+Tab switcher.
- **Autostart:** supports launching at OS login with `--hidden`; keep OS startup registration synchronized with the user's `launch_at_startup` setting.
- **Diagnostics:** write daily rolling plain-text logs (and fatal/panic details) to the app's local data directory.

### Visibility & Session Behavior
- **Toggle:** the global hotkey toggles cleanly between shown and hidden states; rapid toggling must never leave a ghost or duplicate window.
- **Focus-loss auto-hide:** losing focus while shown hides the launcher after a brief grace window (~350 ms after show) so transient activation handoffs do not immediately dismiss it.
- **Query persistence across toggles:** reopening within **30 seconds** of hiding restores the previous query with all text selected (typing replaces it). After 30 seconds, the bar opens empty.
- **Action error feedback:** if an action fails (missing file, access denied, etc.), keep the launcher open and display the error inline for ~3 seconds.

### System Tray
- Left-clicking the tray icon toggles visibility.
- **Menu items:**
  1. `Show BULL` — toggle launcher visibility
  2. `Settings...` — open Settings UI
  3. `Reindex` — rebuild app and file index
  4. `Open config` — open the configuration file in the default editor
  5. `Launch at startup` (checkbox) — toggle and persist autostart preference
  6. `Quit` — flush history and exit cleanly
- **Tooltip status:** indicates active hotkey (e.g., `BULL — Alt+Space to search`), hotkey conflicts, or file-index cap reached.

---

## 3. Web Search Engines & URL Detection

### 3.1 Built-in Search Engines (Slot Order Maps to `Ctrl+1`–`Ctrl+8`)

| Slot | `id` | `label` | `home` URL | `search` URL Template | Icon Asset |
| ---: | :--- | :--- | :--- | :--- | :--- |
| 1 | `youtube` | YouTube | `https://www.youtube.com/feed/subscriptions` | `https://www.youtube.com/results?search_query={q}` | `assets/engines/youtube.svg` |
| 2 | `youtubemusic` | YouTube Music | `https://music.youtube.com/library/playlists` | `https://music.youtube.com/search?q={q}` | `assets/engines/youtubemusic.svg` |
| 3 | `google` | Google | `https://www.google.com/` | `https://www.google.com/search?q={q}` | `assets/engines/google.svg` |
| 4 | `gemini` | Gemini | `https://gemini.google.com/app` | `https://gemini.google.com/app?prompt={q}` | `assets/engines/gemini.svg` |
| 5 | `claude` | Claude | `https://claude.ai/new` | `https://claude.ai/new?q={q}` | `assets/engines/claude.svg` |
| 6 | `chatgpt` | ChatGPT | `https://chatgpt.com/` | `https://chatgpt.com/?q={q}` | `assets/engines/chatgpt.svg` |
| 7 | `perplexity` | Perplexity | `https://www.perplexity.ai/` | `https://www.perplexity.ai/search?q={q}` | `assets/engines/perplexity.svg` |
| 8 | `github` | GitHub | `https://github.com/` | `https://github.com/search?q={q}` | `assets/engines/github.svg` |

Default fallback engine: `google`.

### 3.2 URL Construction & Safety
- Trim whitespace from the query.
- **Empty query:** open the engine's `home` URL verbatim.
- **Non-empty query:** UTF-8 percent-encode leaving only RFC 3986 unreserved characters (`A-Z`, `a-z`, `0-9`, `-`, `_`, `.`, `~`) unencoded (space → `%20`, `+` → `%2B`, `&` → `%26`, non-ASCII such as `ğ` → `%C4%9F`), and substitute `{q}` in `search`.
- **Browser launch safety:** allow only `http://` and `https://` URLs; never launch URLs elevated.

### 3.3 Custom / User-Defined Engines
Users can override built-in engines (by matching `id`, keeping slot position) or append new engines. Each entry supports `id`, `label`, `home`, `search`, and optional local `icon` path:
- `id` must be non-empty and unique among custom entries.
- `home` and `search` must start with `https://`.
- `search` must contain `{q}` **exactly once**.
- `default_engine` must reference a valid engine in the merged list.
- If a custom engine has no icon (or the icon cannot load), show a 2-letter uppercase monogram from its label.

### 3.4 Leading Keyword Routing
When the query starts with an exact, **case-sensitive** keyword followed immediately by an ASCII space and a non-empty remainder, route directly to that engine (replacing normal results with a single `Search {label}` row):

| Keyword | Target Engine `id` | Example | Routed Query |
| :--- | :--- | :--- | :--- |
| `yt` | `youtube` | `yt synthwave` | `synthwave` |
| `ytm` | `youtubemusic` | `ytm ambient` | `ambient` |
| `g` | `gemini` | `g explain fft` | `explain fft` |
| `c` | `claude` | `c refactor loop` | `refactor loop` |
| `gpt` | `chatgpt` | `gpt sql join` | `sql join` |

Non-matches (normal search continues): leading space (`" g test"`), tab separator (`"g\ttest"`), prefix collision (`"gptx test"`), keyword with no query (`"yt"`, `"yt "`).

### 3.5 URL Detection
Reject empty input or input containing any whitespace:
- **Explicit URL (`http://` or `https://`):** case-insensitive scheme followed by non-empty remainder.
- **Explicit URL (`www.`):** case-insensitive prefix with valid domain host; prepend `https://`.
- **Bare domain:** valid domain host (optional `/path`, `?query`, `#fragment`); prepend `https://`. Ranked **after** local files so filenames like `notes.md` or `main.rs` never hijack local matches.
- **Domain validation:** reject `\` and `:` (blocks drive paths, UNC paths, and ports); require ≥ 2 dot-separated labels; TLD must be 2–24 ASCII letters (rejects `3.14`, `v1.2`, trailing dots); each label must be 1–63 ASCII alphanumeric or `-`, not starting or ending with `-`.

---

## 4. Query Parsing, Folding & Matching

### 4.1 Intent Classification
- Trim raw input; compute folded query for matching.
- **Shutdown intent:** parsed from `shutdown_prefix` (default `/sd`).
- **Calculator intent:** evaluated when calculator is enabled and no shutdown intent matched.
- **Existing path intent:** Windows absolute drive path (`[A-Za-z]:\` or `[A-Za-z]:/`) or UNC path (`\\`) that currently exists on disk.
- **URL intent:** evaluated when neither path nor shutdown intent matched.
- **Internal command gate:** true when folded query starts with `"bull"`.
- **Theme toggle intent:** folded query is `"/t"` or starts with `"/t "`.
- **Primary intent:** `shutdown`, `calc`, `path`, `explicit URL`, or `/t`. Even when `auto_select_first` is disabled, pressing `Enter` immediately executes row 0 for a primary intent.

### 4.2 Turkish & Unicode Folding
Applied to both indexed search strings and queries before fuzzy matching (display strings stay unchanged):
- `İ`, `I`, `ı`, `i` → `i`
- `Ş`, `ş` → `s`
- `Ğ`, `ğ` → `g`
- `Ç`, `ç` → `c`
- `Ö`, `ö` → `o`
- `Ü`, `ü` → `u`
- Combining dot above (`U+0307`) → dropped
- All other characters → full Unicode lowercase

### 4.3 Exclusion Globs
- Support `*` (0+ of any character) and `?` (exact 1 character), full-string match on item basename (or app display name).
- Linear-time evaluation (no catastrophic backtracking).
- Case-insensitive matching.

---

## 5. Inline Calculator

- **Trigger:** input contains at least one digit (`0–9`) **and** at least one operator/paren (`+ - * / % ^ ( )`) or known function name. Plain numbers (`7`) or bare constants (`pi`, `e`) must never trigger.
- **Numbers:** base-10 decimals supporting both `.` and `,` as decimal separator (Turkish numpad support). Leading `.5`/`,5` and trailing `5.`/`5,` accepted. At most one separator per literal.
- **Constants (case-insensitive):** `pi`, `e`.
- **Single-argument functions (case-insensitive, require parentheses):**
  `sqrt`, `abs`, `round` (half away from zero), `floor`, `ceil`, `ln` (natural log), `log` (base-10), `sin`, `cos`, `tan`, `asin`, `acos`, `atan` (all trig in **radians**).
- **No implicit multiplication** (e.g., `2pi`, `2(3)` are rejected).
- **Operators & precedence (lowest to highest):**
  1. Binary `+`, `-` (left-associative)
  2. Binary `*`, `/`, `%` (floating-point remainder, not percentage; left-associative)
  3. Binary `^` (exponentiation; right-associative, e.g., `2^3^2` → `512`)
  4. Unary prefix `+`, `-`
  5. Parentheses `( expr )`
- **Formatting:** up to 12 significant digits with trailing zeros trimmed (e.g., `0.1 + 0.2` → `0.3`). Normalize `-0` to `0`. Use scientific notation for `|v| < 1e-6` or `|v| >= 1e15`. Display with `= ` prefix and normalized expression (commas shown as `.`); copy the raw formatted value **without** `= `.
- **Errors:** division/remainder by zero, `NaN`, overflow, domain errors, or invalid syntax produce **no row** (never an error row).

---

## 6. System & Internal Commands

### 6.1 Shutdown Timer (`shutdown_prefix`, default `/sd`)
- Case-insensitive prefix followed by whitespace and argument. Runs `shutdown.exe` directly without invoking a shell.
- **Abort keywords (exact, case-insensitive):** `a`, `abort`, `cancel`, `iptal` → executes `shutdown.exe /a` (action hint: `Cancel`).
- **Seconds:** `<integer>s` (optional space before `s`), integer in `0..=315360000` (10-year Windows max) → executes `shutdown.exe /s /t <seconds>`.
- **Minutes (default):** `<integer>`, multiplied by 60 (max `5256000` min) → executes `shutdown.exe /s /t <seconds>`.
- Negative numbers, decimals, and out-of-range values produce no row.
- Label/hint clearly distinguish scheduling vs. canceling (e.g., `Shutdown Windows now` for `0`, `Shutdown Windows in {m} min ({s} s)` or `{s} s`, `Cancel scheduled shutdown` for abort).

### 6.2 Theme Toggle (`/t`)
- Toggles OS dark/light mode (`AppsUseLightTheme` and `SystemUsesLightTheme` on Windows, broadcasting theme change notification) and updates the launcher's own theme immediately.

### 6.3 Built-in Commands
Shown only when folded query starts with `"bull"`:
- `BULL: Settings` — opens the Settings UI.
- `BULL: Reindex` — triggers a full rebuild of app and file indexes.
- `BULL: Quit` — flushes history and exits cleanly.

---

## 7. Application Discovery & Running-Window Switching

### 7.1 App Discovery
- On Windows, enumerate the unified virtual `shell:AppsFolder` namespace (covers both classic Start Menu shortcuts and Store/UWP packages without duplicating `.lnk` entries).
- Collect display name, optional `AppUserModelID` (`aumid`), parsing name, and resolved `.exe` path (when available on disk).
- Filter out blank names and entries matching `sources.apps.exclude` globs (default: `Uninstall*`, `*Uninstall`, `*Readme*`, `*Help*`, `*Documentation*`, `*Release Notes*`).
- Support an exe filename stem alias (e.g., `code` matches `Visual Studio Code`).
- Index applications **first** on startup so they are searchable immediately.

### 7.2 Running-Window Detection & Switching
- For each app row shown in results, detect whether it has a qualifying running top-level window (Z-order, most recently active wins).
- **Qualifying windows:** visible, unowned, non-tool, and non-cloaked (exclude other virtual desktops and suspended apps). Minimized windows **do** qualify.
- **Matching order:** `AppUserModelID` first, then process executable path (case-insensitive).
- **Primary action (`Enter`):** if running, restore if minimized and bring to front (handling OS foreground-lock rules). Otherwise launch via exe path → `shell:AppsFolder\{aumid}` → `shell:AppsFolder\{parsing_name}`.
- **`Shift+Enter`:** always launch a new instance (skip switching).
- **`Ctrl+Shift+Enter`:** launch elevated (`runas`).
- Display a `Running` indicator and primary hint `Switch` on running app rows (otherwise `Open`).

### 7.3 Icons
- Extract native shell icons asynchronously in the background (icon-only mode) and cache them so scrolling/typing never blocks. Retry cleanly on transient failures; fall back gracefully to kind indicators while loading or when unavailable.

---

## 8. File & Folder Indexing & Live Watching

- **Parallel walk:** traverse configured `sources.files.roots` concurrently. Skip hidden files/dotfiles. Honor `.gitignore` only when `respect_gitignore` is enabled (default `false`).
- **Default exclusions:** `node_modules`, `.git`, `target`, `.next`, `dist`, `build`, `__pycache__`, `.venv`, `*.tmp`, `~$*`.
- **Folders:** included when `include_folders` is `true` (default `true`).
- **Limits:** `max_depth` (default `12` per root) and `max_entries` (default `200000` across all roots combined). Stop walking on cap and report it in the tray tooltip.
- **Path-aware matching:** index `{root_folder_name}/{relative_path}` (Turkish-folded) with forward slashes so queries matching folder + filename (e.g., `247 cikmis`) find deeply nested items while favoring filename hits.
- **Missing roots:** skip silently when unplugged/unavailable; periodically re-check (e.g., every 60 s) and automatically reindex once a missing root reappears.
- **Live watcher:** watch existing roots recursively with debouncing (~500 ms) for incremental create, modify, rename, and remove updates (respecting exclusions and `include_folders`).
- **Fresh index:** rebuild in memory on launch and on `Reindex`; no stale persisted file index required.

---

## 9. Ranking, Frecency & Result Ordering

### 9.1 Stable Item Identity
Assign each indexed item a deterministic, case-insensitive identity derived from its kind (`app`, `file`, `folder`, `cmd`) and canonical key (`aumid` or `parsing_name` for apps; absolute path for files/folders; command id for internal commands).

### 9.2 Frecency
Track `{ score, last_used, count }` per item identity, persisted atomically across restarts:
- **Exponential decay:** 7-day half-life.
- **On successful launch / window switch:** `score = decayed_score + 1`, update `last_used`, increment `count`.
- **Pruning:** drop entries whose decayed score falls below `0.01` on save.
- **Empty query (`RECENT`):** show the top ~6 active items ranked by decayed score.

### 9.3 Ranking Principles
Combine path-aware fuzzy matching (Turkish-folded, case-insensitive) with:
- Configurable source priority weights (default: apps `100`, files/folders `70`).
- Normalized logarithmic frecency boost.
- Additive bonuses for **exact** title/alias match and **prefix** match (exact > prefix > substring/fuzzy).
- **Deterministic tie-breakers:** shorter title first, then lexicographical order.

### 9.4 Canonical Result Order
1. Routed keyword override (`yt `, `ytm `, `g `, `c `, `gpt `) — replaces the entire list with a single `Search {engine.label}` row.
2. Otherwise:
   1. Pinned config error diagnostic (if any; does not consume a result slot)
   2. Shutdown timer row
   3. `/t` theme toggle row
   4. Calculator result row
   5. Existing absolute path row (`Open {path}`)
   6. Explicit URL row (`http://`, `https://`, `www.`)
   7. Ranked catalog matches (internal `BULL:` commands included only when query starts with `bull`)
   8. Bare-domain URL row
   9. Web search fallback row (shown only when query is non-empty and no local/synthetic row matched: `No local match. Enter searches {default_engine_label}.`)
- Respect `max_results` (default `8`, user-configurable).

---

## 10. Keyboard Map & Action Matrix

### 10.1 Shortcuts

| Shortcut | Context | Behavior |
| :--- | :--- | :--- |
| `Alt+Space` *(configurable)* | Global OS | Toggle launcher visibility |
| `Ctrl+,` | Launcher focused | Open Settings UI |
| `Ctrl+1` … `Ctrl+8` | Any zone | Activate dock engine 1–8 directly (remembers `last_engine`) |
| `Tab` | Input / List | Enter dock at `last_engine` (initially slot 0) |
| `Tab` | Dock | Next engine (wraps) |
| `Shift+Tab` | Input / List | Enter last dock engine |
| `Shift+Tab` | Dock | Previous engine (slot 0 returns to Input) |
| `←` / `→` | Input (empty, or at end after ~200 ms idle) | `←` enters last dock engine; `→` enters slot 0 |
| `←` | Dock | Previous engine (slot 0 returns to Input) |
| `→` | Dock | Next engine (wraps to slot 0) |
| `Enter` / `Space` | Dock | Activate focused engine |
| `Alt` (held) | Launcher focused | Show `1`–`8` shortcut numbers on dock buttons |
| `↓` / `Ctrl+J` | Input / Dock / List | Move selection down (wraps) |
| `↑` / `Ctrl+K` | Input / Dock / List | Move selection up (from row 0: wraps if `auto_select_first = true`, else returns to Input) |
| `PgDn` / `PgUp` | List | Jump to bottom / top row |
| `←` / `→` | Selected text-file row | Cycle inline actions: `Primary` ↔ `CopyContent` ↔ `RevealFolder` |
| `Enter` | Active row / primary intent | Execute active action |
| `Enter` | No row selected, non-empty query | Search default web engine |
| `Shift+Enter` | App row | Force new instance (skip switching) |
| `Ctrl+Shift+Enter` | App / File / Folder / Path | Run as administrator |
| `Ctrl+O` | App (with exe) / File / Folder / Path | Reveal in file manager |
| `Ctrl+Shift+C` | File / Folder / Path / URL / App | Copy full path, URL, or app title (if no exe path) |
| `Esc` | Dock | Return to Input |
| `Esc` | Input / List (non-empty query) | Clear query |
| `Esc` | Input / List (empty query) | Hide launcher |

Clicking the search indicator in the input bar also opens Settings.

### 10.2 Action Matrix by Item Kind

| Kind | `Enter` | `Shift+Enter` | `Ctrl+Shift+Enter` | `Ctrl+O` | `Ctrl+Shift+C` | `CopyContent` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `ConfigError` | Open config | Open config | Open config | Open config | Open config | Open config |
| `Shutdown` | Run/cancel shutdown | Same | Same | Same | Same | Same |
| `Calc` | Copy result | Same | Same | Same | Same | Same |
| `Path` | Open | Open | Run as admin | Reveal | Copy path | Copy text content |
| `Url` / `WebFallback` | Open in browser | Open in browser | Open in browser | Open in browser | Copy URL | Open in browser |
| `Command` | Run command | Same | Same | Same | Same | Same |
| `App` (running) | Switch window | New instance | Run as admin | Reveal exe *(if any)* | Copy exe *(else title)* | No-op |
| `App` (not running) | Launch | Launch | Run as admin | Reveal exe *(if any)* | Copy exe *(else title)* | No-op |
| `File` / `Folder` | Open | Open | Run as admin | Reveal | Copy path | Copy text content |

### 10.3 Text-File Inline Actions
A file row (or `Path` row) qualifies as a **text file** when its extension (case-insensitive) is one of these **26 extensions**:
`md`, `txt`, `json`, `toml`, `yaml`, `yml`, `csv`, `log`, `ini`, `env`, `xml`, `html`, `css`, `rs`, `ts`, `tsx`, `js`, `jsx`, `py`, `c`, `cpp`, `h`, `hpp`, `ps1`, `sh`, `bat`.

- Expose two inline actions (pointer or `←`/`→` when selected): **Copy file content** and **Open containing folder** (`Ctrl+O`).
- **Content copy limits:** reject files larger than **2 MB** (`2,097,152` bytes) and non-UTF-8 files with a clear inline error.

### 10.4 Post-Action Behavior
- On successful app switch or catalog launch, record frecency and hide the launcher.
- On failed launch for an indexed file/folder, remove the stale item from the catalog, keep the launcher open, and show the error inline (~3 s).

---

## 11. Settings & Configuration

Persist user configuration in any clean, human-editable format under the user's app-config directory with live hot-reload. Write defaults on first run.

### Configurable Settings & Defaults

| Setting | Default | Notes |
| :--- | :--- | :--- |
| `hotkey` | `"Alt+Space"` | Global toggle shortcut (aliases `win`/`meta`, `return`) |
| `shutdown_prefix` | `"/sd"` | Blank disables shutdown timer command |
| `launch_at_startup` | `true` | Synced with OS login startup |
| `theme` | `"system"` | `system`, `dark`, `light` |
| `accent` | `"green"` | User-selectable accent palette |
| `reduced_motion` | `"system"` | `system`, `on`, `off` |
| `ui_scale` | `1.0` | Multiplier on monitor DPI scale (`0.5–1.5`) |
| `position` | `"top"` | `top`, `center`, `bottom` or `custom` on the active monitor |
| `position_x`, `position_y` | `50`, `12` | Custom anchor as percentages of available travel |
| `opacity` | `92` | 50–100 percent when system and app transparency are enabled. Blur what is behind the panel and dock on Windows 11; otherwise use plain alpha. Nothing is painted outside the two surfaces. |
| `auto_select_first` | `false` | `false`: `Enter` searches web until `↓` selects a local result |
| `max_results` | `8` | Maximum visible rows (e.g., `4–12`) |
| `sources.apps.enabled` | `true` | — |
| `sources.apps.priority` | `100` | Ranking weight (`priority / 100`) |
| `sources.apps.exclude` | `["Uninstall*", "*Uninstall", "*Readme*", "*Help*", "*Documentation*", "*Release Notes*"]` | Glob patterns |
| `sources.files.enabled` | `true` | — |
| `sources.files.priority` | `70` | Ranking weight (`priority / 100`) |
| `sources.files.roots` | `[]` | Directories to index recursively |
| `sources.files.exclude` | `["node_modules", ".git", "target", ".next", "dist", "build", "__pycache__", ".venv", "*.tmp", "~$*"]` | Glob patterns |
| `sources.files.include_folders` | `true` | — |
| `sources.files.respect_gitignore` | `false` | — |
| `sources.files.max_depth` | `12` | Per-root traversal depth |
| `sources.files.max_entries` | `200000` | Combined entry cap across all roots |
| `sources.calculator.enabled` | `true` | — |
| `web.default_engine` | `"google"` | Must match a merged engine `id` |
| `web.order` | `[]` | Unique engine IDs in dock order. Move a selected engine with Ctrl+Up or Ctrl+Down. |
| `web.engines` | `[]` | Custom/override engine definitions (see §3.3) |

### Hotkey Recording Rules (Settings UI)
- Suspend the active global hotkey while recording.
- Track left/right modifiers independently in canonical order: `Ctrl`, `Alt`, `Shift`, `Win`; swallow modifier presses so lone `Win`/`Alt` do not trigger OS menus.
- Supported keys: `A–Z`, `0–9`, `F1–F24`, `Numpad0–9`, `Space`, `Enter`, `Tab`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, arrows, punctuation OEM keys, `Pause`, `PrintScreen`.
- Standalone `F1–F24` are allowed without modifiers; all other keys require at least one modifier.
- Unmodified `Esc` or losing focus cancels recording. Unmapped/invalid keys show feedback and remain in record mode.
- First valid key-down captures immediately; roll back to the previous binding if saving fails.

---

## 12. Accessibility & Icon Assets

### 12.1 Accessibility
- Expose semantic roles/names for the search input, result list/rows, and engine dock buttons (with tooltips showing engine label and `Ctrl+N` shortcut).
- Row accessible label format: `"{title}, {kind_name}[, running]"` where `kind_name` is `Error`, `Shutdown Timer`, `Calculator`, `Path`, `URL`, `App`, `File`, `Folder`, `Command`, or `Web Search`.
- Honor OS reduced-motion settings (and the `reduced_motion` override).

### 12.2 Icon Assets (`assets/`)

| Path | Description |
| :--- | :--- |
| `assets/logo/bull.svg` | Master vector logo (bilateral angular bull head with vertical ring magnifier negative space) |
| `assets/logo/bull.ico` | Multi-size Windows application icon |
| `assets/engines/youtube.svg` | YouTube dock icon |
| `assets/engines/youtubemusic.svg` | YouTube Music dock icon |
| `assets/engines/google.svg` | Google dock icon |
| `assets/engines/gemini.svg` | Gemini dock icon |
| `assets/engines/claude.svg` | Claude dock icon |
| `assets/engines/chatgpt.svg` | ChatGPT dock icon |
| `assets/engines/perplexity.svg` | Perplexity dock icon |
| `assets/engines/github.svg` | GitHub dock icon |
