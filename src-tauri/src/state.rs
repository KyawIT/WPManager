//! Application service: the single authority over what is shown on the desktop.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::core::fit::FitMode;
use crate::core::modes::*;
use crate::core::rotation::next_index;
use crate::db::{now, Db, Playlist, Settings, Wallpaper};
use crate::engine::{EngineEvent, EngineHandle, EngineOptions, EngineStatus};
use crate::error::{Error, Result};
use crate::media;
use crate::platform::monitors::{self, Monitor};
use crate::platform::static_wallpaper::DesktopWallpaper;
use crate::platform::{com, shell};
use crate::updater::{AfterUpdate, AFTER_UPDATE};

#[derive(Debug, Clone)]
pub struct Paths {
    pub data: PathBuf,
    pub thumbnails: PathBuf,
    pub rendered: PathBuf,
    pub database: PathBuf,
}

impl Paths {
    pub fn new(data: PathBuf) -> Self {
        Self {
            thumbnails: data.join("cache").join("thumbnails"),
            rendered: data.join("cache").join("rendered"),
            database: data.join("wpmanager.db"),
            data,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlaylist {
    pub playlist_id: i64,
    /// Only used in independent mode; `None` means every display.
    pub monitor_id: Option<String>,
    pub current: Option<i64>,
    pub changed_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    #[serde(flatten)]
    pub wallpaper: Wallpaper,
    pub missing: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownMonitor {
    pub id: String,
    pub name: String,
}

/// Everything the user interface needs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub settings: Settings,
    pub mode: WallpaperMode,
    pub assignments: Assignments,
    pub monitors: Vec<Monitor>,
    pub disconnected: Vec<KnownMonitor>,
    pub wallpapers: Vec<LibraryItem>,
    pub playlists: Vec<Playlist>,
    pub active_playlist: Option<ActivePlaylist>,
    pub engine: EngineStatus,
    /// False when "restore on launch" is off and nothing has been applied yet.
    pub applied: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: Vec<i64>,
    pub duplicates: usize,
    pub failed: Vec<ImportFailure>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFailure {
    pub file: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    pub done: usize,
    pub total: usize,
}

pub enum Notice {
    Changed,
    Import(ImportProgress),
}

pub type Notify = Arc<dyn Fn(Notice) + Send + Sync>;

enum Message {
    Engine(EngineEvent),
    Reschedule,
    Stop,
}

pub struct App {
    pub db: Db,
    pub paths: Paths,
    engine: EngineHandle,
    monitors: Mutex<Vec<Monitor>>,
    status: Mutex<EngineStatus>,
    error: Mutex<Option<String>>,
    applied: AtomicBool,
    fallback_shown: AtomicBool,
    /// Serialises changes to the desktop.
    apply_lock: Mutex<()>,
    inbox: Sender<Message>,
    notify: Notify,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn engine_options(s: &Settings) -> EngineOptions {
    EngineOptions {
        muted: s.muted,
        volume: s.volume as f64 / 100.0,
        looped: s.loop_video,
        hardware_acceleration: s.hardware_acceleration,
        pause_on_fullscreen: s.pause_on_fullscreen,
        pause_on_battery: s.pause_on_battery,
        resume_after_sleep: s.resume_after_sleep,
    }
}

impl App {
    pub fn start(paths: Paths, notify: Notify) -> Result<Arc<Self>> {
        std::fs::create_dir_all(&paths.thumbnails)?;
        let db = Db::open(&paths.database)?;
        let settings = db.settings()?;
        // After an update everything continues as before, whatever the startup setting says.
        let updated = db.state::<Option<AfterUpdate>>(AFTER_UPDATE)?.flatten();
        let restore = updated.map_or(settings.restore_on_launch, |u| u.applied);
        let found = monitors::enumerate()?;
        db.remember_monitors(&found)?;
        let (tx, rx) = channel();
        let events = tx.clone();
        let engine = EngineHandle::start(
            paths.data.join("webview"),
            engine_options(&settings),
            Arc::new(move |e| {
                // Fails only while the application is shutting down.
                let _ = events.send(Message::Engine(e));
            }),
        )?;
        let app = Arc::new(Self {
            db, paths, engine,
            monitors: Mutex::new(found),
            status: Mutex::default(),
            error: Mutex::default(),
            applied: AtomicBool::new(false),
            fallback_shown: AtomicBool::new(false),
            apply_lock: Mutex::new(()),
            inbox: tx,
            notify,
        });
        let service = app.clone();
        std::thread::Builder::new()
            .name("wpm-service".into())
            .spawn(move || service.serve(rx, restore))?;
        Ok(app)
    }

    pub fn shutdown(&self) {
        let _ = self.inbox.send(Message::Stop); // Already stopped is fine.
        self.engine.shutdown();
    }

    fn changed(&self) {
        (self.notify)(Notice::Changed);
    }

    fn post(&self, m: Message) {
        if self.inbox.send(m).is_err() {
            tracing::warn!("the service thread is not running");
        }
    }

    // ----- background service: engine events and playlist timing ----------------------------

    fn serve(&self, rx: Receiver<Message>, restore: bool) {
        if restore {
            self.apply_and_report();
        }
        loop {
            let message = match self.time_to_next() {
                Some(wait) => rx.recv_timeout(wait),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match message {
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Message::Reschedule) => {}
                Ok(Message::Engine(e)) => self.engine_event(e),
                Err(RecvTimeoutError::Timeout) => {
                    if let Err(e) = self.next_wallpaper() {
                        tracing::error!("playlist change failed: {e}");
                    }
                }
            }
        }
    }

    fn engine_event(&self, e: EngineEvent) {
        match e {
            EngineEvent::Status(s) => {
                let broken = s.error.is_some() && !s.surfaces.is_empty();
                *lock(&self.status) = s;
                if !broken {
                    self.fallback_shown.store(false, Ordering::Relaxed);
                } else if !self.fallback_shown.swap(true, Ordering::Relaxed) {
                    if let Err(e) = self.show_still_frames() {
                        tracing::error!("fallback image failed: {e}");
                    }
                }
                self.changed();
            }
            EngineEvent::DisplaysChanged => match monitors::enumerate() {
                Ok(found) => {
                    if *lock(&self.monitors) == found {
                        return;
                    }
                    tracing::info!("displays changed: {} connected", found.len());
                    if let Err(e) = self.db.remember_monitors(&found) {
                        tracing::error!("could not store monitors: {e}");
                    }
                    *lock(&self.monitors) = found;
                    if self.applied.load(Ordering::Relaxed) {
                        self.apply_and_report();
                    }
                    self.changed();
                }
                Err(e) => tracing::error!("could not read the monitor layout: {e}"),
            },
            EngineEvent::ShellRestarted => {}
        }
    }

    fn time_to_next(&self) -> Option<Duration> {
        if lock(&self.status).user_paused || !self.applied.load(Ordering::Relaxed) {
            return None;
        }
        let active = self.active_playlist().ok()??;
        let list = self.db.playlists().ok()?.into_iter().find(|p| p.id == active.playlist_id)?;
        if list.interval_minutes == 0 || list.items.len() < 2 {
            return None;
        }
        let due = active.changed_at + list.interval_minutes as i64 * 60;
        // At least a second, so a file that fails to load cannot cause a busy loop.
        Some(Duration::from_secs((due - now()).max(1) as u64))
    }

    // ----- applying -------------------------------------------------------------------------

    pub fn mode(&self) -> Result<WallpaperMode> {
        Ok(self.db.state("mode")?.unwrap_or_default())
    }

    fn plan_monitors(&self) -> Vec<PlanMonitor> {
        lock(&self.monitors)
            .iter()
            .map(|m| PlanMonitor { id: m.id.clone(), rect: m.rect, primary: m.primary })
            .collect()
    }

    /// Makes the desktop match the stored configuration.
    pub fn apply(&self) -> Result<()> {
        let _guard = lock(&self.apply_lock);
        let mode = self.mode()?;
        let monitors = self.plan_monitors();
        let library = self.db.wallpapers()?;
        let plan = build_plan(mode, &self.db.assignments(mode)?, &monitors, |id| {
            let w = library.iter().find(|w| w.id == id)?;
            let path = PathBuf::from(&w.path);
            path.is_file().then_some(PlanMedia { path, kind: w.kind })
        });
        self.applied.store(true, Ordering::Relaxed);
        self.fallback_shown.store(false, Ordering::Relaxed);
        let has_video = !plan.surfaces.is_empty();
        let layout = monitors.into_iter().map(|m| (m.id, m.rect)).collect();
        let result = self.apply_static(plan.images, plan.span_image, layout);
        // After the images, so a video never disappears before its replacement is in place.
        self.engine.set_surfaces(plan.surfaces);
        if has_video {
            self.engine.restore_order();
        }
        result
    }

    fn apply_static(
        &self, images: Vec<ImageTarget>, span: Option<(PathBuf, FitMode)>,
        monitors: Vec<(String, crate::core::geometry::Rect)>,
    ) -> Result<()> {
        if images.is_empty() && span.is_none() {
            return Ok(());
        }
        let cache = self.paths.rendered.clone();
        com::run_sta(move || {
            let desktop = DesktopWallpaper::new()?;
            match span {
                Some((path, fit)) => desktop.apply_span(&path, fit, &monitors, &cache),
                None => desktop.apply_images(&images, monitors.len(), &cache),
            }
        })
    }

    /// Runs [`apply`](Self::apply) and keeps a failure visible in the interface.
    pub fn apply_and_report(&self) {
        let r = self.apply();
        if let Err(e) = &r {
            tracing::error!("could not apply the wallpaper: {e}");
        }
        *lock(&self.error) = r.err().map(|e| e.to_string());
        self.post(Message::Reschedule);
        self.changed();
    }

    /// Fallback when videos cannot be placed behind the icons on this system.
    fn show_still_frames(&self) -> Result<()> {
        let _guard = lock(&self.apply_lock);
        let mode = self.mode()?;
        let library = self.db.wallpapers()?;
        let monitors = self.plan_monitors();
        let plan = build_plan(mode, &self.db.assignments(mode)?, &monitors, |id| {
            let w = library.iter().find(|w| w.id == id)?;
            let path = match w.kind {
                MediaKind::Image => PathBuf::from(&w.path),
                MediaKind::Video => PathBuf::from(w.thumbnail.as_ref()?),
            };
            path.is_file().then_some(PlanMedia { path, kind: MediaKind::Image })
        });
        tracing::warn!("showing still images because video surfaces are unavailable");
        let layout = monitors.into_iter().map(|m| (m.id, m.rect)).collect();
        self.apply_static(plan.images, plan.span_image, layout)
    }

    // ----- configuration --------------------------------------------------------------------

    pub fn set_mode(&self, to: WallpaperMode) -> Result<()> {
        let from = self.mode()?;
        if from != to {
            let seeded = seed_on_switch(
                from, &self.db.assignments(from)?, to, &self.db.assignments(to)?,
                &self.plan_monitors(),
            );
            self.db.replace_assignments(to, &seeded)?;
            self.db.set_state("mode", &to)?;
        }
        self.apply_and_report();
        Ok(())
    }

    /// Stores a wallpaper for one display, or for all of them when `monitor` is `None`.
    fn assign(&self, id: i64, monitor: Option<&str>, fit: Option<FitMode>) -> Result<()> {
        let mode = self.mode()?;
        let current = self.db.assignments(mode)?;
        let keys: Vec<String> = match (mode, monitor) {
            (WallpaperMode::Independent, Some(m)) => vec![m.to_string()],
            (WallpaperMode::Independent, None) => {
                lock(&self.monitors).iter().map(|m| m.id.clone()).collect()
            }
            _ => vec![ALL_MONITORS.to_string()],
        };
        for key in keys {
            let fit = fit.or_else(|| current.get(&key).map(|a| a.fit)).unwrap_or_default();
            self.db.set_assignment(mode, &key, Assignment { wallpaper_id: id, fit })?;
        }
        self.db.mark_used(id)
    }

    pub fn apply_wallpaper(&self, id: i64, monitor: Option<&str>, fit: Option<FitMode>) -> Result<()> {
        let w = self.db.wallpaper(id)?;
        if !Path::new(&w.path).is_file() {
            return Err(Error::msg("The file was moved or deleted. Locate it in My Wallpapers first."));
        }
        self.assign(id, monitor, fit)?;
        // Choosing a wallpaper by hand ends the automatic rotation.
        self.set_active_playlist(None)?;
        self.apply_and_report();
        Ok(())
    }

    pub fn set_fit(&self, monitor: Option<&str>, fit: FitMode) -> Result<()> {
        let mode = self.mode()?;
        let key = match mode {
            WallpaperMode::Independent => {
                monitor.ok_or_else(|| Error::msg("Choose a display first"))?
            }
            _ => ALL_MONITORS,
        };
        if let Some(a) = self.db.assignments(mode)?.get(key) {
            self.db.set_assignment(mode, key, Assignment { fit, ..*a })?;
            self.apply_and_report();
        }
        Ok(())
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        self.db.save_settings(s)?;
        self.engine.set_options(engine_options(s));
        self.changed();
        Ok(())
    }

    pub fn set_paused(&self, paused: bool) {
        self.engine.set_user_paused(paused);
    }

    // ----- playlists ------------------------------------------------------------------------

    pub fn active_playlist(&self) -> Result<Option<ActivePlaylist>> {
        Ok(self.db.state::<Option<ActivePlaylist>>("activePlaylist")?.flatten())
    }

    fn set_active_playlist(&self, a: Option<ActivePlaylist>) -> Result<()> {
        self.db.set_state("activePlaylist", &a)
    }

    pub fn start_playlist(&self, playlist_id: i64, monitor_id: Option<String>) -> Result<()> {
        self.set_active_playlist(Some(ActivePlaylist {
            playlist_id, monitor_id, current: None, changed_at: now(),
        }))?;
        self.next_wallpaper()
    }

    pub fn stop_playlist(&self) -> Result<()> {
        self.set_active_playlist(None)?;
        self.playlists_changed();
        Ok(())
    }

    pub fn playlists_changed(&self) {
        self.post(Message::Reschedule);
        self.changed();
    }

    /// Advances the active playlist, or the whole library when none is active.
    pub fn next_wallpaper(&self) -> Result<()> {
        let library = self.db.wallpapers()?;
        let usable = |id: &i64| {
            library.iter().any(|w| w.id == *id && Path::new(&w.path).is_file())
        };
        let mode = self.mode()?;
        let active = self.active_playlist()?;
        let list = match &active {
            Some(a) => self.db.playlists()?.into_iter().find(|p| p.id == a.playlist_id),
            None => None,
        };
        let (items, shuffle): (Vec<i64>, bool) = match &list {
            Some(l) => (l.items.iter().copied().filter(usable).collect(), l.shuffle),
            None => (library.iter().map(|w| w.id).filter(usable).collect(), false),
        };
        let current = match &active {
            Some(a) => a.current,
            None => {
                let assigned = self.db.assignments(mode)?;
                let primary =
                    lock(&self.monitors).iter().find(|m| m.primary).map(|m| m.id.clone());
                assigned
                    .get(ALL_MONITORS)
                    .or_else(|| assigned.get(&primary?))
                    .map(|a| a.wallpaper_id)
            }
        };
        let index = current.and_then(|c| items.iter().position(|i| *i == c));
        // The sub-second clock is random enough for shuffling wallpapers.
        let random = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::from(d.subsec_nanos()) / 100);
        let Some(next) = next_index(items.len(), index, shuffle, random).map(|i| items[i]) else {
            if active.is_some() {
                self.set_active_playlist(None)?;
                self.changed();
            }
            return Err(Error::msg("There is no available wallpaper to switch to"));
        };
        let monitor = active.as_ref().and_then(|a| a.monitor_id.clone());
        self.assign(next, monitor.as_deref(), None)?;
        if let Some(a) = active {
            self.set_active_playlist(Some(ActivePlaylist {
                current: Some(next), changed_at: now(), ..a
            }))?;
        }
        self.apply_and_report();
        Ok(())
    }

    // ----- library --------------------------------------------------------------------------

    /// Imports files on the calling worker thread, reporting progress as it goes.
    pub fn import(self: &Arc<Self>, paths: Vec<PathBuf>) -> Result<ImportReport> {
        let app = self.clone();
        com::run_sta(move || {
            let files = media::expand(paths);
            let mut report = ImportReport::default();
            for (i, path) in files.iter().enumerate() {
                (app.notify)(Notice::Import(ImportProgress { done: i, total: files.len() }));
                let text = path.to_string_lossy();
                if app.db.has_path(&text)? {
                    report.duplicates += 1;
                    continue;
                }
                let added = media::inspect(path, &app.paths.thumbnails, &app.engine)
                    .and_then(|w| app.db.add_wallpaper(&w));
                match added {
                    Ok(id) => report.added.push(id),
                    Err(e) => {
                        tracing::warn!("import of {text} failed: {e}");
                        report.failed.push(ImportFailure {
                            file: path.file_name().unwrap_or_default().to_string_lossy().into(),
                            reason: e.to_string(),
                        });
                    }
                }
            }
            (app.notify)(Notice::Import(ImportProgress { done: files.len(), total: files.len() }));
            app.changed();
            Ok(report)
        })
    }

    pub fn relocate(self: &Arc<Self>, id: i64, path: PathBuf) -> Result<()> {
        let old = self.db.wallpaper(id)?;
        if media::kind_of(&path) != Some(old.kind) {
            return Err(Error::msg("Choose a file of the same type (image or video)"));
        }
        if self.db.has_path(&path.to_string_lossy())? {
            return Err(Error::msg("That file is already in your library"));
        }
        let app = self.clone();
        com::run_sta(move || {
            let w = media::inspect(&path, &app.paths.thumbnails, &app.engine)?;
            app.db.relocate_wallpaper(id, &w)
        })?;
        self.reapply_if_active();
        Ok(())
    }

    pub fn remove(&self, ids: &[i64]) -> Result<()> {
        for id in ids {
            let w = self.db.wallpaper(*id)?;
            self.db.remove_wallpaper(*id)?;
            if let Some(t) = w.thumbnail {
                if let Err(e) = std::fs::remove_file(&t) {
                    tracing::debug!("thumbnail {t}: {e}");
                }
            }
        }
        self.reapply_if_active();
        Ok(())
    }

    fn reapply_if_active(&self) {
        if self.applied.load(Ordering::Relaxed) {
            self.apply_and_report();
        } else {
            self.changed();
        }
    }

    pub fn set_favorite(&self, id: i64, on: bool) -> Result<()> {
        self.db.set_favorite(id, on)?;
        self.changed();
        Ok(())
    }

    pub fn reveal(&self, path: PathBuf) -> Result<()> {
        com::run_sta(move || shell::reveal(&path))
    }

    /// Size in bytes of thumbnails and rendered images.
    pub fn cache_size(&self) -> u64 {
        [&self.paths.thumbnails, &self.paths.rendered]
            .into_iter()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flat_map(|d| d.flatten())
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.len())
            .sum()
    }

    /// Deletes thumbnails nothing refers to and recreates missing ones. Returns bytes freed.
    pub fn clean_cache(self: &Arc<Self>) -> Result<u64> {
        let app = self.clone();
        com::run_sta(move || {
            let before = app.cache_size();
            let library = app.db.wallpapers()?;
            let used: Vec<PathBuf> =
                library.iter().filter_map(|w| w.thumbnail.as_ref().map(PathBuf::from)).collect();
            for e in std::fs::read_dir(&app.paths.thumbnails)?.flatten() {
                if !used.contains(&e.path()) {
                    std::fs::remove_file(e.path())?;
                }
            }
            let freed = before.saturating_sub(app.cache_size());
            for w in &library {
                let gone = w.thumbnail.as_ref().is_none_or(|t| !Path::new(t).is_file());
                if gone && Path::new(&w.path).is_file() {
                    match media::inspect(Path::new(&w.path), &app.paths.thumbnails, &app.engine) {
                        Ok(n) => app.db.set_thumbnail(w.id, n.thumbnail.as_deref())?,
                        Err(e) => tracing::warn!("no thumbnail for {}: {e}", w.path),
                    }
                }
            }
            app.changed();
            Ok(freed)
        })
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        let mode = self.mode()?;
        let monitors = lock(&self.monitors).clone();
        let disconnected = self
            .db
            .disconnected_with_assignment(&monitors)?
            .into_iter()
            .map(|(id, name)| KnownMonitor { id, name })
            .collect();
        let wallpapers = self
            .db
            .wallpapers()?
            .into_iter()
            .map(|w| LibraryItem { missing: !Path::new(&w.path).is_file(), wallpaper: w })
            .collect();
        Ok(Snapshot {
            settings: self.db.settings()?,
            mode,
            assignments: self.db.assignments(mode)?,
            monitors,
            disconnected,
            wallpapers,
            playlists: self.db.playlists()?,
            active_playlist: self.active_playlist()?,
            engine: lock(&self.status).clone(),
            applied: self.applied.load(Ordering::Relaxed),
            error: lock(&self.error).clone(),
        })
    }

    pub fn is_applied(&self) -> bool {
        self.applied.load(Ordering::Relaxed)
    }

    pub fn is_paused(&self) -> bool {
        lock(&self.status).user_paused
    }
}
