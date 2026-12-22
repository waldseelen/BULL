# BULL architecture

Rust library for deterministic search, settings, keyboard dispatch and ranking. The Windows binary owns the UI message loop, tray, graphics and shell interactions. Background work publishes results to the UI by message. No HTTP client or server.

## Launcher composition

The Direct2D launcher draws the input, results, and engine dock into a per-pixel layered window. `bull::surfaces` defines the two floating shapes; painting, the blur and the composition test all read it. Nothing is painted outside those shapes, including shadows.

`src/glass.rs` keeps a second, non-activating window directly beneath the launcher. It holds one Windows.UI.Composition visual per surface: the host backdrop brush clipped to the same rounded rectangle. A window region lets clicks in the gap and corners reach the window below. The blur follows the launcher and hides with it, and is created only when a translucent launcher is first shown. Where it cannot be created (before Windows 11), the surfaces keep plain alpha. DWM composites the blur; the launcher never reads desktop pixels.

`tests/composition.rs` checks the composited result against a known background.

Settings and dock shortcuts resolve the same engine IDs through `Config::dock`. Reordering changes the display slots without changing the default provider or keyword destinations.
