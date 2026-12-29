use std::sync::Arc;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::error::{Error, Result};
use crate::state::App;
use crate::window;

/// Menu entries whose availability follows the playback state.
pub struct TrayItems {
    pause: MenuItem<Wry>,
    resume: MenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let (pause, resume) = (item("pause", "Pause wallpapers")?, item("resume", "Resume wallpapers")?);
    resume.set_enabled(false)?;
    let menu = Menu::with_items(
        app,
        &[
            &item("open", "Open WPManager")?,
            &PredefinedMenuItem::separator(app)?,
            &pause,
            &resume,
            &item("next", "Next wallpaper")?,
            &PredefinedMenuItem::separator(app)?,
            &item("settings", "Settings")?,
            &item("exit", "Exit")?,
        ],
    )?;
    let icon = app.default_window_icon().cloned().ok_or_else(|| Error::msg("The app icon is missing"))?;
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("WPManager")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| handle(app, e.id().as_ref()))
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left, button_state: MouseButtonState::Up, ..
            } = e
            {
                window::open(tray.app_handle(), None);
            }
        })
        .build(app)?;
    app.manage(TrayItems { pause, resume });
    Ok(())
}

fn handle(app: &AppHandle, id: &str) {
    let state = app.state::<Arc<App>>().inner().clone();
    match id {
        "open" => window::open(app, None),
        "settings" => window::open(app, Some("settings")),
        "pause" => state.set_paused(true),
        "resume" => state.set_paused(false),
        "next" => {
            // Applying can take a moment; keep the menu thread free.
            std::thread::spawn(move || {
                if let Err(e) = state.next_wallpaper() {
                    tracing::warn!("next wallpaper: {e}");
                }
            });
        }
        "exit" => app.exit(0),
        _ => {}
    }
}

pub fn update(app: &AppHandle, paused: bool) {
    let Some(items) = app.try_state::<TrayItems>() else { return };
    let r = items.pause.set_enabled(!paused).and_then(|_| items.resume.set_enabled(paused));
    if let Err(e) = r {
        tracing::warn!("tray menu: {e}");
    }
}
