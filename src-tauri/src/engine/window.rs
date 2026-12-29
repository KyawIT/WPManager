//! Win32 windows and system event subscriptions for the engine thread.
//!
//! Window procedures and hooks never touch engine state. They queue a [`Signal`] and wake the
//! message loop, which avoids re-entrancy when Windows calls back in the middle of an operation.

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::sync::OnceLock;

use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Controller, ICoreWebView2Environment};
use windows::core::w;
use windows::Win32::Foundation::{ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, POWERBROADCAST_SETTING,
};
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::core::geometry::Rect;
use crate::error::Result;

const WM_WAKE: u32 = WM_APP + 1;
const WTS_SESSION_LOCK: usize = 7;
const WTS_SESSION_UNLOCK: usize = 8;

pub type PlayerId = u64;

pub enum Signal {
    EnvironmentReady(u32, windows::core::Result<ICoreWebView2Environment>),
    ControllerReady(PlayerId, windows::core::Result<ICoreWebView2Controller>),
    Message(PlayerId, String),
    RendererFailed(PlayerId),
    BrowserExited(PlayerId),
    HostDestroyed(isize),
    ShellRestarted,
    DisplaysChanged,
    Locked(bool),
    Suspended(bool),
    PowerSourceChanged,
    DisplayOff(bool),
    WindowsMoved,
    Timer(usize),
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Signal>> = const { RefCell::new(VecDeque::new()) };
    static EVENT_WINDOW: RefCell<isize> = const { RefCell::new(0) };
}

pub fn push(s: Signal) {
    QUEUE.with_borrow_mut(|q| q.push_back(s));
    // Sent messages are handled inside GetMessage without it returning, so always post a wake-up.
    wake(EVENT_WINDOW.with_borrow(|h| *h));
}

pub fn next_signal() -> Option<Signal> {
    QUEUE.with_borrow_mut(VecDeque::pop_front)
}

pub fn wake(hwnd: isize) {
    let r = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_WAKE, WPARAM(0), LPARAM(0)) };
    if let Err(e) = r {
        tracing::warn!("could not wake the engine: {e}");
    }
}

fn taskbar_created() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

fn instance() -> Result<HINSTANCE> {
    Ok(unsafe { GetModuleHandleW(None)? }.into())
}

unsafe extern "system" fn event_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => push(Signal::Timer(wp.0)),
        WM_DISPLAYCHANGE | WM_DPICHANGED => push(Signal::DisplaysChanged),
        WM_WTSSESSION_CHANGE if wp.0 == WTS_SESSION_LOCK => push(Signal::Locked(true)),
        WM_WTSSESSION_CHANGE if wp.0 == WTS_SESSION_UNLOCK => push(Signal::Locked(false)),
        WM_POWERBROADCAST => match wp.0 as u32 {
            PBT_APMSUSPEND => push(Signal::Suspended(true)),
            PBT_APMRESUMEAUTOMATIC => push(Signal::Suspended(false)),
            PBT_APMPOWERSTATUSCHANGE => push(Signal::PowerSourceChanged),
            PBT_POWERSETTINGCHANGE if lp.0 != 0 => {
                let s = &*(lp.0 as *const POWERBROADCAST_SETTING);
                if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                    push(Signal::DisplayOff(s.Data[0] == 0));
                }
            }
            _ => {}
        },
        m if m == taskbar_created() => push(Signal::ShellRestarted),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(if msg == WM_POWERBROADCAST { 1 } else { 0 })
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Never take part in mouse interaction with the desktop.
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCDESTROY => {
            push(Signal::HostDestroyed(hwnd.0 as isize));
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Creates the hidden window that receives system broadcasts. It has to be a real top-level
/// window: message-only windows do not get `TaskbarCreated` or `WM_DISPLAYCHANGE`.
pub fn create_event_window() -> Result<HWND> {
    let instance = instance()?;
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(event_proc),
            hInstance: instance,
            lpszClassName: w!("WPManagerEvents"),
            ..Default::default()
        };
        let host = WNDCLASSW {
            lpfnWndProc: Some(host_proc),
            hInstance: instance,
            lpszClassName: w!("WPManagerSurface"),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        for c in [&class, &host] {
            if RegisterClassW(c) == 0 {
                let e = windows::core::Error::from_thread();
                // The classes outlive an engine that was stopped earlier in this process.
                if e.code() != ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                    return Err(e.into());
                }
            }
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW, w!("WPManagerEvents"), w!("WPManager events"), WS_POPUP,
            0, 0, 0, 0, None, None, Some(instance), None,
        )?;
        EVENT_WINDOW.set(hwnd.0 as isize);
        taskbar_created();
        if let Err(e) = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) {
            tracing::error!("lock detection is unavailable: {e}");
        }
        if let Err(e) = RegisterPowerSettingNotification(
            hwnd.into(), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE,
        ) {
            tracing::error!("display power detection is unavailable: {e}");
        }
        Ok(hwnd)
    }
}

