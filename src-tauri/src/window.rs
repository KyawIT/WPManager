//! The settings window. It exists only while open, so its WebView uses no memory afterwards.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::utils::config::WindowEffectsConfig;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::db::Theme;
use crate::error::Result;
use crate::platform::titlebar::{self, ButtonEvent};
use crate::state::App;

const LABEL: &str = "main";

#[derive(Serialize, Deserialize, Clone, Copy)]
struct Placement {
    width: f64,
    height: f64,
    maximized: bool,
}

fn native_theme(t: Theme) -> Option<tauri::Theme> {
    match t {
        Theme::Dark => Some(tauri::Theme::Dark),
        Theme::Light => Some(tauri::Theme::Light),
        Theme::System => None,
    }
}

pub fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL).is_some()
}

/// Shows the window, creating it if necessary. `page` selects the page to show.
pub fn open(app: &AppHandle, page: Option<&str>) {
    // Creating a WebView inside an event handler of the main thread would deadlock on Windows.
    let (app, page) = (app.clone(), page.map(str::to_string));
    std::thread::spawn(move || {
        if let Err(e) = show(&app, page.as_deref()) {
            tracing::error!("could not open the window: {e}");
        }
    });
}

fn show(app: &AppHandle, page: Option<&str>) -> Result<()> {
    if let Some(w) = app.get_webview_window(LABEL) {
        w.unminimize()?;
        w.show()?;
        w.set_focus()?;
        if let Some(p) = page {
            w.emit("navigate", p)?;
        }
        return Ok(());
    }
    let state = app.state::<Arc<App>>();
    let saved: Option<Placement> = state.db.state("window")?;
    let size = saved.map_or((1180.0, 760.0), |p| (p.width, p.height));
    let url = page.map_or("index.html".into(), |p| format!("index.html#{p}"));
    let effects: WindowEffectsConfig = EffectsBuilder::new().effect(Effect::Mica).build();
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(url.into()))
        .title("WPManager")
        .data_directory(state.paths.data.join("webview").join("window"))
        .inner_size(size.0, size.1)
        .min_inner_size(860.0, 560.0)
        .maximized(saved.is_some_and(|p| p.maximized))
        .center()
        .decorations(false)
        .shadow(true)
        .transparent(true)
        // Black with zero alpha is what lets the Mica backdrop through the window surface.
        .background_color(tauri::utils::config::Color(0, 0, 0, 0))
        .effects(effects)
        .theme(native_theme(state.db.settings()?.theme))
        .visible(false)
        .on_page_load(|w, p| {
            // Showing it earlier would flash an empty window.
            if p.event() == tauri::webview::PageLoadEvent::Finished {
                if let Err(e) = w.show().and_then(|_| w.set_focus()) {
                    tracing::error!("could not show the window: {e}");
                }
            }
        })
        .build()?;
    install_max_button(&window)?;
    let w = window.clone();
    window.on_window_event(move |e| match e {
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            if let (Ok(h), Ok(scale)) = (w.hwnd(), w.scale_factor()) {
                if let Err(e) = titlebar::layout(h, scale) {
                    tracing::warn!("title bar layout: {e}");
                }
            }
        }
        WindowEvent::CloseRequested { .. } => closing(&w),
        WindowEvent::Destroyed => {
            let app = w.app_handle().clone();
            // The window is still registered while this event is delivered.
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(2));
                crate::updater::install_if_unused(&app);
            });
        }
        _ => {}
    });
    Ok(())
}

fn install_max_button(window: &WebviewWindow) -> Result<()> {
    let w = window.clone();
    window.run_on_main_thread(move || {
        let app = w.app_handle().clone();
        let callback = Box::new(move |e| {
            let (name, on) = match e {
                ButtonEvent::Hover(on) => ("max-hover", on),
                ButtonEvent::Pressed(on) => ("max-pressed", on),
            };
            if let Err(e) = app.emit(name, on) {
                tracing::debug!("{name}: {e}");
            }
        });
        if let Err(e) = w.hwnd().map_err(Into::into).and_then(titlebar::extend_backdrop) {
            tracing::warn!("Mica is unavailable: {e}");
        }
        let r = w.hwnd().map_err(Into::into).and_then(|h| {
            titlebar::install(h, w.scale_factor().unwrap_or(1.0), callback)
        });
        if let Err(e) = r {
            tracing::warn!("Snap Layouts are unavailable: {e}");
        }
    })?;
    Ok(())
}

fn closing(w: &WebviewWindow) {
    let app = w.app_handle();
    let state = app.state::<Arc<App>>();
    let save = || -> Result<()> {
        let maximized = w.is_maximized()?;
        let old: Option<Placement> = state.db.state("window")?;
        let size = w.inner_size()?.to_logical::<f64>(w.scale_factor()?);
        // A maximised size is not worth remembering as the normal size.
        let (width, height) = match (maximized || w.is_minimized()?, old) {
            (true, Some(o)) => (o.width, o.height),
            (true, None) => (1180.0, 760.0),
            (false, _) => (size.width, size.height),
        };
        state.db.set_state("window", &Placement { width, height, maximized })
    };
    if let Err(e) = save() {
        tracing::warn!("window size was not saved: {e}");
    }
    if state.db.settings().is_ok_and(|s| !s.close_to_tray) {
        app.exit(0);
    }
}

pub fn apply_theme(app: &AppHandle, theme: Theme) {
    if let Some(w) = app.get_webview_window(LABEL) {
        if let Err(e) = w.set_theme(native_theme(theme)) {
            tracing::warn!("theme: {e}");
        }
    }
}
