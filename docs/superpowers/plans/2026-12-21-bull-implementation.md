# BULL for Windows Implementation Plan

> For agentic workers, use the executing-plans skill after explicit approval. Track completion and evidence in PROGRESS.md.

**Goal** — Deliver a fast, resident, keyboard-first Windows launcher with all twelve sections of the export implemented and verified.

**Architecture** — One native executable and an internal Rust library. A single UI thread owns input, windows, accessibility and presentation. Bounded workers publish catalog changes, icons and the latest query result back to the message pump. Core logic consumes typed values and produces data or actions. Platform code owns Windows handles, I/O, time and side effects.

**Tech stack** — Rust stable x86_64-pc-windows-gnu, Cargo, Win32 through windows, Direct2D, DirectWrite, DWM, serde, toml, url, ignore, notify and resvg. Prefer the installed windres for the manifest and ICO. Use only needed crate features and lock resolved dependencies. Verify GNU linking before considering any other toolchain.

**Spec** — [Design decisions](../specs/2026-12-21-bull-design.md) and the supplied BULL-Export/EXPORT.md. Import the latter as [SPEC.md](../../../SPEC.md) in task 1. Section numbers refer to the export. Merge approved additions and any accepted interaction details from the design into SPEC.md, preserving section numbers. The design takes precedence for explicit exceptions. The plan covers the whole product. A completed early task is a checkpoint, not a release.

## Global constraints

- English UI, design A, glass-editorial preset with green state accents, both themes, no idle animation and no web runtime.
- Keep source files at or below 400 lines. Restrict unsafe calls to documented Windows boundaries. Parse configuration and OS input into typed values. Use structured errors with code, display text and cause. Inject clocks into time-dependent logic.
- Do not embed personal paths or write user queries, clipboard data or file contents to logs. No telemetry, socket listeners or background requests. Disabled sources do no work.
- Use synthetic fixtures and a separate test profile. Never change real autostart, theme, clipboard, scheduled shutdown or elevation state in automation. Never make live web requests in tests. No git commit, push, public release or machine-wide installation.
- All commands run from the project root. Create tests first, run the stated command once to see the expected failure, implement, then repeat. Record actual output and any environmental gaps in PROGRESS.md. Bind UI tests to either an isolated desktop or a test instance with its own identifiers.

## Review focus

1. A hotkey during a pending hide or a second launch must never eat the first character or create a second panel. Tasks 2 and 3.
2. Dock clicks and a monitor DPI change must preserve the input owner and avoid a one-frame rectangular backdrop between surfaces. Task 3.
3. A slow lookup from an earlier query must never overwrite new results or execute the wrong action. Tasks 4 and 8.
4. Overlapping roots, a directory rename and watcher overflow must converge to the same catalog as a fresh scan without exceeding the cap. Task 7.
5. A broken external settings edit or unavailable new shortcut must not lose the working binding or overwrite the user's invalid file. Task 9.

6. Exact aliases and parameterized keywords may share a name. Editing a binding must never silently change another destination. Tasks 4 and 9.
7. A path prefix, a private file or a directory filter must never leak through web fallback, persisted history or diagnostics. Tasks 4, 5 and 7.

## Task 1 — Reproducible native foundation (§1, §12.2)

**Files** — Cargo.toml, Cargo.lock, build.rs, resources/bull.rc, resources/bull.manifest, assets/, src/main.rs, src/lib.rs, src/platform/render.rs, tests/resources.rs and seven root documents.

- Verify the source SHA-256 against the design. Import the specification without altering the original. Compare the ten asset hashes with the export. Establish AGENT.md as pointer, CLAUDE.md for rules, ARCHITECTURE.md for boundaries, SPEC.md for product behavior, MEMORY.md for durable traps, PROGRESS.md for evidence and README.md for usage. Use the seven filenames in the local docs-git template. Follow inherited AGENTS.md rules without creating an eighth root document.
- Test embedded_icons_and_manifest. Expect ten matching inputs, eight engines in slot order, SVG decoding at two scales and a nonempty native icon. Build a PerMonitorV2, asInvoker, GUI-subsystem binary.
- Implement Renderer::new(hwnd: HWND) -> Result<Renderer, AppError>. Render text, the bull logo and one engine icon, resize and recreate the device target. Check the compositor can retain an actually clear gap. Measure a hidden baseline before adding the catalog.
- Verify with `cargo test --test resources`, `cargo build --release --locked` and a native launch in the test profile. Require a visible crisp frame, embedded executable icon and a clean exit without external asset files.

