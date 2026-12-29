//! Tests against the real Windows desktop. They change the wallpaper for a few seconds and put
//! it back, so they only run on request:
//!
//! ```text
//! cargo test --test desktop -- --ignored
//! ```

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::core::w;
use windows::Win32::UI::Shell::DESKTOP_WALLPAPER_POSITION;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetSystemMetrics, SM_CMONITORS, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use wpmanager_lib::core::fit::FitMode;
use wpmanager_lib::core::geometry::{virtual_bounds, Rect};
use wpmanager_lib::core::modes::ImageTarget;
use wpmanager_lib::engine::{EngineEvent, EngineHandle, EngineOptions, EngineStatus, PlayState, Surface};
use wpmanager_lib::platform::com::ComGuard;
use wpmanager_lib::platform::static_wallpaper::DesktopWallpaper;
use wpmanager_lib::platform::{imaging, monitors};

static DESKTOP: Mutex<()> = Mutex::new(());

/// Only one test may use the desktop at a time.
fn exclusive() -> MutexGuard<'static, ()> {
    DESKTOP.lock().unwrap_or_else(|p| p.into_inner())
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wpmanager-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Restores wallpaper and position, also when a test panics.
struct Restore {
    desktop: DesktopWallpaper,
    images: Vec<(String, PathBuf)>,
    position: DESKTOP_WALLPAPER_POSITION,
}

impl Restore {
    fn new() -> Self {
        let desktop = DesktopWallpaper::new().unwrap();
        let images = monitors::enumerate()
            .unwrap()
            .into_iter()
            .map(|m| (m.id.clone(), desktop.current(&m.id).unwrap()))
            .collect();
        let position = desktop.position().unwrap();
        Self { desktop, images, position }
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        for (id, path) in &self.images {
            if !path.as_os_str().is_empty() {
                if let Err(e) = self.desktop.set(id, path) {
                    eprintln!("could not restore {}: {e}", path.display());
                }
            }
        }
        if let Err(e) = self.desktop.set_position(self.position) {
            eprintln!("could not restore the position: {e}");
        }
    }
}

fn surfaces_on_desktop() -> usize {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).unwrap();
        let (mut n, mut last) = (0, None);
        while let Ok(h) = FindWindowExW(Some(progman), last, w!("WPManagerSurface"), None) {
            if h.is_invalid() {
                break;
            }
            n += 1;
            last = Some(h);
        }
        n
    }
}

#[test]
#[ignore = "needs a real desktop"]
fn monitors_match_what_windows_reports() {
    let found = monitors::enumerate().unwrap();
    let metric = |i| unsafe { GetSystemMetrics(i) };
    assert_eq!(found.len() as i32, metric(SM_CMONITORS));
    assert_eq!(found.iter().filter(|m| m.primary).count(), 1);
    let rects: Vec<Rect> = found.iter().map(|m| m.rect).collect();
    let expected = Rect::new(
        metric(SM_XVIRTUALSCREEN), metric(SM_YVIRTUALSCREEN),
        metric(SM_CXVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN),
    );
    // The test process is not DPI aware, so this only holds without scaling.
    if found.iter().all(|m| m.dpi == 96) {
        assert_eq!(virtual_bounds(&rects), Some(expected));
    }
    let _com = ComGuard::sta().unwrap();
    let known = DesktopWallpaper::new().unwrap().monitor_ids().unwrap();
    for m in &found {
        assert!(known.contains(&m.id), "{} is unknown to IDesktopWallpaper", m.id);
    }
}

#[test]
#[ignore = "changes the wallpaper for a moment"]
fn images_round_trip_with_equal_and_mixed_fits() {
    let _lock = exclusive();
    let _com = ComGuard::sta().unwrap();
    let _restore = Restore::new();
    let dir = temp("images");
    let source = dir.join("source.png");
    imaging::save_bgra(&[40, 90, 160, 255].repeat(64 * 36), 64, 36, &source).unwrap();
    let found = monitors::enumerate().unwrap();
    let desktop = DesktopWallpaper::new().unwrap();
    let target = |i: usize, fit| ImageTarget {
        monitor_id: found[i].id.clone(), rect: found[i].rect, path: source.clone(), fit,
    };

    let same: Vec<_> = (0..found.len()).map(|i| target(i, FitMode::Fit)).collect();
    desktop.apply_images(&same, found.len(), &dir.join("cache")).unwrap();
    for m in &found {
        assert_eq!(desktop.current(&m.id).unwrap(), source);
    }

    let mixed: Vec<_> = (0..found.len())
        .map(|i| target(i, if i == 0 { FitMode::Fill } else { FitMode::Center }))
        .collect();
    desktop.apply_images(&mixed, found.len(), &dir.join("cache")).unwrap();
    if found.len() > 1 {
        for m in &found {
            let shown = desktop.current(&m.id).unwrap();
            let size = (m.rect.width as u32, m.rect.height as u32);
            assert_eq!(imaging::dimensions(&shown).unwrap(), size, "not rendered per monitor");
        }
    }
}

