# BULL

Native Windows keyboard launcher. See [SPEC.md](SPEC.md) for the product contract and [PROGRESS.md](PROGRESS.md) for verification.

## Run

`dist/BULL.exe` is a single self-contained executable (icons and manifest embedded). Copy it anywhere and start it. `Alt+Space` toggles the launcher, `Ctrl+,` opens Settings. `BULL.exe --hidden` starts in the tray.

## Build

Requirements: Rust (edition 2024) on the `x86_64-pc-windows-gnu` target with MinGW `windres` on `PATH`.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked --release   # -> target/release/bull-native.exe
```

Interactive suites run in an isolated profile and never touch your real settings:

```powershell
cargo test --release --locked -- --ignored --test-threads=1        # native window, instance, 200k ranking
$env:BULL_BENCH=1; cargo test --release --locked --bin bull-native -- --ignored   # latency timings
pwsh -NoProfile -File tests/idle.ps1                                # 5-minute hidden CPU/memory sample
pwsh -NoProfile -File tests/scale.ps1                               # 200,000 real files: memory + hotkey-to-visible latency
```

## Data locations

| What | Path |
|---|---|
| Settings | `%APPDATA%\BULL\config.toml` (live reloaded; last valid copy in `last-good.toml`) |
| History, logs | `%LOCALAPPDATA%\BULL\` |
| Startup entry | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `BULL` |

## Disable startup and remove

1. Settings → General → turn off *Launch at startup* (or delete the `BULL` value under the Run key above).
2. Exit from the tray icon.
3. Delete `BULL.exe`, `%APPDATA%\BULL` and `%LOCALAPPDATA%\BULL`.

BULL makes no network connections of its own; web searches open in your default browser.