## Task 2 — Lifecycle and global activation (§2)

**Files** — src/platform/{instance,tray,hotkey,window,logging}.rs, src/session.rs, tests/lifecycle.rs.

- Test second_launch_shows, rapid_toggle, focus_grace, query_expiry and hotkey_taken. Simulate focus changes near 350 ms, recheck actual focus at expiry and test restoration at 29.999 seconds versus clearing at 30 seconds. A second process must signal Show, never Toggle, then exit 0.
- Implement Session::transition(&mut self, event: Event, now: Instant) -> Vec<Effect>. Use a per-user instance guard and local signal, a blocking message pump, a reused topmost tool window and a tray icon that recovers after Explorer restarts. Keep Show available on hotkey conflict. Route all six menu items to typed actions. Flush history on Quit.
- Test that explicit Escape dismissal restores the prior valid window without stealing focus after a click-away or a successful launch. Exercise Explorer restart and suspend/resume with hotkey and watcher restoration.
- Add daily local logs and panic capture. Ensure hidden startup, no taskbar or Alt+Tab entry and no drawing while hidden.
- Verify with `cargo test --test lifecycle` and `cargo test --release --test lifecycle -- --ignored --test-threads=1`. Require one instance and no lost first character over 100 real toggle cycles.

## Task 3 — Visual design, input and accessibility (§2, §10.1, §12)

**Files** — src/ui/{panel,dock,theme,layout,input,accessibility}.rs, src/platform/composition.rs, tests/navigation.rs, tests/visual.rs.

- Test focus_zone_transitions as a table covering every shortcut in §10.1. Key assertions include last-engine entry, right wrap, left exit, Shift+Tab, Ctrl+1 through Ctrl+8, the 200 ms caret rule, Alt labels, inline actions, IME composition, Ctrl+J/K and Esc by zone. Ensure Tab visits added engines beyond slot eight.
- Implement navigate(state: &Focus, key: KeyEvent, view: &View) -> Transition. Keep a single focus owner. Compute layout from the cursor monitor work area, DPI, configured scale, position and available height. Reserve stable icon slots. Use one shared action resolver for keyboard and pointer.
- Draw design A on demand. Test blur over light, dark and busy backgrounds. If the native backdrop obscures the gap or breaks the budget, preserve the geometry with a tinted material and compare results. Respect reduced motion and transparency settings. Provide visible focus, names, roles, row labels and engine tooltips through Windows UI Automation.
- Test paste through the same parser for quoted paths with spaces, URLs and decimal commas. Preserve raw keyword spacing. Anchor selection by item identity during icon and ranking changes. Verify higher opacity under reduced transparency and low contrast with no desktop capture.
- Verify with `cargo test --test navigation` and `cargo test --release --test visual -- --ignored --test-threads=1`. Inspect both themes, 100%, 150% and 200% DPI, scale 0.8 and 1.5, top/center/bottom, multi-monitor movement, Narrator and repeated dock clicks. Mark unavailable hardware cases unverified.

## Task 3a — Settings window and behavior model

**Files** — src/config/model.rs, src/ui/settings/{window,navigation,behavior,appearance}.rs, tests/{settings_navigation,behavior}.rs.

