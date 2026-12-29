//! Monitor enumeration.
//!
//! `QueryDisplayConfig` provides the device path (stable across reboots, and the same string
//! `IDesktopWallpaper` uses) and the friendly name. `EnumDisplayMonitors` provides the geometry.

use std::collections::HashMap;

use serde::Serialize;
use windows::core::BOOL;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

use crate::core::geometry::Rect;
use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Orientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    /// Device interface path, e.g. `\\?\DISPLAY#GSM75F0#...`.
    pub id: String,
    pub name: String,
    /// GDI name, e.g. `\\.\DISPLAY1`. Not stable; used for display numbering only.
    pub gdi_name: String,
    pub rect: Rect,
    pub primary: bool,
    pub dpi: u32,
    pub orientation: Orientation,
    pub refresh_hz: u32,
}

struct Target {
    device_path: String,
    name: String,
}

fn wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Connected monitors, ordered by display number.
pub fn enumerate() -> Result<Vec<Monitor>> {
    let mut targets = active_targets()?;
    let mut handles: Vec<HMONITOR> = Vec::new();
    unsafe extern "system" fn collect(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<HMONITOR>)).push(h);
        true.into()
    }
    let ok = unsafe {
        EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut handles as *mut _ as isize))
    };
    if !ok.as_bool() {
        return Err(Error::msg("Windows did not return a monitor list"));
    }

    let mut monitors = Vec::with_capacity(handles.len());
    for h in handles {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { GetMonitorInfoW(h, (&raw mut info).cast()) }.as_bool() {
            // The monitor vanished between the two calls; a display-change event follows.
            tracing::warn!("GetMonitorInfo failed for a monitor that was just enumerated");
            continue;
        }
        let gdi_name = wide(&info.szDevice);
        let r = info.monitorInfo.rcMonitor;
        let (mut dx, mut dy) = (96, 96);
        if let Err(e) = unsafe { GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) } {
            tracing::warn!("GetDpiForMonitor failed for {gdi_name}: {e}");
        }
        let (orientation, refresh_hz) = current_mode(&info.szDevice);
        let target = targets.remove(&gdi_name);
        monitors.push(Monitor {
            name: target
                .as_ref()
                .map(|t| t.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "Built-in display".into()),
            id: target.map(|t| t.device_path).unwrap_or_else(|| gdi_name.clone()),
            gdi_name,
            rect: Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top),
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            dpi: dx,
            orientation,
            refresh_hz,
        });
    }
    monitors.sort_by(|a, b| {
        (a.gdi_name.len(), &a.gdi_name).cmp(&(b.gdi_name.len(), &b.gdi_name))
    });
    Ok(monitors)
}

fn current_mode(device: &[u16; 32]) -> (Orientation, u32) {
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    let ok = unsafe {
        EnumDisplaySettingsW(
            windows::core::PCWSTR(device.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode,
        )
    };
    if !ok.as_bool() {
        tracing::warn!("EnumDisplaySettings failed for {}", wide(device));
        return (Orientation::Landscape, 0);
    }
    let orientation = match unsafe { mode.Anonymous1.Anonymous2.dmDisplayOrientation } {
        DMDO_90 => Orientation::Portrait,
        DMDO_180 => Orientation::LandscapeFlipped,
        DMDO_270 => Orientation::PortraitFlipped,
        _ => Orientation::Landscape,
    };
    (orientation, mode.dmDisplayFrequency)
}

/// Active display targets keyed by GDI device name.
fn active_targets() -> Result<HashMap<String, Target>> {
    let (paths, count) = loop {
        let (mut np, mut nm) = (0, 0);
        unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).ok()? };
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        let status = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None,
            )
        };
        // The layout can change between the two calls; ask for the sizes again.
        if status == windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        status.ok()?;
        break (paths, np as usize);
    };

    let mut out = HashMap::new();
    for p in &paths[..count] {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
        source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
        source.header.adapterId = p.sourceInfo.adapterId;
        source.header.id = p.sourceInfo.id;
        let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
        target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        target.header.adapterId = p.targetInfo.adapterId;
        target.header.id = p.targetInfo.id;
        let (a, b) = unsafe {
            (DisplayConfigGetDeviceInfo(&mut source.header), DisplayConfigGetDeviceInfo(&mut target.header))
        };
        if a != 0 || b != 0 {
            tracing::warn!("DisplayConfigGetDeviceInfo failed (source {a}, target {b})");
            continue;
        }
        // Cloned displays share a source; the first path wins.
        out.entry(wide(&source.viewGdiDeviceName)).or_insert(Target {
            device_path: wide(&target.monitorDevicePath),
            name: wide(&target.monitorFriendlyDeviceName),
        });
    }
    Ok(out)
}
