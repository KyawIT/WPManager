//! Automatic updates from GitHub releases.
//!
//! A new version is downloaded in the background and its signature is checked. It is installed
//! when nobody is using the window, or when the user asks for it. Afterwards the app starts again
//! the way it was: in the tray, with the same wallpaper.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::{Error, Result};
use crate::state::App;
use crate::window;

const FIRST_CHECK: Duration = Duration::from_secs(30);
const INTERVAL: Duration = Duration::from_secs(12 * 60 * 60);

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum Status {
    #[default]
    Idle,
    /// Development builds have no installer to replace.
    Unavailable,
    Checking,
    Current,
    Downloading { version: String, percent: Option<u64> },
    Ready { version: String },
    Failed { message: String },
}

/// Written right before installing and read by the next start.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AfterUpdate {
    pub version: String,
    pub window: bool,
    pub applied: bool,
}

pub const AFTER_UPDATE: &str = "afterUpdate";
/// A version whose silent installation did not succeed; retried only on request.
const FAILED_VERSION: &str = "failedUpdate";

#[derive(Default)]
pub struct Updater {
    status: Mutex<Status>,
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    busy: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn failed(e: impl std::fmt::Display) -> Error {
    Error::msg(format!("Update failed: {e}"))
}

/// Reads and clears the note of an update that was just installed.
pub fn take_note(app: &App, current: &str) -> Result<Option<AfterUpdate>> {
    let Some(note) = app.db.state::<Option<AfterUpdate>>(AFTER_UPDATE)?.flatten() else {
        return Ok(None);
    };
    app.db.set_state(AFTER_UPDATE, &None::<AfterUpdate>)?;
    if note.version == current {
        tracing::info!("updated to {current}");
    } else {
        tracing::error!("the update to {} was not installed", note.version);
        app.db.set_state(FAILED_VERSION, &note.version)?;
    }
    Ok(Some(note))
}

/// Starts the background checks.
pub fn start(app: &AppHandle) -> Result<()> {
    let updater = Updater::default();
    let available = bundle_type().is_some();
    if !available {
        *lock(&updater.status) = Status::Unavailable;
    }
    app.manage(updater);
    if !available {
        return Ok(());
    }
    let app = app.clone();
    std::thread::Builder::new().name("wpm-updates".into()).spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            match app.state::<Arc<App>>().db.settings() {
                Ok(s) if s.auto_update => match tauri::async_runtime::block_on(check(&app)) {
                    Ok(()) => install_if_unused(&app),
                    // Being offline is normal, so this is not shown to the user.
                    Err(e) => tracing::warn!("{e}"),
                },
                Ok(_) => {}
                Err(e) => tracing::warn!("could not read the update setting: {e}"),
            }
            std::thread::sleep(INTERVAL);
        }
    })?;
    Ok(())
}

fn set(app: &AppHandle, s: Status) {
    *lock(&app.state::<Updater>().status) = s.clone();
    if let Err(e) = app.emit("update", s) {
        tracing::debug!("update status: {e}");
    }
}

pub fn status(app: &AppHandle) -> Status {
    lock(&app.state::<Updater>().status).clone()
}

/// Looks for a new version and downloads it.
pub async fn check(app: &AppHandle) -> Result<()> {
    let updater = app.state::<Updater>();
    if lock(&updater.ready).is_some() || matches!(status(app), Status::Unavailable) {
        return Ok(());
    }
    if updater.busy.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    let result = download(app).await;
    updater.busy.store(false, Ordering::Release);
    if let Err(e) = &result {
        set(app, Status::Failed { message: e.to_string() });
    }
    result
}

async fn download(app: &AppHandle) -> Result<()> {
    set(app, Status::Checking);
    let hook = app.clone();
    let updater = app
        .updater_builder()
        .on_before_exit(move || {
            // The installer replaces the running program, so leave nothing behind.
            hook.state::<Arc<App>>().shutdown();
            hook.cleanup_before_exit();
        })
        .build()
        .map_err(failed)?;
    let Some(update) = updater.check().await.map_err(failed)? else {
        set(app, Status::Current);
        return Ok(());
    };
    let version = update.version.clone();
    tracing::info!("downloading update {version}");
    let (mut done, mut shown) = (0u64, None);
    set(app, Status::Downloading { version: version.clone(), percent: None });
    let bytes = update
        .download(
            |chunk, total| {
                done += chunk as u64;
                let percent = total.filter(|t| *t > 0).map(|t| (done * 100 / t).min(100));
                if percent != shown {
                    shown = percent;
                    set(app, Status::Downloading { version: version.clone(), percent });
                }
            },
            || {},
        )
        .await
        .map_err(failed)?;
    *lock(&app.state::<Updater>().ready) = Some((update, bytes));
    tracing::info!("update {version} is ready");
    set(app, Status::Ready { version });
    Ok(())
}

/// Installs a downloaded update unless the window is open.
pub fn install_if_unused(app: &AppHandle) {
    let Some(version) = lock(&app.state::<Updater>().ready).as_ref().map(|r| r.0.version.clone())
    else {
        return;
    };
    // The MSI needs administrator rights; a prompt out of nowhere would be alarming.
    if window::is_open(app) || bundle_type() != Some(BundleType::Nsis) {
        return;
    }
    let state = app.state::<Arc<App>>();
    let wanted = state.db.settings().map(|s| s.auto_update);
    let broken = state.db.state::<String>(FAILED_VERSION);
    match (wanted, broken) {
        (Ok(true), Ok(b)) if b.as_deref() != Some(version.as_str()) => {}
        (Ok(_), Ok(_)) => return,
        (Err(e), _) | (_, Err(e)) => return tracing::warn!("update postponed: {e}"),
    }
    if let Err(e) = install(app) {
        tracing::error!("{e}");
    }
}

/// Starts the installer and ends this process. Returns only if that failed.
pub fn install(app: &AppHandle) -> Result<()> {
    let updater = app.state::<Updater>();
    let ready = lock(&updater.ready);
    let Some((update, bytes)) = ready.as_ref() else {
        return Err(Error::msg("No update has been downloaded"));
    };
    let state = app.state::<Arc<App>>();
    let note = AfterUpdate {
        version: update.version.clone(),
        window: window::is_open(app),
        applied: state.is_applied(),
    };
    state.db.set_state(AFTER_UPDATE, &Some(note))?;
    tracing::info!("installing update {}", update.version);
    let Err(e) = update.install(bytes) else { return Ok(()) };
    state.db.set_state(AFTER_UPDATE, &None::<AfterUpdate>)?;
    Err(failed(e))
}