- Define typed defaults from §11 and the Settings and behavior section of the design. Use one source of truth for user-facing names, defaults and active values. Keep the default behavior identical to the agreed launcher. Introduce the settings model before query routing, hotkey resolution and ranking consume it.
- Build one reusable native settings window with categorized navigation, Find a setting, keyboard traversal, a narrow layout, accessible labels and a live launcher sample. Exercise all four entry points, Ctrl+F, direct focus on a search result, Escape, Tab/Shift+Tab and focus return. Opening Settings must not trigger a focus-loss race in the launcher.
- Test the behavior options in isolation. Cover default Enter versus first result, explicit aliases, no results, a running app, Shift+Enter, zero and 30-second retention, disabled auto-hide and dock entry from the first or last active engine. Keep directory Tab independent. Confirm the live description matches the actual resolver. Keep shutdown and network protections invariant.
- Verify with `cargo test --test settings_navigation --test behavior`. Review the visual sample in both themes and at high DPI before adding the remaining settings pages.

## Task 4 — Query semantics and action selection (§3–6, §9.4, §10)

**Files** — src/search/{parse,fold,web,calculator,commands,order}.rs, src/actions/resolve.rs, tests/{queries,calculator,actions}.rs.

- Implement parse(raw: &str, settings: &Settings) -> Intent and resolve(view: &View, key: ActionKey) -> Action. Preserve raw alias spacing before trimming. Validate typed URL and path candidates before invoking any OS action. Only HTTP(S) may reach the browser. Reject unsafe custom engines on load.
- Test all eight exact home and search URLs, custom slot replacement, appended engines, monograms, all five keyword aliases and near misses. Assert that `g fft` targets Gemini, ` g fft` does not, and `ğ +&` encodes to `%C4%9F%20%2B%26`. Test Turkish variants and combining dot, half-typed drive and UNC paths, notes.md versus a file and conflicting diagnostic rows.
- Implement a bounded expression parser and formatter with the exact trigger, functions, associativity and unary precedence. Assert `2^3^2 → 512`, `-2^2 → 4`, `0,1+0.2 → 0.3`, `round(-2.5) → -3`, scientific thresholds and suppression of invalid, nonfinite and implicit expressions.
- Test all §10.2 kind/action pairs. With no selection, discord plus Enter emits Google search even if Discord is first. Down plus Enter emits switch. Explicit aliases, primary intents and manually selected diagnostics execute their own actions. Resolve against the currently displayed query generation only.
- Verify with `cargo test --test queries --test calculator --test actions`. Require exact expected actions without calling the shell.

### Task 4a — User shortcuts, routing and scoped searches

**Files** — src/search/{shortcuts,filters}.rs, src/config/shortcuts.rs, tests/{shortcuts,filters}.rs.

- Parse typed targets for apps, files, folders and URLs. Use a stable identifier independent of the editable name. Reject conflicts with reserved syntax or an existing binding of the same type. Resolve explicit modes before ordinary text. Preserve the export's keyword grammar, exact alias behavior and Google fallback outside explicit scopes.
- Test `gh` versus `gh rust`, invalid duplicates, mixed case, `gh `, aliases to absent files, encoded Turkish queries, duplicate URLs, missing placeholders and invalid protocols. Verify two separately saved templates for one website work independently. For a deliberate group, use a recording browser adapter to assert preview count, distinct destinations and no retry after a partial failure.
- Test app, file, directory, extension, calculator and command scopes from the design. Resolve `> theme` to the theme command. Suppress fallback for empty, invalid or disabled scopes. Treat `cd ` as its own input mode before §10.1 dock dispatch.
- Verify with `cargo test --test shortcuts --test filters`.

## Task 5 — First performance gate and ranking (§4, §8–9)

**Files** — src/catalog/{identity,storage,ranking,history}.rs, src/search/worker.rs, tests/{ranking,history,performance}.rs.

