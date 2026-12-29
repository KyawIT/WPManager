# Architecture

WPManager is one Rust process with three parts. WebView2 adds its own processes while the window is open or a video is assigned.

| Part | Code | Responsibility |
|---|---|---|
| Settings app | `src/`, `src-tauri/src/{commands,window,tray}` | Interface, tray, Tauri commands |
| Wallpaper engine | `src-tauri/src/engine` | Video surfaces, playback, recovery |
| System integration | `src-tauri/src/platform` | Displays, image wallpapers, desktop attachment, Windows events |

`state.rs` (`App`) connects them and is the only authority over what is shown. The interface reads a snapshot and listens for `changed` events; it stores no configuration itself. `core/` holds logic without Windows calls: geometry, fit, modes, playback policy and playlist order.

One process keeps memory low. The trade-off is that a crash of the Rust code would stop both the interface and the wallpaper. Crashes of WebView2 are isolated and recovered.

## Applying a wallpaper

1. A command changes the database through `App`.
2. `core::modes::build_plan` turns mode, assignments and displays into images and video surfaces.
3. Images go to `IDesktopWallpaper`. Its position (fill, fit and so on) is global, so if displays need different ones, or the format is not native, each display gets an image rendered at its exact size.
4. Video surfaces go to the engine. New players stay invisible until their first frame, then the old ones are removed.

## Video engine

The engine has its own thread and message loop. Window procedures, hooks and WebView2 callbacks only queue a signal, so state changes never overlap. Each surface is a window that ignores input and holds a WebView2 with one `<video>` element. A span uses one surface over the virtual desktop.

`platform/desktop_host.rs` is the only file that knows about Explorer's undocumented windows. It supports the raised layout of current Windows 11 versions (a layered child of `Progman`, between the icons and the wallpaper) and the classic `WorkerW` layout.

A video plays only when no pause reason applies: user, locked, asleep, display off, on battery, or covered by a fullscreen window. Covered surfaces are suspended after five seconds. All of this reacts to Windows events; there is no polling.

| Event | Reaction |
|---|---|
| Explorer restarts | Surfaces are rebuilt, retrying every half second for up to 30 seconds |
| No desktop for ten seconds | Still images are shown and the error appears in the app |
| Displays change | The layout is read again after 0.4 seconds and applied. Assignments of missing displays are kept |
| A player crashes | It is recreated, up to three times a minute |

## Updates

`updater.rs` reads `latest.json` from the newest GitHub release, downloads the installer and checks its signature, which also covers the version number. Before installing it stores whether the window was open and a wallpaper was active, so the new version continues the same way. If a silent installation fails, that version is only installed again on request. MSI installations are never updated silently, because they need administrator rights.

## Data

SQLite with versioned migrations in `db/migrations`. Displays are identified by their device path, not by number.
