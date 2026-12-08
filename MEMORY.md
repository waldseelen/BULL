# MEMORY.md — Durable Non-Obvious Traps

Only durable engineering traps live here. No dates, no checkboxes, no crate version pins.

---

## 1. Windows Foreground Focus Lock (`SetForegroundWindow`)
- Windows blocks background processes from stealing focus via `SetForegroundWindow` unless the calling thread shares input state with the current foreground window or satisfies the foreground lock rules.
- Pressing a registered global hotkey (`WM_HOTKEY`) normally grants foreground permission briefly, **but** tray menu clicks, second-instance named-event wakeups, and rapid hide/show toggles can miss that window.
- `bull-win::foreground` must handle this explicitly: `AllowSetForegroundWindow(ASFW_ANY)` on the sender (or `AttachThreadInput` against the current foreground thread's queue, `BringWindowToTop`, `SetForegroundWindow`, then immediately detach). Never leave `AttachThreadInput` attached on error paths.

## 2. `shell:AppsFolder` vs Start Menu `.lnk`
- Enumerating `FOLDERID_AppsFolder` via `SHGetKnownFolderItem` + `IEnumShellItems` returns **both** classic Win32 Start Menu shortcuts and UWP/Store apps in one deduplicated shell namespace.
- Do not add a separate Start Menu `.lnk` walker; it duplicates every classic app and creates split frecency history.
- Some Store apps have only an AppUserModelID (`PKEY_AppUserModel_ID`) and no `.exe` path. Launch them via `ShellExecuteW("open", "shell:AppsFolder\\<AUMID>")`.

## 3. Running Window Detection for Electron / Chromium / Store Apps
- Multi-process apps (VS Code, Antigravity, Chrome, Discord) spawn child processes with the same `exe_path`. Match only **visible, non-cloaked (`DWMWA_CLOAKED == 0`), non-tool (`WS_EX_TOOLWINDOW` unset) top-level windows** with an empty owner (`GetWindow(hwnd, GW_OWNER) == 0`).
- UWP apps are hosted inside `ApplicationFrameHost.exe`; matching by `exe_path` alone will group unrelated UWP apps together. Prefer matching `PKEY_AppUserModel_ID` on the window's `IPropertyStore` (`SHGetPropertyStoreForWindow`) first, falling back to normalized process image path.
- If the matched window is minimized (`IsIconic`), call `ShowWindow(hwnd, SW_RESTORE)` before bringing it to the foreground.

## 4. `eframe` / `egui` Zero-CPU Idle & Transparent Notch Window
- `egui` repaints on demand by default, **unless** a widget calls `ctx.request_repaint()` unconditionally or an animation fails to converge.
- Verify that `Visibility::Hidden` and `Visibility::Shown` (with no active animation) never call `request_repaint()` or `request_repaint_after(...)`.
- Never resize the OS window every animation frame (DWM compositing stutters on Windows). Allocate or resize the OS window once per discrete row-count change, and animate content opacity/translation inside the fixed surface.

## 5. Turkish Case Folding Before `nucleo`
- Standard ASCII/Unicode lowercase maps `İ` (`U+0130`) to `i\u{0307}` (two code points) and leaves `ı` (`U+0131`) distinct from `i`, breaking fuzzy matching for Turkish queries like `cikmis` vs `Çıkmış` or `istanbul` vs `İstanbul`.
- Always pass both indexed haystack strings and user queries through `bull_core::normalize::fold_tr` before feeding `nucleo`. Keep the original display string untouched for rendering and match-index mapping.

## 6. Two-Way Contract: Theme Tokens & Grep Gate
- `crates/bull/src/theme.rs` is the sole owner of all `Color32::from_*` and hex color values.
- `CLAUDE.md` §8 runs a grep gate over `crates/bull/src` excluding `theme.rs`. Any inline color in a UI module fails the gate.
- Brand SVGs in `assets/engines/*.svg` are exempt because they are static asset files, not Rust source.

## 7. Global Hotkey Conflict (`Alt+Space`)
- PowerToys Run binds `Alt+Space` by default. If `RegisterHotKey` fails with `ERROR_HOTKEY_ALREADY_REGISTERED`, BULL must **not** exit; it must stay running in the tray, notify the user via tray tooltip/balloon, and keep `Show BULL` in the tray menu functional.
