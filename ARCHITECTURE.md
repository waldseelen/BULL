# BULL architecture

Rust library for deterministic search, settings, keyboard dispatch and ranking. The Windows binary owns the UI message loop, tray, graphics and shell interactions. Background work publishes results to the UI by message. No HTTP client or server.