- Build a seeded fixture with 200,000 files and folders, repeated prefixes, Turkish names, long paths, collisions and deep matches. Test exact, prefix, fuzzy and path-aware matches including `247 cikmis`, source weights, frecency boosts and deterministic title then identity ties.
- Implement rank(catalog: &Catalog, request: &SearchRequest) -> Vec<Hit>. Keep shared path segments and compact folded keys. Retain only the best requested results. Cancel superseded work and reject obsolete generations. Keep shell icons and filesystem checks out of ranking.
- Implement record_success(id: ItemId, now: SystemTime). Test stable case-insensitive identity across restarts, seven-day halving, cutoff below 0.01, six recent active items, failed-action exclusion and interruption during atomic save.
- Verify with `cargo test --test ranking --test history` and `cargo test --release --locked --test performance -- --ignored --nocapture --test-threads=1`. Measure search time and private working set early. Reserve room for later UI and icon costs before proceeding.

### Task 5a — Personalization and privacy

**Files** — src/catalog/{learning,pins,privacy}.rs, tests/personalization.rs.

- Extend local history with bounded per-query selection counts, pin order and exclusion rules. Test `co` with repeated explicit Code selections against an unrelated high-frequency match. A query-specific boost must not select a row or change what unselected Enter does.
- Test reset, eviction at the configured bound, reload, duplicate pins, unavailable targets, max_results and empty RECENT. Exercise exclusion changes against existing history and pending writes. Assert excluded entries, web searches and unsuccessful actions never teach the ranker. Verify no raw clipboard contents or private paths in diagnostic output.
- Verify with `cargo test --test personalization`. Repeat task 5 performance measurements with the learning table full.

## Task 6 — Installed apps, window switching and icons (§7)

**Files** — src/platform/{apps,windows,icons,launch}.rs, tests/{apps,shell}.rs.

- Implement discover_apps() -> Result<Vec<AppEntry>, AppError> on a COM worker before file discovery. Enumerate shell:AppsFolder, filter display names, deduplicate, resolve executable aliases and verify the configured exclusions with a bounded non-backtracking matcher.
- Implement find_window(app: &AppEntry, windows: &[WindowInfo]) -> Option<WindowId>. Use qualifying Z-order with AUMID before executable path. Test minimized, owned, invisible, tool, cloaked, ambiguous path and disappearing-window cases. Restore and foreground an existing window. Respect Shift and elevation actions. Report failed foreground transfer instead of silently opening a duplicate.
- Load native icons in a bounded background cache with retry. Verify icon-only extraction, fallback glyphs and stable row sizes. Exercise one classic app and one Store app on an isolated interactive desktop.
- Verify with `cargo test --test apps` and `cargo test --release --test shell -- --ignored --test-threads=1`. Require correct Switch/Open behavior, executable and AppsFolder launch order, and one history increment per success.

## Task 7 — Live file catalog (§4.3, §8)

**Files** — src/catalog/{walk,watch,filters}.rs, tests/{index,watch}.rs.

- Implement scan(roots: &[Root], policy: &FilePolicy, sink: &CatalogSink) -> ScanSummary. Start bounded parallel walks after app discovery. Apply §11 exclusions, hidden/dotfile rules, optional gitignore, folder inclusion, max depth 12 and one shared 200,000-entry cap. Deduplicate overlaps, avoid junction cycles and report the cap in the tray.
- Test explicit empty roots, disabled source, inaccessible folders, duplicate roots, create/rename/remove during scan, directory subtree changes, case-only rename, debounce and a missing root returning. Assert that ignored content never appears after either a scan or an event.
- Install watchers without an initial-scan gap. Coalesce changes over about 500 ms, recover from dropped events by reconciling the affected root, and retry missing roots roughly every 60 seconds. Release watchers on reconfiguration. No persisted file catalog.
- Verify with `cargo test --test index --test watch`. Require equivalence to a clean scan and no unnecessary scan on an unrelated setting change.

### Task 7a — Directory completion and diagnostics

**Files** — src/search/directory.rs, src/ui/settings/index.rs, tests/{directory,diagnostics}.rs.

