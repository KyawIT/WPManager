//! Video wallpaper engine.
//!
//! Runs on its own thread with its own Win32 message loop, independent of the settings window.
//! The rest of the application talks to it through [`EngineHandle`] and receives [`EngineEvent`]s.

mod player;
mod runtime;
mod window;

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::Serialize;

pub use crate::core::modes::Surface;
use crate::core::policy::PauseReason;
use crate::error::{Error, Result};
use crate::platform::desktop_host::Layout;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineOptions {
    pub muted: bool,
    /// 0.0 to 1.0
    pub volume: f64,
    pub looped: bool,
    pub hardware_acceleration: bool,
    pub pause_on_fullscreen: bool,
    pub pause_on_battery: bool,
    pub resume_after_sleep: bool,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            muted: true,
            volume: 0.5,
            looped: true,
            hardware_acceleration: true,
            pause_on_fullscreen: true,
            pause_on_battery: true,
            resume_after_sleep: true,
        }
    }
}

/// Result of reading a video through WebView2, used when Windows itself has no codec for it.
#[derive(Debug, Clone)]
pub struct ProbeResult {
    pub width: u32,
    pub height: u32,
    pub duration: Option<f64>,
    /// Base64 encoded JPEG.
    pub jpeg: String,
}

pub(crate) enum Command {
    SetSurfaces(Vec<Surface>),
    SetOptions(EngineOptions),
    SetUserPaused(bool),
    RestoreOrder,
    Probe(PathBuf, Sender<std::result::Result<ProbeResult, String>>),
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceStatus {
    /// Monitor id, or `*` for a spanning surface.
    pub key: String,
    pub state: PlayState,
    pub reasons: Vec<PauseReason>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayState {
    Loading,
    Playing,
    Paused,
    Error,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub layout: Option<Layout>,
    /// Set when the video could not be placed on the desktop at all.
    pub error: Option<String>,
    pub user_paused: bool,
    pub surfaces: Vec<SurfaceStatus>,
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    Status(EngineStatus),
    /// Monitors were added, removed, moved or resized.
    DisplaysChanged,
    /// Explorer came back after a restart.
    ShellRestarted,
}

pub type EventSink = Arc<dyn Fn(EngineEvent) + Send + Sync>;

pub struct EngineHandle {
    tx: Sender<Command>,
    wake: isize,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl EngineHandle {
    /// Starts the engine thread and waits until its message loop is ready.
    pub fn start(data_dir: PathBuf, options: EngineOptions, sink: EventSink) -> Result<Self> {
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let thread = std::thread::Builder::new()
            .name("wpm-engine".into())
            .spawn(move || runtime::run(data_dir, options, sink, rx, ready_tx))?;
        let wake = ready_rx
            .recv()
            .map_err(|_| Error::msg("The wallpaper engine stopped during startup"))??;
        Ok(Self { tx, wake, thread: Mutex::new(Some(thread)) })
    }

    fn send(&self, c: Command) {
        if self.tx.send(c).is_err() {
            tracing::error!("the wallpaper engine is not running");
            return;
        }
        window::wake(self.wake);
    }

    pub fn set_surfaces(&self, s: Vec<Surface>) {
        self.send(Command::SetSurfaces(s));
    }
    pub fn set_options(&self, o: EngineOptions) {
        self.send(Command::SetOptions(o));
    }
    pub fn set_user_paused(&self, paused: bool) {
        self.send(Command::SetUserPaused(paused));
    }
    /// Explorer may reorder its windows when the static wallpaper changes.
    pub fn restore_order(&self) {
        self.send(Command::RestoreOrder);
    }

    /// Reads dimensions, duration and a preview frame. Blocks the calling worker thread.
    pub fn probe(&self, path: PathBuf) -> Result<ProbeResult> {
        let (tx, rx): (_, Receiver<_>) = channel();
        self.send(Command::Probe(path, tx));
        rx.recv_timeout(Duration::from_secs(20))
            .map_err(|_| Error::msg("The video did not load in time"))?
            .map_err(Error::Message)
    }

    /// Removes all wallpaper windows and ends the thread.
    pub fn shutdown(&self) {
        let Some(t) = self.thread.lock().unwrap_or_else(|p| p.into_inner()).take() else { return };
        self.send(Command::Shutdown);
        if t.join().is_err() {
            tracing::error!("the wallpaper engine thread panicked");
        }
    }
}
