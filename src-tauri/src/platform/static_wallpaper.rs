//! Image wallpapers through the official `IDesktopWallpaper` interface.
//!
//! `IDesktopWallpaper` has one position (fill, fit, ...) for all monitors. When monitors need
//! different ones, or Windows cannot read the format, the image is first rendered at the exact
//! size of the monitor. An exact-size image looks the same under every position except Span.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
use windows::Win32::UI::Shell::{
    DesktopWallpaper as DesktopWallpaperClass, IDesktopWallpaper, DESKTOP_WALLPAPER_POSITION,
    DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH,
};

use super::imaging;
use crate::core::fit::{place, slice, FitMode, Placement};
use crate::core::geometry::{virtual_bounds, Rect};
use crate::core::modes::ImageTarget;
use crate::error::{Error, Result};

pub struct DesktopWallpaper(IDesktopWallpaper);

unsafe fn take(p: PWSTR) -> Result<String> {
    let s = p.to_string().map_err(|e| Error::msg(format!("Unreadable text from Windows: {e}")));
    CoTaskMemFree(Some(p.0 as _));
    s
}

fn position(fit: FitMode) -> DESKTOP_WALLPAPER_POSITION {
    match fit {
        FitMode::Fill => DWPOS_FILL,
        FitMode::Fit => DWPOS_FIT,
        FitMode::Stretch => DWPOS_STRETCH,
        FitMode::Center => DWPOS_CENTER,
    }
}

/// Formats every Windows 11 installation can use directly as wallpaper.
fn is_native(path: &Path) -> bool {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp")
}

impl DesktopWallpaper {
    pub fn new() -> Result<Self> {
        Ok(Self(unsafe { CoCreateInstance(&DesktopWallpaperClass, None, CLSCTX_ALL)? }))
    }

    /// Device paths known to Windows, including disconnected monitors it remembers.
    pub fn monitor_ids(&self) -> Result<Vec<String>> {
        unsafe {
            (0..self.0.GetMonitorDevicePathCount()?)
                .map(|i| take(self.0.GetMonitorDevicePathAt(i)?))
                .collect()
        }
    }

    pub fn current(&self, monitor: &str) -> Result<PathBuf> {
        Ok(unsafe { take(self.0.GetWallpaper(&HSTRING::from(monitor))?)? }.into())
    }

    pub fn position(&self) -> Result<DESKTOP_WALLPAPER_POSITION> {
        Ok(unsafe { self.0.GetPosition()? })
    }

    pub fn set_position(&self, p: DESKTOP_WALLPAPER_POSITION) -> Result<()> {
        if self.position()? != p {
            unsafe { self.0.SetPosition(p)? };
        }
        Ok(())
    }

    pub fn set(&self, monitor: &str, path: &Path) -> Result<()> {
        // Setting the same file again would only cause a visible refresh.
        if self.current(monitor).is_ok_and(|c| c == path) {
            return Ok(());
        }
        tracing::info!("IDesktopWallpaper::SetWallpaper {monitor} <- {}", path.display());
        unsafe {
            self.0.SetWallpaper(&HSTRING::from(monitor), &HSTRING::from(path.as_os_str()))?
        };
        Ok(())
    }

    fn set_all(&self, path: &Path) -> Result<()> {
        tracing::info!("IDesktopWallpaper::SetWallpaper (all) <- {}", path.display());
        unsafe { self.0.SetWallpaper(PCWSTR::null(), &HSTRING::from(path.as_os_str()))? };
        Ok(())
    }

    /// Applies one image per monitor. Monitors without a target keep what they show.
    pub fn apply_images(&self, targets: &[ImageTarget], monitors: usize, cache: &Path) -> Result<()> {
        let Some(first) = targets.first() else { return Ok(()) };
        let same_fit = targets.iter().all(|t| t.fit == first.fit);
        // The global position also changes monitors we were not asked to touch.
        let others_unaffected =
            targets.len() == monitors || self.position()? == position(first.fit);
        let native = same_fit && others_unaffected && targets.iter().all(|t| is_native(&t.path));
        if native {
            self.set_position(position(first.fit))?;
            for t in targets {
                self.set(&t.monitor_id, &t.path)?;
            }
            return Ok(());
        }
        let mut files = Vec::with_capacity(targets.len());
        for t in targets {
            let canvas = (t.rect.width as u32, t.rect.height as u32);
            let p = place(imaging::dimensions(&t.path)?, canvas, t.fit);
            files.push(rendered(&t.path, canvas, p, cache)?);
        }
        if self.position()? == DWPOS_SPAN {
            self.set_position(DWPOS_FILL)?;
        }
        for (t, f) in targets.iter().zip(&files) {
            self.set(&t.monitor_id, f)?;
        }
        prune(cache, &files);
        Ok(())
    }

    /// Applies one continuous image across all monitors.
    pub fn apply_span(
        &self, path: &Path, fit: FitMode, monitors: &[(String, Rect)], cache: &Path,
    ) -> Result<()> {
        if fit == FitMode::Fill && is_native(path) {
            self.set_position(DWPOS_SPAN)?;
            return self.set_all(path);
        }
        let rects: Vec<Rect> = monitors.iter().map(|m| m.1).collect();
        let bounds = virtual_bounds(&rects).ok_or_else(|| Error::msg("No display is connected"))?;
        let whole =
            place(imaging::dimensions(path)?, (bounds.width as u32, bounds.height as u32), fit);
        let mut files = Vec::with_capacity(monitors.len());
        for (_, r) in monitors {
            let canvas = (r.width as u32, r.height as u32);
            files.push(rendered(path, canvas, slice(whole, r, &bounds), cache)?);
        }
        if self.position()? == DWPOS_SPAN {
            self.set_position(DWPOS_FILL)?;
        }
        for ((id, _), f) in monitors.iter().zip(&files) {
            self.set(id, f)?;
        }
        prune(cache, &files);
        Ok(())
    }
}

/// Renders into the cache, reusing an identical earlier result.
fn rendered(path: &Path, canvas: (u32, u32), p: Placement, cache: &Path) -> Result<PathBuf> {
    let meta = std::fs::metadata(path)?;
    let mut h = DefaultHasher::new();
    (path, meta.len(), meta.modified()?, canvas).hash(&mut h);
    [p.x, p.y, p.width, p.height].map(f64::to_bits).hash(&mut h);
    std::fs::create_dir_all(cache)?;
    let out = cache.join(format!("{:016x}.png", h.finish()));
    if !out.exists() {
        imaging::render(path, canvas, p, &out)?;
    }
    Ok(out)
}

/// Rendered images are several megabytes each; keep only what is on screen.
fn prune(cache: &Path, keep: &[PathBuf]) {
    let entries = match std::fs::read_dir(cache) {
        Ok(e) => e,
        Err(e) => return tracing::warn!("could not read the render cache: {e}"),
    };
    for path in entries.flatten().map(|e| e.path()).filter(|p| !keep.contains(p)) {
        if let Err(e) = std::fs::remove_file(&path) {
            tracing::warn!("could not remove {}: {e}", path.display());
        }
    }
}
