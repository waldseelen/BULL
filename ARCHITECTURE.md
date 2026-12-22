# BULL architecture

Rust library for deterministic search, settings, keyboard dispatch and ranking. The Windows binary owns the UI message loop, tray, graphics and shell interactions. Background work publishes results to the UI by message. No HTTP client or server.

## Launcher composition

The Direct2D launcher draws the input, results, and engine dock into a layered window. `src/glass.rs` shares the panel geometry with a non-activating Windows backdrop. The backdrop follows the launcher, leaves the gap between panels clear, and hides with the launcher. Unsupported desktops retain the theme surface. The launcher never samples the desktop.

Settings and dock shortcuts resolve the same engine IDs through `Config::dock`. Reordering changes the display slots without changing the default provider or keyword destinations.
