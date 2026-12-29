# WPManager

A Windows 11 wallpaper manager for images and videos, with independent, synchronised and spanning wallpapers on several displays. Built with Rust, Tauri 2, React and WebView2.

- **Sync**: the same wallpaper on every display.
- **Independent**: a separate image or video for each display.
- **Span**: one image or video across the whole desktop, using the real display positions.
- Library with search, filters, favourites and playlists. Your files are referenced, not copied.
- Videos play behind the desktop icons and pause when nobody can see them.
- Closing the window removes the interface from memory. The wallpaper keeps running from the tray.

See [architecture](docs/ARCHITECTURE.md), [limitations](docs/LIMITATIONS.md) and [measurements](docs/PERFORMANCE.md).

## Install

Run one of the installers from `src-tauri/target/release/bundle`:

| File | Scope |
|---|---|
| `nsis/WPManager_<version>_x64-setup.exe` | Current user, no administrator rights |
| `msi/WPManager_<version>_x64_en-US.msi` | All users, needs administrator rights |

The installers are not code signed, so SmartScreen may show a warning. WebView2 is part of Windows 11; if it is missing, the installer downloads it.

Data is stored in `%LOCALAPPDATA%\com.wpmanager.app`: the database, the thumbnail cache, logs and the WebView2 profiles.

## Development setup

```powershell
winget install --id OpenJS.NodeJS.LTS -e
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
npm install -g pnpm
rustup default stable-msvc
```

Open a new terminal, then:

```powershell
pnpm install
pnpm tauri dev
```

| Variable or flag | Effect |
|---|---|
| `WPM_DATA_DIR` | Uses another data folder, so development does not touch your library |
| `WPM_LOG` | Log filter, for example `debug` |
| `--perf` | Logs CPU and memory of the app and its WebView2 processes every five seconds |

## Tests

```powershell
pnpm test
```

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

The desktop tests use the real desktop. They show test wallpapers for a few seconds and then restore yours. Exit WPManager first.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test desktop -- --ignored
```

Lint:

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

## Build the installers

```powershell
pnpm tauri build
```

Tauri downloads NSIS and WiX 3 on the first build. The MSI step can only run on Windows, and WiX relies on the optional Windows feature **VBSCRIPT**. If `light.exe` fails, add it under Settings > System > Optional features. To build only the NSIS installer, use `pnpm tauri build --bundles nsis`.
