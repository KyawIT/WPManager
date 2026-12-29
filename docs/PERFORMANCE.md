# Measurements

Measured on 29 December 2026 with the release build: Intel Core i5-9400F (6 cores), GeForce RTX 2060, Windows 11 build 26300, displays 3440 × 1440 and 1920 × 1080. Each value covers ten seconds with the window closed. The test clip is 3840 × 2160, H.264, about 50 fps.

CPU is percent of **one core**; divide by six for the Task Manager value. Memory is the private working set of the app and all its WebView2 processes.

| Situation | CPU | Memory | GPU video decode |
|---|---|---|---|
| Image wallpaper | 0.29 % | 9 MB | 0 % |
| One 4K video | 16.4 % | 249 MB | 39 % |
| Two 4K videos (sync) | 27.1 % | 325 MB | 62 % |
| 4K video across both displays | 17.7 % | 269 MB | 41 % |
| One 4K video, paused by the user | 0.29 % | 234 MB | 0 % |
| One 4K video, locked (simulated) | 0.15 % | 203 MB | 0 % |

These are single runs on a PC in normal use, so small differences mean nothing.

## Memory over time

A 4K video on both displays ran for ten minutes in the installed app. Private memory of all processes moved between about 480 and 565 MB without a lasting rise. The app itself stayed at 11 MB; the variation came from the WebView2 GPU process. (Private memory is higher than the private working set used above.) Runs of several hours have not been measured.

## Frame-rate limit

Drawing the spanning 4K video through a canvas at a fixed rate, compared with normal playback:

| | CPU | GPU video decode | GPU 3D |
|---|---|---|---|
| Normal | 17.7 % | 41 % | 1.1 % |
| Canvas, 30 fps | 31.8 % | 43 % | 4.2 % |
| Canvas, 15 fps | 14.2 % | 39 % | 1.4 % |

Decoding is the main cost and stays the same, and at 30 fps the CPU load rises. That is why there is no such setting. A video exported at a lower frame rate or resolution does save resources.

## Measuring again

Start the app with `--perf` and read the newest file in `%LOCALAPPDATA%\com.wpmanager.app\logs`. The GPU values come from the Windows counter `GPUEngine`, which Task Manager also uses.