/// Creates an invisible (fully transparent) surface window. It is shown once a frame is ready.
pub fn create_surface_window(rect: &Rect) -> Result<HWND> {
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            w!("WPManagerSurface"), w!("WPManager wallpaper"),
            WS_POPUP | WS_CLIPCHILDREN | WS_DISABLED,
            rect.x, rect.y, rect.width, rect.height, None, None, Some(instance()?), None,
        )?;
        set_opacity(hwnd, 0)?;
        Ok(hwnd)
    }
}

pub fn set_opacity(hwnd: HWND, alpha: u8) -> Result<()> {
    unsafe {
        SetLayeredWindowAttributes(
            hwnd, windows::Win32::Foundation::COLORREF(0), alpha, LWA_ALPHA,
        )?;
    }
    Ok(())
}

/// Window event subscriptions for fullscreen detection. Dropping it unsubscribes.
pub struct CoverageHooks {
    hooks: Vec<HWINEVENTHOOK>,
    foreground: Option<HWINEVENTHOOK>,
    covering: Vec<HWINEVENTHOOK>,
    covering_threads: BTreeSet<(u32, u32)>,
}

unsafe extern "system" fn on_win_event(
    _: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32,
) {
    if object == OBJID_WINDOW.0 && !hwnd.is_invalid() {
        push(Signal::WindowsMoved);
    }
}

fn hook(min: u32, max: u32, pid: u32, tid: u32) -> Option<HWINEVENTHOOK> {
    let h = unsafe {
        SetWinEventHook(min, max, None, Some(on_win_event), pid, tid, WINEVENT_OUTOFCONTEXT)
    };
    if h.is_invalid() {
        tracing::error!("SetWinEventHook failed for events {min:#x}..{max:#x}");
        return None;
    }
    Some(h)
}

impl CoverageHooks {
    pub fn new() -> Self {
        let hooks = [
            hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, 0),
            hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, 0, 0),
        ];
        Self {
            hooks: hooks.into_iter().flatten().collect(),
            foreground: None,
            covering: vec![],
            covering_threads: BTreeSet::new(),
        }
    }

    /// Follows size changes of the foreground window only. A global subscription would also
    /// fire for every mouse movement.
    pub fn follow_foreground(&mut self) {
        if let Some(h) = self.foreground.take() {
            unhook(h);
        }
        unsafe {
            let fg = GetForegroundWindow();
            let mut pid = 0;
            let tid = GetWindowThreadProcessId(fg, Some(&mut pid));
            if tid != 0 && pid != std::process::id() {
                self.foreground =
                    hook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, pid, tid);
            }
        }
    }

    /// Follows the windows that cover a monitor. They need not be in the foreground, so closing
    /// one may cause no other event.
    pub fn follow_covering(&mut self, windows: impl Iterator<Item = HWND>) {
        let threads: BTreeSet<(u32, u32)> = windows
            .map(|w| {
                let mut pid = 0;
                (unsafe { GetWindowThreadProcessId(w, Some(&mut pid)) }, pid)
            })
            .filter(|(tid, _)| *tid != 0)
            .collect();
        if threads == self.covering_threads {
            return;
        }
        self.covering.drain(..).for_each(unhook);
        for (tid, pid) in &threads {
            self.covering.extend(hook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, *pid, *tid));
            self.covering
                .extend(hook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, *pid, *tid));
        }
        self.covering_threads = threads;
    }
}

fn unhook(h: HWINEVENTHOOK) {
    if !unsafe { UnhookWinEvent(h) }.as_bool() {
        tracing::warn!("UnhookWinEvent failed");
    }
}

impl Drop for CoverageHooks {
    fn drop(&mut self) {
        self.hooks.drain(..).chain(self.covering.drain(..)).chain(self.foreground.take()).for_each(unhook);
    }
}
