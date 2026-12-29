//! One video surface: a host window plus the WebView2 instance that plays into it.

use std::path::Path;

use serde_json::json;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    take_pwstr, CreateCoreWebView2ControllerCompletedHandler, ProcessFailedEventHandler,
    TrySuspendCompletedHandler, WebMessageReceivedEventHandler,
};
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, IsWindow, ShowWindow, SW_SHOWNOACTIVATE,
};

use super::window::{self, PlayerId, Signal};
use super::{EngineOptions, Surface};
use crate::core::fit::FitMode;
use crate::error::{Error, Result};

const PLAYER_HTML: &str = include_str!("player.html");

struct View {
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
}

pub struct Player {
    pub id: PlayerId,
    pub surface: Surface,
    pub hwnd: HWND,
    /// The first frame is on screen.
    pub ready: bool,
    pub error: Option<String>,
    pub playing: bool,
    /// Rendering is switched off because nobody can see this surface.
    hidden: bool,
    view: Option<View>,
}

fn options_json(o: &EngineOptions, fit: FitMode) -> serde_json::Value {
    json!({ "objectFit": fit.object_fit(), "muted": o.muted, "volume": o.volume, "loop": o.looped })
}

impl Player {
    /// `hwnd` is owned by the player from here on.
    pub fn new(
        id: PlayerId, surface: Surface, hwnd: HWND, env: &ICoreWebView2Environment,
    ) -> Result<Self> {
        let player = Self {
            id, surface, hwnd, ready: false, error: None, playing: false, hidden: false, view: None,
        };
        let done = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |hr, c| {
            let result = hr.and_then(|_| c.ok_or_else(windows::core::Error::empty));
            window::push(Signal::ControllerReady(id, result));
            Ok(())
        }));
        unsafe {
            // The return value only says whether the window was visible before.
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            env.CreateCoreWebView2Controller(hwnd, &done)?;
        }
        Ok(player)
    }

    pub fn is_settled(&self) -> bool {
        self.ready || self.error.is_some()
    }

    /// Configures the WebView and loads the player page.
    pub fn attach_view(&mut self, controller: ICoreWebView2Controller) -> Result<()> {
        let id = self.id;
        unsafe {
            // Work in physical pixels: the surface is already sized per monitor.
            let c3: ICoreWebView2Controller3 = controller.cast()?;
            c3.SetShouldDetectMonitorScaleChanges(false)?;
            c3.SetRasterizationScale(1.0)?;
            c3.SetBoundsMode(COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS)?;
            c3.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 })?;

            let webview = controller.CoreWebView2()?;
            let s = webview.Settings()?;
            s.SetAreDefaultContextMenusEnabled(false)?;
            s.SetAreDevToolsEnabled(false)?;
            s.SetIsStatusBarEnabled(false)?;
            s.SetIsZoomControlEnabled(false)?;
            s.SetAreHostObjectsAllowed(false)?;
            s.SetAreDefaultScriptDialogsEnabled(false)?;

            let mut token = 0;
            webview.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut text = PWSTR::null();
                        args.TryGetWebMessageAsString(&mut text)?;
                        window::push(Signal::Message(id, take_pwstr(text)));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            webview.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    if let Some(a) = args {
                        a.ProcessFailedKind(&mut kind)?;
                    }
                    tracing::warn!("WebView2 process failed in player {id}: kind {}", kind.0);
                    match kind {
                        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                            window::push(Signal::BrowserExited(id))
                        }
                        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                        | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                            window::push(Signal::RendererFailed(id))
                        }
                        // GPU and utility processes are restarted by WebView2 itself.
                        _ => {}
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            self.view = Some(View { controller, webview });
            self.resize()?;
            self.map_media()?;
            self.view()?.webview.NavigateToString(&HSTRING::from(PLAYER_HTML))?;
        }
        Ok(())
    }

    fn view(&self) -> Result<&View> {
        self.view.as_ref().ok_or_else(|| Error::msg("The player is still starting"))
    }

    fn host_name(&self) -> String {
        // `.example` is reserved, so it can never resolve to a real site.
        format!("media{}.wpmanager.example", self.id)
    }

    /// Makes the folder of the media file readable for this one WebView.
    fn map_media(&self) -> Result<()> {
        let folder = self.surface.path.parent().unwrap_or(Path::new(""));
        unsafe {
            let w3: ICoreWebView2_3 = self.view()?.webview.cast()?;
            w3.SetVirtualHostNameToFolderMapping(
                &HSTRING::from(self.host_name()),
                &HSTRING::from(folder.as_os_str()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
            )?;
        }
        Ok(())
    }

    fn post(&self, message: serde_json::Value) -> Result<()> {
        let v = self.view()?;
        unsafe { v.webview.PostWebMessageAsJson(&HSTRING::from(message.to_string()))? };
        Ok(())
    }

    /// Answer to the page's `hello`.
    pub fn load(&mut self, options: &EngineOptions, play: bool, probe: bool) -> Result<()> {
        let file = self.surface.path.file_name().unwrap_or_default().to_string_lossy();
        self.playing = play;
        self.post(json!({
            "type": "load", "host": self.host_name(), "file": file, "probe": probe, "play": play,
            "options": options_json(options, self.surface.fit),
        }))
    }

    pub fn apply_options(&self, options: &EngineOptions) -> Result<()> {
        if self.view.is_none() {
            return Ok(()); // `load` sends the current options.
        }
        self.post(json!({ "type": "options", "options": options_json(options, self.surface.fit) }))
    }

    pub fn set_playing(&mut self, play: bool) -> Result<()> {
        if self.view.is_none() || self.playing == play {
            return Ok(());
        }
        if play {
            self.show()?;
        }
        self.playing = play;
        self.post(json!({ "type": if play { "play" } else { "pause" } }))
    }

    /// Stops rendering and lets WebView2 suspend the page, releasing CPU and memory.
    pub fn hide(&mut self) -> Result<()> {
        if self.hidden || self.view.is_none() {
            return Ok(());
        }
        self.hidden = true;
        let id = self.id;
        unsafe {
            let v = self.view()?;
            v.controller.SetIsVisible(false)?;
            let w3: ICoreWebView2_3 = v.webview.cast()?;
            w3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(move |hr, ok| {
                tracing::debug!("suspend player {id}: {hr:?} {ok}");
                Ok(())
            })))?;
        }
        Ok(())
    }

    /// Switches rendering back on. WebView2 resumes a suspended page when it becomes visible.
    pub fn show(&mut self) -> Result<()> {
        if self.hidden {
            unsafe { self.view()?.controller.SetIsVisible(true)? };
            self.hidden = false;
        }
        Ok(())
    }

    pub fn resize(&self) -> Result<()> {
        if let Some(v) = &self.view {
            let r = self.surface.rect;
            unsafe {
                v.controller.SetBounds(RECT { left: 0, top: 0, right: r.width, bottom: r.height })?
            };
        }
        Ok(())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            if let Some(v) = self.view.take() {
                if let Err(e) = v.controller.Close() {
                    tracing::debug!("closing player {}: {e}", self.id);
                }
            }
            // Explorer destroys our windows itself when it exits.
            if IsWindow(Some(self.hwnd)).as_bool() {
                if let Err(e) = DestroyWindow(self.hwnd) {
                    tracing::warn!("could not destroy surface window: {e}");
                }
            }
        }
    }
}
