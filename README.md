# WPManager — Every display. One app.

<p align="center">
  <img src="docs/banner.png" alt="WPManager: image and video wallpapers for Windows 11" width="100%">
</p>

<p align="center">
  <a href="https://github.com/KyawIT/WPManager/actions/workflows/release.yml"><img src="https://github.com/KyawIT/WPManager/actions/workflows/release.yml/badge.svg?branch=main" alt="Build status"></a>
  <a href="https://github.com/KyawIT/WPManager/releases/latest"><img src="https://img.shields.io/github/v/release/KyawIT/WPManager?label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2011-0078D4" alt="Platform: Windows 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="License: MIT"></a>
</p>

WPManager is an open-source wallpaper manager for Windows 11. It shows images and videos on your desktop, behind the icons, and is built for several displays: use the same wallpaper everywhere, a different one on each display, or one picture across all of them.

**Your files stay yours.** WPManager needs no account. It refers to your images and videos where they are and never uploads them. Your library and settings are stored on your PC, in `%LOCALAPPDATA%\com.wpmanager.app`.

**Update checks.** WPManager contacts GitHub to look for new versions, shortly after it starts and then every twelve hours. It sends no usage statistics. Updates are installed only if their signature is valid. To stop automatic checks, turn off **Settings > Updates > Update automatically**.

[Download](https://github.com/KyawIT/WPManager/releases/latest) · [Architecture](docs/ARCHITECTURE.md) · [Measurements](docs/PERFORMANCE.md) · [Limitations](docs/LIMITATIONS.md) · [Development](docs/DEVELOPMENT.md) · [Report a problem](https://github.com/KyawIT/WPManager/issues)

## Install

**[Download WPManager-Setup.exe](https://github.com/KyawIT/WPManager/releases/latest/download/WPManager-Setup.exe)** and open it. It installs for the current user and needs no administrator rights.

The installer is not code signed, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**. To check your download first, compare its SHA-256 value with the one listed on the [release page](https://github.com/KyawIT/WPManager/releases/latest):

```powershell
Get-FileHash "$HOME\Downloads\WPManager-Setup.exe"
```

An [MSI package](https://github.com/KyawIT/WPManager/releases/latest/download/WPManager.msi) is available for installing for all users. It needs administrator rights.

## Quick start

1. Open **WPManager** from the Start menu.
2. Choose **Import media**, or drop images and videos into the window.
3. Select a wallpaper, then **Apply**.

Closing the window keeps your wallpaper running. Right-click the tray icon to pause, switch to the next wallpaper or exit.

![The WPManager library with eight wallpapers](docs/screenshot.png)

## Several displays

Open **Displays** to see your screens in their real arrangement, then choose a mode:

| Mode | Result |
|---|---|
| **Sync** | The same wallpaper on every display |
| **Independent** | A separate image or video for each display |
| **Span** | One image or video across all displays |

![One wallpaper spanning two displays](docs/displays.png)

## Features

- **Images and videos.** Videos play behind the desktop icons, muted unless you turn the sound on.
- **Library.** Search, sort, filter, mark favourites and relocate files that were moved.
- **Playlists.** Change wallpapers on a schedule, in order or shuffled.
- **Pauses when it should.** Videos stop behind fullscreen apps, on battery power and while the PC is locked.
- **Light in the background.** Closing the window removes the interface from memory. See the [measurements](docs/PERFORMANCE.md).
- **Follows Windows.** Dark and light themes, accent colours and an optional start with Windows.

## How it fits together

- The **settings app** is the window you see, built with React and TypeScript.
- The **wallpaper engine** plays videos with WebView2, independently of the window.
- The **system integration** detects displays and sets images through the official Windows wallpaper interface.

The core is written in Rust with Tauri 2. The [architecture](docs/ARCHITECTURE.md) explains the design.

## Good to know

Windows has no official interface for video wallpapers, so a Windows update could affect them. WPManager is designed to show a still image and report the error in that case. The [limitations](docs/LIMITATIONS.md) also list what has not been tested yet.

## Build from source

Install the tools described in the [development guide](docs/DEVELOPMENT.md), then run:

```powershell
git clone https://github.com/KyawIT/WPManager.git
cd WPManager
pnpm install
pnpm tauri dev
```

## License

[MIT](LICENSE)