struct Engine {
    handle: EngineHandle,
    status: Arc<Mutex<EngineStatus>>,
}

fn engine(name: &str) -> Engine {
    let status = Arc::new(Mutex::new(EngineStatus::default()));
    let sink = status.clone();
    // Whatever covers the desktop while testing must not pause the videos.
    let options = EngineOptions { pause_on_fullscreen: false, ..Default::default() };
    let handle = EngineHandle::start(
        temp(name), options,
        Arc::new(move |e| {
            if let EngineEvent::Status(s) = e {
                *sink.lock().unwrap() = s;
            }
        }),
    )
    .unwrap();
    Engine { handle, status }
}

impl Engine {
    fn wait(&self, what: &str, ok: impl Fn(&EngineStatus) -> bool) {
        let start = Instant::now();
        while !ok(&self.status.lock().unwrap()) {
            assert!(start.elapsed() < Duration::from_secs(20), "{what}: {:?}", self.status.lock());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

fn all(state: PlayState, n: usize) -> impl Fn(&EngineStatus) -> bool {
    move |s| s.surfaces.len() == n && s.surfaces.iter().all(|x| x.state == state)
}

#[test]
#[ignore = "shows videos on the desktop for a moment"]
fn videos_attach_without_duplicates_and_leave_nothing_behind() {
    let _lock = exclusive();
    let before = surfaces_on_desktop();
    let found = monitors::enumerate().unwrap();
    let e = engine("engine");
    let per_monitor = |file: &str| -> Vec<Surface> {
        found
            .iter()
            .map(|m| Surface {
                key: m.id.clone(), rect: m.rect, monitors: vec![m.rect],
                path: fixture(file), fit: FitMode::Fill,
            })
            .collect()
    };
    e.handle.set_surfaces(per_monitor("clip.mp4"));
    e.wait("mp4 plays", all(PlayState::Playing, found.len()));
    assert_eq!(surfaces_on_desktop() - before, found.len());

    e.handle.set_user_paused(true);
    e.wait("pauses", all(PlayState::Paused, found.len()));
    e.handle.set_user_paused(false);
    e.wait("resumes", all(PlayState::Playing, found.len()));

    e.handle.set_surfaces(per_monitor("clip.webm"));
    std::thread::sleep(Duration::from_millis(300));
    e.wait("webm plays", all(PlayState::Playing, found.len()));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(surfaces_on_desktop() - before, found.len(), "old surfaces were not removed");

    let rects: Vec<Rect> = found.iter().map(|m| m.rect).collect();
    e.handle.set_surfaces(vec![Surface {
        key: "*".into(), rect: virtual_bounds(&rects).unwrap(), monitors: rects,
        path: fixture("clip.mp4"), fit: FitMode::Fill,
    }]);
    e.wait("span plays", all(PlayState::Playing, 1));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(surfaces_on_desktop() - before, 1, "a span needs exactly one surface");

    e.handle.shutdown();
    assert_eq!(surfaces_on_desktop(), before);
}

#[test]
#[ignore = "starts WebView2"]
fn probe_reads_videos_and_rejects_garbage() {
    let _lock = exclusive();
    let e = engine("probe");
    let p = e.handle.probe(fixture("clip.webm")).unwrap();
    assert_eq!((p.width, p.height), (320, 180));
    assert!(!p.jpeg.is_empty());
    let bad = temp("bad").join("bad.mp4");
    std::fs::write(&bad, [7u8; 4096]).unwrap();
    assert!(e.handle.probe(bad).is_err());
    e.handle.shutdown();
}
