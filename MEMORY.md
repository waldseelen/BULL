# Integration notes

- Preserve raw spacing until keyword routing has run. The normal Enter action is distinct from activating a selected result.
- Keep dock entry and directory completion in separate focus contexts.
- Compile binary resources with GNU windres on the GNU Rust target.
- Do not put a DWM system backdrop (`DWMWA_SYSTEMBACKDROP_TYPE`) behind the launcher. A window that is never active gets the solid fallback over its whole rectangle, and window regions do not clip it.
- Canvas captures, DWM attribute values and `IsWindowVisible` cannot show a compositing fault. Only a screen capture over a known background can (`tests/composition.rs`).
