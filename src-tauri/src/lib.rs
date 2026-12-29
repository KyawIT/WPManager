pub mod commands;
pub mod core;
pub mod db;
pub mod engine;
pub mod error;
mod logging;
pub mod media;
pub mod platform;
pub mod state;
mod tray;
mod updater;
mod window;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, RunEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

use error::Result;
use state::{App, Notice, Paths};

fn setup(app: &AppHandle) -> Result<()> {
    // WPM_DATA_DIR keeps development and tests away from the real library.
    let data = match std::env::var_os("WPM_DATA_DIR") {
        Some(d) => PathBuf::from(d),
        None => app.path().app_local_data_dir()?,
    };
    std::fs::create_dir_all(&data)?;
    app.manage(logging::init(&data)?);
    tracing::info!("WPManager {} starting", app.package_info().version);

    if std::env::args().any(|a| a == "--perf") {
        platform::perf::start();
    }

    let paths = Paths::new(data);
    app.asset_protocol_scope().allow_directory(&paths.thumbnails, false)?;
    let handle = app.clone();
    let state = App::start(
        paths,
        Arc::new(move |n| {
            let sent = match n {
                Notice::Changed => {
                    if let Some(s) = handle.try_state::<Arc<App>>() {
                        tray::update(&handle, s.is_paused());
                    }
                    handle.emit("changed", ())
                }
                Notice::Import(p) => handle.emit("import-progress", p),
            };
            if let Err(e) = sent {
                tracing::warn!("could not notify the window: {e}");
            }
        }),
    )?;

    let mut settings = state.db.settings()?;
    // The user may have switched startup off in Task Manager.
    match app.autolaunch().is_enabled() {
        Ok(on) if on != settings.start_with_windows => {
            settings.start_with_windows = on;
            state.db.save_settings(&settings)?;
        }
        Ok(_) => {}
        Err(e) => tracing::warn!("could not read the startup setting: {e}"),
    }
    let note = updater::take_note(&state, &app.package_info().version.to_string())?;
    app.manage(state);
    updater::start(app)?;
    tray::create(app)?;
    if note.map_or(!settings.launch_minimized, |n| n.window) {
        window::open(app, None);
    }
    Ok(())
}

pub fn run() {
    let result = tauri::Builder::default()
        // Has to be first, so a second launch ends before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| window::open(app, None)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .setup(|app| Ok(setup(app.handle())?))
        .invoke_handler(tauri::generate_handler![
            commands::get_environment,
            commands::get_snapshot,
            commands::import_files,
            commands::remove_wallpapers,
            commands::set_favorite,
            commands::relocate_wallpaper,
            commands::reveal_wallpaper,
            commands::reveal_database,
            commands::open_preview,
            commands::apply_wallpaper,
            commands::restore_wallpaper,
            commands::set_fit,
            commands::set_mode,
            commands::set_paused,
            commands::next_wallpaper,
            commands::save_settings,
            commands::create_playlist,
            commands::update_playlist,
            commands::set_playlist_items,
            commands::delete_playlist,
            commands::start_playlist,
            commands::stop_playlist,
            commands::get_cache_size,
            commands::clean_cache,
            commands::get_update_status,
            commands::check_for_update,
            commands::install_update,
        ])
        .build(tauri::generate_context!());
    let app = match result {
        Ok(a) => a,
        Err(e) => return platform::dialog::fatal(&format!("WPManager could not start.\n\n{e}")),
    };
    app.run(|app, event| match event {
        // Closing the last window keeps the wallpaper running; only an explicit exit has a code.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            if let Some(s) = app.try_state::<Arc<App>>() {
                s.shutdown();
            }
            tracing::info!("WPManager stopped");
        }
        _ => {}
    });
}
