//! Thin bridge between the interface and [`App`]. No logic lives here.
//!
//! Commands are `async` so they run on worker threads and never block the window.

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::core::fit::FitMode;
use crate::core::modes::WallpaperMode;
use crate::db::Settings;
use crate::error::{Error, Result};
use crate::platform::accent;
use crate::state::{App, ImportReport, Snapshot};
use crate::updater;

type S<'a> = State<'a, Arc<App>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    version: String,
    data_dir: PathBuf,
    database: PathBuf,
    thumbnails: PathBuf,
    accent_on_dark: Option<String>,
    accent_on_light: Option<String>,
    image_extensions: &'static [&'static str],
    video_extensions: &'static [&'static str],
}

#[tauri::command]
pub async fn get_environment(app: AppHandle, state: S<'_>) -> Result<Environment> {
    let colors = accent::system_accent()
        .inspect_err(|e| tracing::warn!("system accent colour unavailable: {e}"))
        .ok();
    Ok(Environment {
        version: app.package_info().version.to_string(),
        data_dir: state.paths.data.clone(),
        database: state.paths.database.clone(),
        thumbnails: state.paths.thumbnails.clone(),
        accent_on_dark: colors.as_ref().map(|c| c.on_dark.clone()),
        accent_on_light: colors.map(|c| c.on_light),
        image_extensions: crate::media::IMAGE_EXTENSIONS,
        video_extensions: crate::media::VIDEO_EXTENSIONS,
    })
}

#[tauri::command]
pub async fn get_snapshot(state: S<'_>) -> Result<Snapshot> {
    state.snapshot()
}

#[tauri::command]
pub async fn import_files(state: S<'_>, paths: Vec<PathBuf>) -> Result<ImportReport> {
    state.import(paths)
}

#[tauri::command]
pub async fn remove_wallpapers(state: S<'_>, ids: Vec<i64>) -> Result<()> {
    state.remove(&ids)
}

#[tauri::command]
pub async fn set_favorite(state: S<'_>, id: i64, favorite: bool) -> Result<()> {
    state.set_favorite(id, favorite)
}

#[tauri::command]
pub async fn relocate_wallpaper(state: S<'_>, id: i64, path: PathBuf) -> Result<()> {
    state.relocate(id, path)
}

#[tauri::command]
pub async fn reveal_wallpaper(state: S<'_>, id: i64) -> Result<()> {
    state.reveal(state.db.wallpaper(id)?.path.into())
}

#[tauri::command]
pub async fn reveal_database(state: S<'_>) -> Result<()> {
    state.reveal(state.paths.database.clone())
}

/// Lets the window read one original file, for the preview in the details view.
#[tauri::command]
pub async fn open_preview(app: AppHandle, state: S<'_>, id: i64) -> Result<String> {
    let path = state.db.wallpaper(id)?.path;
    app.asset_protocol_scope().allow_file(&path)?;
    Ok(path)
}

#[tauri::command]
pub async fn apply_wallpaper(
    state: S<'_>, id: i64, monitor_id: Option<String>, fit: Option<FitMode>,
) -> Result<()> {
    state.apply_wallpaper(id, monitor_id.as_deref(), fit)
}

#[tauri::command]
pub async fn restore_wallpaper(state: S<'_>) -> Result<()> {
    state.apply_and_report();
    Ok(())
}

#[tauri::command]
pub async fn set_fit(state: S<'_>, monitor_id: Option<String>, fit: FitMode) -> Result<()> {
    state.set_fit(monitor_id.as_deref(), fit)
}

#[tauri::command]
pub async fn set_mode(state: S<'_>, mode: WallpaperMode) -> Result<()> {
    state.set_mode(mode)
}

#[tauri::command]
pub async fn set_paused(state: S<'_>, paused: bool) -> Result<()> {
    state.set_paused(paused);
    Ok(())
}

#[tauri::command]
pub async fn next_wallpaper(state: S<'_>) -> Result<()> {
    state.next_wallpaper()
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, state: S<'_>, settings: Settings) -> Result<()> {
    let auto = app.autolaunch();
    let changed = state.db.settings()?.start_with_windows != settings.start_with_windows;
    if changed {
        let r = if settings.start_with_windows { auto.enable() } else { auto.disable() };
        r.map_err(|e| Error::msg(format!("Windows did not accept the startup setting: {e}")))?;
    }
    state.save_settings(&settings)?;
    crate::window::apply_theme(&app, settings.theme);
    Ok(())
}

#[tauri::command]
pub async fn create_playlist(state: S<'_>, name: String) -> Result<i64> {
    let id = state.db.create_playlist(&name)?;
    state.playlists_changed();
    Ok(id)
}

#[tauri::command]
pub async fn update_playlist(
    state: S<'_>, id: i64, name: String, interval_minutes: u32, shuffle: bool,
) -> Result<()> {
    state.db.update_playlist(id, &name, interval_minutes, shuffle)?;
    state.playlists_changed();
    Ok(())
}

#[tauri::command]
pub async fn set_playlist_items(state: S<'_>, id: i64, items: Vec<i64>) -> Result<()> {
    state.db.set_playlist_items(id, &items)?;
    state.playlists_changed();
    Ok(())
}

#[tauri::command]
pub async fn delete_playlist(state: S<'_>, id: i64) -> Result<()> {
    if state.active_playlist()?.is_some_and(|a| a.playlist_id == id) {
        state.stop_playlist()?;
    }
    state.db.delete_playlist(id)?;
    state.playlists_changed();
    Ok(())
}

#[tauri::command]
pub async fn start_playlist(state: S<'_>, id: i64, monitor_id: Option<String>) -> Result<()> {
    state.start_playlist(id, monitor_id)
}

#[tauri::command]
pub async fn stop_playlist(state: S<'_>) -> Result<()> {
    state.stop_playlist()
}

#[tauri::command]
pub async fn get_cache_size(state: S<'_>) -> Result<u64> {
    Ok(state.cache_size())
}

#[tauri::command]
pub async fn clean_cache(state: S<'_>) -> Result<u64> {
    state.clean_cache()
}

#[tauri::command]
pub async fn get_update_status(app: AppHandle) -> Result<updater::Status> {
    Ok(updater::status(&app))
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<()> {
    updater::check(&app).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<()> {
    updater::install(&app)
}
