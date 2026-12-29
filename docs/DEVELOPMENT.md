# Development

## Setup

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

## Releases

[release.yml](../.github/workflows/release.yml) runs on every push to `main` that changes more than documentation. It tests the app, builds both installers, signs them and publishes a GitHub release. Installed copies look for a new release shortly after starting and then every twelve hours.

The patch number rises by itself. For a bigger step, set `version` in `package.json`, for example to `1.1.0`.

Updates are signed with the repository secret `TAURI_SIGNING_PRIVATE_KEY`. Installed copies accept only updates signed with the matching key, so keep a backup of it. If it is lost, everyone has to install the next version by hand. Forks need their own key: run `pnpm tauri signer generate`, then change `pubkey` and `endpoints` in `src-tauri/tauri.conf.json`.
