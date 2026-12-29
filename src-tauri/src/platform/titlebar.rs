//! Snap Layouts for the custom title bar.
//!
//! The WebView covers the whole window, so Windows never sees a maximise button and would not
//! show the Snap Layouts flyout. An invisible child window on top of our button reports
//! `HTMAXBUTTON` and forwards hover and click.

use std::sync::OnceLock;

use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::error::Result;

/// Size of one caption button in logical pixels; matches the CSS.
const BUTTON: (f64, f64) = (46.0, 32.0);

#[derive(Clone, Copy)]
pub enum ButtonEvent {
    Hover(bool),
    Pressed(bool),
}

type Callback = Box<dyn Fn(ButtonEvent) + Send + Sync>;
static CALLBACK: OnceLock<Callback> = OnceLock::new();

fn emit(e: ButtonEvent) {
    if let Some(f) = CALLBACK.get() {
        f(e);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTMAXBUTTON as isize),
        WM_NCMOUSEMOVE => {
            emit(ButtonEvent::Hover(true));
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            if let Err(e) = TrackMouseEvent(&mut t) {
                tracing::debug!("TrackMouseEvent: {e}");
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_NCMOUSELEAVE => {
            emit(ButtonEvent::Pressed(false));
            emit(ButtonEvent::Hover(false));
            LRESULT(0)
        }
        // DefWindowProc would run its own button loop and draw a classic button.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            emit(ButtonEvent::Pressed(true));
            LRESULT(0)
        }
        WM_NCLBUTTONUP => {
            emit(ButtonEvent::Pressed(false));
            if let Ok(parent) = GetParent(hwnd) {
                let cmd = if IsZoomed(parent).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                let sent = PostMessageW(Some(parent), WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0));
                if let Err(e) = sent {
                    tracing::warn!("maximise: {e}");
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Lets the system backdrop cover the client area. Windows draws it only behind the frame, and
/// this window has none.
pub fn extend_backdrop(hwnd: HWND) -> Result<()> {
    let all = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &all)? };
    Ok(())
}

/// Adds the button to `parent`. Must be called on the thread that owns the window.
pub fn install(parent: HWND, scale: f64, callback: Callback) -> Result<()> {
    // Only the first window provides the callback; later ones reuse the same event channel.
    let _ = CALLBACK.set(callback);
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: GetModuleHandleW(None)?.into(),
            lpszClassName: w!("WPManagerMaxButton"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        // Returns 0 when the class exists already, which is expected for a reopened window.
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOPARENTNOTIFY, w!("WPManagerMaxButton"), w!(""),
            WS_CHILD | WS_VISIBLE, 0, 0, 0, 0, Some(parent), None, Some(class.hInstance), None,
        )?;
        // Fully transparent windows get no mouse input; 1/255 is invisible but clickable.
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA)?;
    }
    layout(parent, scale)
}

/// Keeps the button aligned after the window was resized or moved to another DPI.
pub fn layout(parent: HWND, scale: f64) -> Result<()> {
    unsafe {
        let Ok(hwnd) = FindWindowExW(Some(parent), None, w!("WPManagerMaxButton"), None) else {
            return Ok(());
        };
        let mut r = RECT::default();
        GetClientRect(parent, &mut r)?;
        let (w, h) = ((BUTTON.0 * scale).round() as i32, (BUTTON.1 * scale).round() as i32);
        SetWindowPos(hwnd, Some(HWND_TOP), r.right - 2 * w, 0, w, h, SWP_NOACTIVATE)?;
    }
    Ok(())
}
