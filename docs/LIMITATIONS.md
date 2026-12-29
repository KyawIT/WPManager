# Limitations

## Windows

- Windows has no public API for video wallpapers. The attachment behind the icons relies on Explorer's internal windows, so a Windows update can break it. WPManager then shows still images and reports the error.
- Image wallpapers stay set after WPManager exits, as with any wallpaper. Videos end with the app.
- `IDesktopWallpaper` has one fit mode for all displays. WPManager works around this with rendered images.

## Playback

- **No frame-rate limit.** The setting was left out on purpose. WebView2 cannot limit decoding, and drawing through a canvas at a lower rate did not reduce it. See the [measurements](PERFORMANCE.md).
- A looping video pauses for about 100 ms when it restarts.
- Formats depend on WebView2: MP4 with H.264 and WebM work. HEVC needs the codec from the Microsoft Store.
- A spanning video is covered only when all displays are covered.
- Turning hardware decoding on or off restarts the players.

## Not verified

These could not be tested on the development PC (Windows 11 build 26300, two landscape displays at 100 % scaling, no battery):

| Area | What was checked instead |
|---|---|
| Real lock, sleep and wake | The same Windows messages, sent by hand |
| Unplugging and reconnecting a display | Unit tests of the assignment logic |
| Scaling other than 100 %, portrait displays, negative coordinates | Unit tests of the geometry |
| Battery operation | Unit tests of the playback policy |
| Classic desktop layout of older Windows versions | Nothing; the code path has not run |
| Mouse hover over the maximise button (Snap Layouts) | The button reports itself correctly to Windows |
| Installing the MSI | It was built and unpacked, not installed |
| Windows' own video wallpaper feature running at the same time | Nothing |
