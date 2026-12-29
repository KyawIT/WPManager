//! Plays videos behind the desktop icons without the rest of the application.
//!
//!     cargo run --example desktop_proof -- span 20 video.mp4
//!     cargo run --example desktop_proof -- each 20 a.mp4 b.mp4

use std::sync::Arc;
use std::time::Duration;

use wpmanager_lib::core::fit::FitMode;
use wpmanager_lib::core::geometry::{virtual_bounds, Rect};
use wpmanager_lib::engine::{EngineEvent, EngineHandle, EngineOptions, Surface};
use wpmanager_lib::platform::monitors;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().with_env_filter("debug").init();
    unsafe {
        use windows::Win32::UI::HiDpi::*;
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mode, seconds, files @ ..] = args.as_slice() else { return Err("see the file header".into()) };
    let found = monitors::enumerate()?;
    println!("{found:#?}");
    let rects: Vec<Rect> = found.iter().map(|m| m.rect).collect();
    let surface = |key: &str, rect, monitors, file: &str| Surface {
        key: key.into(), rect, monitors, path: file.into(), fit: FitMode::Fill,
    };
    let surfaces = if mode == "span" {
        vec![surface("*", virtual_bounds(&rects).ok_or("no monitors")?, rects, &files[0])]
    } else {
        found
            .iter()
            .enumerate()
            .map(|(i, m)| surface(&m.id, m.rect, vec![m.rect], &files[i % files.len()]))
            .collect()
    };
    let data = std::env::temp_dir().join("wpmanager-proof");
    let sink = Arc::new(|e: EngineEvent| println!("EVENT {e:?}"));
    let engine = EngineHandle::start(data, EngineOptions::default(), sink)?;
    engine.set_surfaces(surfaces);
    std::thread::sleep(Duration::from_secs(seconds.parse()?));
    engine.shutdown();
    Ok(())
}