- Implement a distinct directory input state retaining the original prefix, current root identity, candidate snapshot and active suggestion. Complete indexed folders without blocking disk access on Tab. Cancel stale requests on edits. Resolve only configured candidates and never follow a junction out of scope.
- Fixture roots Pictures and Projects, both containing a file named budget.md. Assert `cd P` plus two Tabs visits both roots, a third wraps, Shift+Tab reverses, Esc restores the prefix and `cd Pro` completes uniquely. No preview launches Explorer. Verify Enter after an explicit choice, nested completion, duplicate basenames, spaces, Turkish input, removed roots and the normal dock after leaving the mode.
- Assert `cd Projects\bu` finds only the Projects copy. Verify a disabled source, zero roots, hidden content and no matches emit no web or network actions. Test portable home expansion on two profiles. Drive Settings → Folders & Index from scan events. Verify counts, cap, access errors, missing and restored roots without new polling or logging sensitive paths.
- Verify with `cargo test --test directory --test diagnostics`.

## Task 8 — Action execution and recovery (§3, §6, §10)

**Files** — src/actions/{execute,clipboard,shutdown}.rs, src/platform/{shell,theme}.rs, tests/{execution,shutdown}.rs.

- Implement execute(action: Action, platform: &mut impl Platform) -> Result<Outcome, AppError>. Use typed executors for open, switch, reveal, copy, explicit elevation and browser handoff. Never retry an external action after an uncertain outcome. Remove stale failed file results, keep the panel visible for failures and expire the inline error after about three seconds.
- Test all 26 text extensions, exactly 2,097,152 bytes, one byte over, invalid UTF-8 and a deleted selection. Confirm copied calculator text omits the equals prefix. Verify a late response cannot overwrite or execute the wrong item.
- Implement BULL: Settings, Reindex, Quit and /t. Test both theme values and broadcast against a fake platform. Test shutdown seconds, minutes, maximum bounds, all four cancel aliases, invalid input and a blank prefix. Verify the exact shutdown.exe argument vector with a recorder and no shell.
- Test the approved shutdown and UNC exceptions in the design with recording adapters. Require zero calls on copy/reveal, no shutdown before explicit zero-second confirmation and no UNC probe until activation. Failed UNC activation yields an inline error and zero browser calls.
- Add src/ui/quick_actions.rs and tests/quick_actions.rs. Use the same action resolver for context actions and keyboard shortcuts. Test Ctrl+. with each supported kind, keyboard selection, Escape, Open with, terminal working directory with spaces, text limits, pin/unpin and alias creation. Never interpolate a selected path into a command string. Verify with `cargo test --test quick_actions`.
- Verify with `cargo test --test execution --test shutdown`. Require no real OS shutdown, registry mutation or browser launch in this suite.

## Task 9 — Settings integration and persistence (§2, §3.3, §11)

**Files** — src/config/{load,save,reload}.rs, src/ui/settings/{general,sources,engines,recorder,preferences}.rs, src/platform/startup.rs, tests/{settings,hotkey}.rs.

- Implement load_settings(text: &str) -> Result<Settings, ConfigDiagnostic>. Serialize all §11 settings to %APPDATA%/BULL/config.toml. Keep local history and daily logs under %LOCALAPPDATA%/BULL. Use same-directory temporary writes, validation and atomic replacement. Recover the last valid settings after restart without destroying malformed input.
- Test custom engine validation, invalid default engine, partial edits, atomic editor replacements, an invalid first load, line diagnostics, self-write loops and recovery. Reserve a pinned error row outside max_results. Sync per-user launch at startup with the quoted executable and --hidden flag. Keep the export's startup default true in production only.
- Implement every control and the hotkey recorder in §11, covering modifier sides, canonical ordering, OEM keys, standalone F1–F24, Escape, focus loss and conflicts. On save failure restore the previous active registration. Ensure the tray and settings agree.
- Add src/ui/settings/{shortcuts,privacy}.rs and tests/shortcut_editor.rs. Exercise New, Edit, Delete, cancellation, restart, keyword reset, template reassignment and group membership entirely by keyboard. Include the optional icon, encoded preview without network I/O, portable paths, search history reset, exclusion editing and pin reorder. Protect referenced templates from silent deletion. Keep active bindings on malformed input or failed writes. Exercise both UI and external TOML edits using the same validation. Verify with `cargo test --test shortcut_editor`.
- Verify with `cargo test --test settings --test hotkey`. Walk every setting by keyboard and reload the saved file in a second test session.

