# BULL for Windows · Design for review

## Purpose and source of truth

Build a personal keyboard launcher for Windows x64. The user should be able to act on a thought without touching the mouse, waiting for a scan or losing the first keystroke. Keep the project suitable for a later public release. Publishing, an installer, signing, an updater, accounts and telemetry are outside this delivery.

The product contract is the supplied BULL-Export/EXPORT.md, SHA-256 8242E0F2878289B7A5DB6DA575FD2C8FF88D158EF91EB4073931EFE95BCB0562, all twelve sections. Import it once as the root SPEC.md at implementation time and preserve its section numbering. Use all ten supplied assets. This document records the decisions made after the export. Product behavior belongs in SPEC.md once implementation starts.

## User decisions

- English UI, including errors, tooltips, settings and accessibility names. Retain Turkish search folding, decimal commas and command aliases.
- Use design A. Center a separate translucent pill of engine icons below the frosted results panel. Keep the bull search indicator, caret, current Enter action, native file or app icons, subdued context and a green running indicator. Avoid visual jumps during icon loading. Place the group on the cursor monitor and apply the configured position and scale.
- No selected local result on first input by default. With Discord running, typing discord then Enter searches Google. Down then Enter switches to Discord. Preserve primary intents and exact keyword routing. Preserve asymmetric wrap in §10.1 including leaving the first engine to the left and returning to the first from the right. Remember the last activated engine.
- Index only configured directories. Never expand the scan to an entire drive implicitly. Opening an existing absolute path remains independent of catalog membership.
- Responsiveness and low idle cost take priority. Keep the same silhouette, spacing, text and icons if a lighter material is needed.

## Approved additions

- Create, edit and delete aliases, search keywords and URL query templates in Settings by keyboard. Support multiple saved searches and directory-scoped search with Tab completion.
- Include local query learning, Quick Actions, search filters, pins, privacy exclusions and index diagnostics. Retain the uncluttered design A.
- Preserve first input and selection during asynchronous updates. Restore the prior window on explicit dismissal when valid. Handle smart paste, portable paths, Explorer restart, sleep recovery and adaptive transparency.
- Override §10.2 for shutdown. Only Enter or direct activation of the relevant action may schedule or cancel. Require separate confirmation for zero seconds. Ignore copy, reveal and unrelated shortcuts.
- Defer UNC verification until explicit activation. Unavailable paths show an inline error and never fall back to web search.
- Treat Settings and configurable launcher behavior as core UI. Every user preference must be editable without opening a configuration file.

## Proposed interaction details

### Settings and behavior

Use a separate English window in the same visual language as design A. Open or focus it with Ctrl+comma, the bull indicator, the tray or BULL: Settings. A searchable sidebar keeps navigation separate from the launcher dock. Ctrl+F focuses Find a setting. A match takes the user directly to the control. Provide a short plain-English explanation, keyboard focus, accessible names and a visible default for each preference. Show advanced options on demand.

The following grouping and extra controls are proposals for review. Preserve the export and the agreed keyboard behavior on a fresh profile.

| Section | Controls and behavior |
| --- | --- |
| General | Launch at startup, global hotkey recorder, conflict feedback, Open config and local log location. |
| Behavior | Hide on focus loss, previous query retention in seconds (30 by default, zero clears immediately), Enter behavior for ordinary queries, switch to a running app or request a new instance, shutdown prefix and disable option. Explain exceptions next to each control. |
| Search | Result limit, app and file source toggles, priorities, app exclusions, calculator, query learning switch, recent items visibility and pin management. |
| Folders & Index | Add, change or remove roots, exclusions, folder inclusion, gitignore, depth and entry limits, Reindex and diagnostics. Removing a root only changes the catalog. |
| Shortcuts | Manage aliases, search keywords, query templates and groups. Include a local preview and conflict detection. |
| Web & Dock | Default engine, engine definitions, icons, order and whether Tab remembers the last used engine or starts at the first. Show the resulting Ctrl+1 through Ctrl+8 bindings. |
| Appearance | System, light or dark theme, accent, UI scale, position, reduced motion and transparency preference with a live sample of design A. Respect Windows accessibility settings. |
| Privacy | History exclusions, reset learned rankings and clear recent usage as separate actions with confirmation. Preserve aliases, pins and templates. |

Use one preference for ordinary Enter behavior backed by `auto_select_first`. Show the example `discord → Search Google` or `discord → Switch to Discord` using the active engine and app behavior. Explicit aliases, primary intents, directory completion and manually selected rows keep their own rules. Shift+Enter always requests a new instance. Changing dock order changes numbered slots without rewriting keyword targets. Keep original ordering by default.

Apply simple valid changes immediately. Save a multi-field editor as one unit. Escape cancels unsaved edits. A failed write restores the last working setting and displays a local error. If a config reload conflicts with an unsaved edit, offer to reload or review before replacing it. Allow a single preference or the current section's preferences to be restored to defaults without erasing user-created shortcuts, engines, pins, roots or history. Confirm any destructive data operation separately.

Settings must never allow bypassing shutdown confirmation, web protocol restrictions, clipboard limits or UNC protections. An appearance change must not restart the catalog or rebind the hotkey. A valid change must survive restart and update the affected UI, tray or worker without restarting the application.

### Shortcuts and URL queries

