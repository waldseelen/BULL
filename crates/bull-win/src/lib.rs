//! Isolated Windows (Win32 / COM / Shell) integration layer for BULL.
//!
//! All `unsafe` code in the workspace lives in this crate with explicit `// SAFETY:` invariants.

pub mod apps;
pub mod autostart;
pub mod display;
pub mod error;
pub mod foreground;
pub mod icons;
pub mod instance;
pub mod launch;
pub mod system;
pub mod windows;
