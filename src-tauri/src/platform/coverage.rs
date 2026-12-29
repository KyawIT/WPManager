//! Finds monitors that are completely covered by a window (games, fullscreen video, ...).

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::core::geometry::Rect;

struct Scan<'a> {
    monitors: &'a [Rect],
    covered: Vec<Option<HWND>>,
}

/// The topmost covering window of each monitor, if any. Called on window events, never on a timer loop.
pub fn covered_monitors(monitors: &[Rect]) -> Vec<Option<HWND>> {
    let mut scan = Scan { monitors, covered: vec![None; monitors.len()] };
    // The callback always returns TRUE, so an error here means enumeration itself failed.
    if let Err(e) = unsafe { EnumWindows(Some(visit), LPARAM(&mut scan as *mut Scan as isize)) } {
        tracing::warn!("EnumWindows failed: {e}");
    }
    scan.covered
}

unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let scan = &mut *(lparam.0 as *mut Scan);
    let mut r = RECT::default();
    if GetWindowRect(hwnd, &mut r).is_err() {
        return true.into();
    }
    let rect = Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
    // Geometry first: it rejects nearly every window without further calls.
    if scan.monitors.iter().any(|m| rect.contains(m)) && hides_desktop(hwnd) {
        for (m, c) in scan.monitors.iter().zip(&mut scan.covered) {
            // Windows are listed from top to bottom.
            if c.is_none() && rect.contains(m) {
                *c = Some(hwnd);
            }
        }
    }
    true.into()
}

unsafe fn hides_desktop(hwnd: HWND) -> bool {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return false;
    }
    let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
    // Click-through and non-activating windows are overlays, not something that hides the desktop.
    if ex.contains(WS_EX_TRANSPARENT) || ex.contains(WS_EX_NOACTIVATE) || ex.contains(WS_EX_TOOLWINDOW) {
        return false;
    }
    let mut cloaked = 0u32;
    let queried = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
    if queried.is_ok() && cloaked != 0 {
        return false;
    }
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf) as usize;
    !matches!(String::from_utf16_lossy(&buf[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
}
