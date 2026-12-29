//! Places windows behind the desktop icons.
//!
//! Windows has no public API for this. Everything that depends on undocumented Explorer
//! behaviour is confined to this file.
//!
//! Two layouts exist:
//! * **Raised** (Windows 11 24H2 and later): `Progman` has no redirection bitmap and contains
//!   both `SHELLDLL_DefView` (icons) and a child `WorkerW` (static wallpaper). Our window
//!   becomes a layered child of `Progman`, between those two.
//! * **Classic**: after message `0x052C`, Explorer creates a top-level `WorkerW` behind the
//!   window that holds the icons. Our window becomes its child.

use serde::Serialize;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::core::geometry::Rect;
use crate::error::{Error, Result};

const SPAWN_WORKERW: u32 = 0x052C;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Raised,
    Classic,
}

#[derive(Debug, Clone, Copy)]
pub struct DesktopHost {
    pub layout: Layout,
    parent: HWND,
    /// Icon view; only a sibling of our windows in the raised layout.
    icons: HWND,
}

fn child(parent: HWND, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(Some(parent), None, class, None).ok().filter(|h| !h.is_invalid()) }
}

fn top_level(after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(None, after, class, None).ok().filter(|h| !h.is_invalid()) }
}

impl DesktopHost {
    /// Finds the current desktop windows, asking Explorer to create them if needed.
    pub fn find() -> Result<Self> {
        let progman = unsafe { FindWindowW(w!("Progman"), None) }
            .map_err(|_| Error::msg("The Windows desktop is not available (Explorer is not running)"))?;
        if let Some(h) = Self::locate(progman) {
            return Ok(h);
        }
        for lparam in [0, 1] {
            unsafe {
                SendMessageTimeoutW(
                    progman, SPAWN_WORKERW, WPARAM(0xD), LPARAM(lparam), SMTO_NORMAL, 1000, None,
                )
            };
        }
        Self::locate(progman).ok_or_else(|| {
            Error::msg("This version of Windows uses a desktop layout WPManager does not recognise")
        })
    }

    fn locate(progman: HWND) -> Option<Self> {
        let raised = unsafe { GetWindowLongPtrW(progman, GWL_EXSTYLE) } as u32
            & WS_EX_NOREDIRECTIONBITMAP.0
            != 0;
        if raised {
            let icons = child(progman, w!("SHELLDLL_DefView"))?;
            child(progman, w!("WorkerW"))?;
            return Some(Self { layout: Layout::Raised, parent: progman, icons });
        }
        // Classic: the wallpaper WorkerW is the one directly after the window with the icons.
        let mut owner = None;
        while let Some(h) = top_level(owner, w!("WorkerW")) {
            if let Some(icons) = child(h, w!("SHELLDLL_DefView")) {
                let parent = top_level(Some(h), w!("WorkerW"))?;
                return Some(Self { layout: Layout::Classic, parent, icons });
            }
            owner = Some(h);
        }
        None
    }

    pub fn is_alive(&self) -> bool {
        unsafe { IsWindow(Some(self.parent)).as_bool() && IsWindow(Some(self.icons)).as_bool() }
    }

    /// Makes `hwnd` part of the desktop and positions it at `rect` (virtual desktop coordinates).
    /// The window must already be layered: without a redirection bitmap on the parent, the raised
    /// layout only composes layered children.
    pub fn attach(&self, hwnd: HWND, rect: &Rect) -> Result<()> {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            SetWindowLongPtrW(hwnd, GWL_STYLE, ((style & !WS_POPUP.0) | WS_CHILD.0) as isize);
            SetParent(hwnd, Some(self.parent))?;
        }
        self.place(hwnd, rect)
    }

    /// Moves an attached window and restores its z-order directly below the icons.
    pub fn place(&self, hwnd: HWND, rect: &Rect) -> Result<()> {
        let mut origin = POINT { x: rect.x, y: rect.y };
        unsafe {
            if !ScreenToClient(self.parent, &mut origin).as_bool() {
                return Err(Error::msg("The desktop window disappeared while attaching"));
            }
            let after = match self.layout {
                Layout::Raised => self.icons,
                Layout::Classic => HWND_TOP,
            };
            SetWindowPos(
                hwnd, Some(after), origin.x, origin.y, rect.width, rect.height, SWP_NOACTIVATE,
            )?;
        }
        Ok(())
    }

    /// Repaints the static wallpaper after our windows are gone.
    pub fn refresh(&self) {
        use windows::Win32::Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE};
        let ok = unsafe {
            RedrawWindow(Some(self.parent), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN)
        };
        if !ok.as_bool() {
            tracing::warn!("could not repaint the desktop");
        }
    }
}