Settings → Shortcuts offers New, Edit and Delete for aliases and keyword searches. Preview before Save, confirm deletion, support Escape to cancel, apply valid changes immediately and persist across restarts. Deleting a shortcut leaves its target untouched. Allow changing or removing built-in keyword bindings and restoring defaults without removing dock slots.

An exact alias targets one app, directory, file or HTTP(S) URL. A keyword plus an ASCII space and nonempty text selects a search. Thus `gh` can open GitHub while `gh rust` searches repositories. Retain §3.4 case sensitivity for keywords. Reject duplicates within each type and collisions with reserved commands. Never accept shell commands. Ordinary input retains the Google default.

Allow many named URL templates, including multiple searches on a single site. Each HTTPS template contains exactly one `{q}`. Preview encoded URLs locally with sample text and an optional local icon. A keyword selects one template by default. An explicitly created group can link several templates to one keyword. Show destinations and count before Enter, then hand off each distinct URL once. No accidental grouping, prefetch, logging of queries or automatic retries after partial failure.

### Directory mode

Leading `cd ` offers configured root names and folder aliases. Resolve `~\` against the user profile. Never add an unconfigured directory to the index implicitly. Offer Add folder for local roots. Preserve direct path opening. Never invoke a shell for completion.

With Pictures and Projects configured, `cd P` then Tab previews a completed folder name in the input and highlights it without opening Explorer. Tab and Shift+Tab cycle in stable forward and reverse order from the original prefix. Show full paths for duplicate names. Enter opens the displayed suggestion. Without an explicit choice an ambiguous prefix keeps the candidates visible. Typing a separator accepts the preview and descends. A unique match completes directly with a trailing separator. Escape restores the prefix before normal clear/hide behavior.

For `cd Projects\bu`, search files and folders recursively under Projects only. Tab completes immediate child folders only. Down and Enter open the selected hit. Spaces in names are literal. Empty results, forbidden paths and incomplete scans never trigger a web search. Keep normal dock navigation outside directory mode. Freeze candidate order during a completion cycle.

### Personalization and actions

- Learn successful explicit local selections by folded query and item identity. Bound storage to 1,000 query keys with least-recently-used eviction and reset. Exclude web requests, clipboard contents, failures and private paths. Learned rank never changes the default Enter action.
- Ctrl+. opens Quick Actions for the selected result. Offer Open, Open with, Open containing folder, Copy path, Copy content, Open in terminal, Pin/Unpin and Create alias only when applicable. Supply the directory as a working directory. Escape restores selection. Keep Ctrl+K for upward navigation.
- Support `app:`, `file:`, `dir:`, `ext:pdf circuit`, `= 25*4` and `> theme` as explicit scopes. No scoped query goes to web fallback. Honor disabled sources.
- Show up to four user-ordered pins above recents within the result limit without duplicates. Support apps, files, folders and URLs. Preserve the original empty state without pins.
- History exclusions remove matching past and future usage from recents and learning. Suppress excluded queries on reshow. Explicit pins and aliases remain user-managed. Keep history privacy separate from index exclusions.
- Settings → Folders & Index shows counts, per-root status, limits, inaccessible locations and last scan errors. Use existing events without polling.
- Honor OS transparency preferences and increase opacity when contrast is insufficient without capturing the desktop or running a hidden rendering loop.

## Proposed implementation decisions

Rust on the existing Windows GNU toolchain, Win32, Direct2D, DirectWrite and system composition. No embedded browser or idle render loop. Validate transparency, input and accessibility together before investing in visual details. Use one input owner for the panel and dock. An owned nonactivating dock surface is an option if the compositor cannot preserve the clear gap. Keep focus, DPI, movement, hide and destruction atomic for the group. Use a separate English Settings window.

Use local TOML settings and atomic history. Until the user selects a folder, the proposed file roots list is empty. The export gives placeholders, not concrete folders. New engines beyond slot eight are accessible by pointer and keyboard, with Ctrl+number reserved for the first eight. For an explicit keyword search, Enter activates the assigned search. A configuration diagnostic can be selected to edit the file but does not steal an unselected primary intent. For /t with a forced theme, update the forced preference to follow the new OS value and leave system mode unchanged when already following the OS.

Use a local, user-scoped instance signal. A hidden process waits for Windows messages, filesystem events and due deadlines. No continuous rescans. Only missing roots need periodic checks. All shell, icon, filesystem and ranking work that might block input runs off the UI thread. Preserve the newest query against late results. Do not send queries to any service until a user explicitly invokes a web action. Use local roots for normal operation. Windows may access a network share for a user-supplied UNC path. Do not probe remote paths while typing.

## Acceptance targets

Measure a release binary on the user's Windows machine. Proposed definitions for the agreed numbers are an average of at most 0.1% whole-machine CPU when hidden and quiet, zero hidden frames and zero app network connections. Aim for private working set under 30 MB with a small catalog and under 100 MB at 200,000 entries. Target p95 below 50 ms from hotkey receipt to first presented frame and below 16 ms from input to updated presented results. Track worst cases, cold startup and transient peak memory separately. A missed target remains visible and requires a measured change or an explicit revised target.

## Safety and delivery

Use isolated test data and substitute action executors for shutdown, elevation, startup registration, theme changes and browser launch. Never shut down the user's computer to prove a test. Deliver a release executable with embedded icons, sources, lockfile, operating instructions, measurements and a list of unverified cases. No commits or publication are part of plan approval.