### Task 9a — Verify preference changes end to end

**Files** — tests/{preferences,settings_recovery}.rs, src/ui/settings/preferences.rs.

- Map every §11 field and each approved behavior option to a reachable editor. Test keyboard-only edits, save, UI readback, external TOML reload, restart and runtime effect in an isolated profile. Check that reordering engines remaps dock numbers, preserves stable keyword targets and retains the selected engine by identity.
- Exercise individual and section resets with custom roots, aliases, groups, pins and learned data. Require preservation of user-created content. Test independent confirmed history resets. Verify Escape discards uncommitted edits and invalid changes leave the active profile usable.
- Simulate a write failure and an external edit while a shortcut is open. Verify rollback, visible conflict handling and no silent overwrite. Count side effects. Appearance changes trigger zero scans and hotkey registrations. Removing a root stops its watcher without touching files. Closing Settings releases preview resources.
- Verify with `cargo test --test preferences --test settings_recovery`. Include a live keyboard-only walkthrough in release acceptance. Document any unreachable setting or preference requiring a restart as a release gap.

## Task 10 — Release acceptance (§1–12)

**Files** — tests/{acceptance,performance}.rs, README.md, PROGRESS.md and dist/BULL.exe.

- Run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --all-targets`, `cargo test --locked --release` and `cargo build --locked --release`. Require exit 0 with no suppressed diagnostics. Inspect ignored tests individually and run all named interactive suites in their isolated environment.
- Run `cargo test --release --locked --test acceptance -- --ignored --test-threads=1`. Verify first run in a clean profile, startup visibility, repeated invocation, conflict notification, config repair, keyboard-only navigation, tray exit, restart history, external file changes, sleep/resume, high DPI and English UI Automation labels. Include the exact discord example in both selected and unselected states.
- In one clean-profile acceptance run create a folder alias and two URL searches, change their keys, restart, verify dispatch, then remove the shortcuts and confirm target files remain. Recheck `cd P` cycling during indexing, scoped matching, pinning, learning reset, privacy, Ctrl+. and ordinary Tab routing. Repeat with a malformed external edit and recover without losing saved settings.
- Run the release performance command from task 5 against the final executable. Record OS, CPU, display refresh rate, power mode, catalog counts, path length distribution, icon cache state and machine load. Measure the process, excluding the test harness. Use 1,000 and 200,000 entries. Include the app catalog and warm icons. Report peak indexing and steady private working set in decimal MB.
- After settling, sample CPU for five hidden minutes with all configured roots present. Measure process CPU time divided by wall time and logical processors. Count paint/present work and observe network activity during idle, live changes and typing. Check a missing-root case separately. Distinguish browser and OS activity from the launcher.
- Across at least 200 warm toggles and 1,000 edits per fixture, report p50, p95 and worst latency. Correlate input timestamps with actual frame presentation via a Windows trace. Report CPU-side render submission separately when display timing is unavailable. Never substitute ranking-only time for displayed latency. Report missed budgets at the actual monitor refresh rate.
- When a gate fails, reproduce, change the smallest responsible component and rerun that gate and its dependents. Record measured trade-offs. Do not downgrade visual fidelity or relax targets silently. Publish no performance claim without the trace or corresponding counters.
- Copy the release binary to dist/BULL.exe, verify `Get-FileHash -Algorithm SHA256 -LiteralPath .\dist\BULL.exe` against the build output and launch from a clean folder without the source tree. Document dependencies, known gaps, disable-startup and removal steps. Keep all measurements and actual verification results in PROGRESS.md.

## Execution boundary

The initial directory contains planning material only. Approval of this plan authorizes the documented source, dependencies, local builds and isolated verification within the BULL project. It does not authorize a Git commit, publication, a permanent installation or changing the user's live Windows settings during testing.
