<p align="center">
  <img src="assets/logo/bull.svg" width="72" height="72" alt="">
</p>

<h1 align="center">BULL</h1>
<p align="center">A keyboard launcher for Windows. Search the web, switch apps, and open local files from one bar.</p>
<p align="center">
  <strong><a href="https://github.com/waldseelen/BULL/releases/latest/download/BULL.exe">Download BULL.exe for Windows x64</a></strong>
  &nbsp; · &nbsp; <a href="https://github.com/waldseelen/BULL/releases/latest">Release notes &amp; SHA-256</a>
  &nbsp; · &nbsp; <a href="#build-from-source">Build from source</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/launcher-dark.png">
    <img src="docs/images/launcher-light.png" alt="BULL showing a running app, a Markdown file with copy and reveal actions, a folder, and eight web engines" width="600">
  </picture>
</p>

## One query, two destinations

Press <kbd>Alt</kbd> + <kbd>Space</kbd> and type **discord**.

- Press <kbd>Enter</kbd> to search Google.
- Press <kbd>↓</kbd> then <kbd>Enter</kbd> to open the first match. If Discord is already running and selected, BULL brings its window forward.
- Press <kbd>Tab</kbd> to take the same query to a different search engine.

Ordinary queries start with web search. Exact aliases, URLs, calculations and commands have their own actions. Use a filter such as `app:` to keep a search local.

## Get started

1. Download [BULL.exe](https://github.com/waldseelen/BULL/releases/latest/download/BULL.exe), put it in a permanent folder, and run it. The executable includes the icons. No installer or Rust toolchain is required.
2. Open Settings with <kbd>Ctrl</kbd> + <kbd>,</kbd> or right-click the tray icon. **General** controls the global shortcut and launch at sign-in, which is enabled by default.
3. In **Folders & Index → Indexed folders**, choose the folders you want BULL to search. The list starts empty. BULL indexes names and paths under those roots.
4. In **Appearance**, pick a theme, move the bar with the nine-position grid, or set X and Y separately. Scale ranges from 50% to 150%; small scales keep text at a readable size. Background blur needs Windows 11. On older versions the two surfaces are translucent without blur, and with Windows transparency effects off they are solid.

**Prefer Win + Space?** Set it in General. While BULL is running, that combination opens BULL instead of switching keyboard languages. Quit BULL or choose a different shortcut to restore the Windows behavior.

## Try these searches

| Type | What happens |
| --- | --- |
| `app: code` | Show matching applications. |
| `dir: projects` | Find indexed folders. |
| `ext:pdf circuit` | Find PDFs with matching names. |
| `cd P` then <kbd>Tab</kbd> | Complete a directory name. Repeat to cycle through matches. |
| `= (48 + 12) * 3` | Calculate 180. Press Enter to copy the result. |
| `yt ambient music` | Search YouTube in the default browser. |
| `> settings` | Find a built-in command. |

## Make the dock yours

Open **Settings → Web & Dock**. Select an engine and press <kbd>Ctrl</kbd> + <kbd>↑</kbd> or <kbd>Ctrl</kbd> + <kbd>↓</kbd> to move it. The numbered shortcuts follow the new order. Your default engine and keywords stay attached to their engine IDs.

<details>
<summary>See the engine editor</summary>

![Web and Dock settings with a numbered engine list, URL templates, and Move up and Move down controls](docs/images/engines.png)

</details>

To add a search site, choose **+ Engine** and fill in the fields. For example, to search Rust documentation, use the following values.

| Field | Value |
| --- | --- |
| ID | `docs` |
| Label | `Rust Docs` |
| Home URL | `https://docs.rs/` |
| Search URL | `https://docs.rs/releases/search?query={q}` |
| Icon path | Optional local SVG |

Save the engine, then go to **Shortcuts → + Keyword**. Set the shortcut to `rs` and the target to `docs`. Now `rs serde` searches Rust Docs. For a multi-site search, set the target to `docs,github`. Each site receives the query when you run it.

Use **+ Alias** for a direct destination such as a project folder, app, or URL. Select an existing entry to edit or delete it.

## Keyboard reference

| Keys | Action |
| --- | --- |
| <kbd>↑</kbd> / <kbd>↓</kbd> | Select a result. |
| <kbd>Shift</kbd> + <kbd>Enter</kbd> | Launch another instance of an app. |
| <kbd>Ctrl</kbd> + <kbd>.</kbd> | Show available actions, including pinning and creating an alias. |
| <kbd>←</kbd> / <kbd>→</kbd> on a text file | Cycle between opening, copying the contents, and showing the file in Explorer. |
| <kbd>Ctrl</kbd> + <kbd>O</kbd> | Reveal the selected item in Explorer. |
| <kbd>Tab</kbd> / <kbd>Shift</kbd> + <kbd>Tab</kbd> | Move through the dock or complete a directory. |
| <kbd>Ctrl</kbd> + <kbd>1</kbd> … <kbd>8</kbd> | Use a dock slot directly. An empty query opens its home page. |
| <kbd>Esc</kbd> | Leave the dock, clear the query, or dismiss BULL. |

## Local data and updates

Settings live in `%APPDATA%\BULL\config.toml`. Local usage history, the last valid settings backup, and logs live in `%LOCALAPPDATA%\BULL`. Manage history and exclusions in **Privacy**. Web searches open in your default browser.

To update, quit BULL from the tray, replace the executable in place and launch it again. To remove it, disable **Launch at sign-in**, quit BULL and delete the executable. Remove the two data folders only if you also want to erase your preferences and history.

The Windows executable is unsigned. Compare `Get-FileHash .\BULL.exe -Algorithm SHA256` with the checksum attached to the same release.

## Build from source

Use Windows x64, Rust with the `x86_64-pc-windows-gnu` toolchain, and MinGW-w64 with `gcc` and `windres` on PATH.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

The standalone binary is `target\release\bull-native.exe`. To run the interactive Windows tests in a disposable profile, open a PowerShell session in the repository and run the following commands.

```powershell
$env:BULL_TEST_PROFILE = Join-Path $env:TEMP ("bull-test-" + [guid]::NewGuid())
try {
    cargo test --locked --bin bull-native native_profile -- --ignored
    cargo test --locked --test instance -- --ignored
} finally {
    Remove-Item Env:BULL_TEST_PROFILE
}
```

After a change to drawing or windowing, check what Windows actually composites. The test covers the primary screen with a test pattern for a few seconds per scenario, waits until the keyboard and mouse are idle, and writes captures to `target\composition`.

```powershell
cargo test --release --locked --test composition -- --ignored --nocapture
```

[Architecture](ARCHITECTURE.md) · [Product specification](SPEC.md) · [Verification log](PROGRESS.md) · [Legacy source](https://github.com/waldseelen/BULL/tree/legacy)
