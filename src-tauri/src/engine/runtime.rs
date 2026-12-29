//! Engine state and message loop.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use serde::Deserialize;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::player::Player;
use super::window::{self, CoverageHooks, PlayerId, Signal};
use super::*;
use crate::core::geometry::Rect;
use crate::core::policy::{global_reasons, surface_reasons, PolicySettings, SystemState};
use crate::platform::com::ComGuard;
use crate::platform::coverage::covered_monitors;
use crate::platform::desktop_host::DesktopHost;

const TIMER_ATTACH: usize = 1;
const TIMER_COVERAGE: usize = 2;
const TIMER_HIDE: usize = 3;
const TIMER_DISPLAYS: usize = 4;
const TIMER_PROBE: usize = 5;

const ATTACH_RETRY_MS: u32 = 500;
/// Explorer normally needs one to three seconds to come back.
const ATTACH_ATTEMPTS: u32 = 60;
/// Ten seconds without a desktop count as a failure (still images are shown instead).
const ATTACH_REPORT_AFTER: u32 = 20;
const MAX_CRASHES_PER_MINUTE: usize = 3;
const CRASHING: &str = "The video player keeps crashing. Apply the wallpaper again to retry.";

type ProbeReply = Sender<std::result::Result<ProbeResult, String>>;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum PageMessage {
    Hello,
    Ready,
    Error { message: String },
    Probe { width: u32, height: u32, duration: Option<f64>, jpeg: String },
}

struct Runtime {
    events: HWND,
    data_dir: PathBuf,
    sink: EventSink,
    options: EngineOptions,
    system: SystemState,

    desired: Vec<Surface>,
    players: Vec<Player>,
    failures: HashMap<String, String>,
    crashes: VecDeque<Instant>,
    next_id: PlayerId,

    env: Option<ICoreWebView2Environment>,
    env_generation: u32,
    env_pending: bool,

    host: Option<DesktopHost>,
    host_error: Option<String>,
    attach_attempts: u32,

    hooks: Option<CoverageHooks>,
    covered: HashMap<Rect, bool>,

    probes: VecDeque<(PathBuf, ProbeReply)>,
    active_probe: Option<(Player, ProbeReply)>,

    last_status: Option<EngineStatus>,
}

pub fn run(
    data_dir: PathBuf, options: EngineOptions, sink: EventSink, rx: Receiver<Command>,
    ready: Sender<Result<isize>>,
) {
    let started = (|| -> Result<(ComGuard, HWND)> {
        let com = ComGuard::sta()?;
        Ok((com, window::create_event_window()?))
    })();
    let (_com, events) = match started {
        Ok(v) => v,
        Err(e) => {
            let _ = ready.send(Err(e)); // The starter is gone only if the app is exiting.
            return;
        }
    };
    let mut rt = Runtime {
        events, data_dir, sink, options,
        system: SystemState { on_battery: on_battery(), ..Default::default() },
        desired: vec![], players: vec![], failures: HashMap::new(), crashes: VecDeque::new(),
        next_id: 1, env: None, env_generation: 0, env_pending: false,
        host: None, host_error: None, attach_attempts: 0,
        hooks: None, covered: HashMap::new(),
        probes: VecDeque::new(), active_probe: None, last_status: None,
    };
    let _ = ready.send(Ok(events.0 as isize));

    let mut msg = MSG::default();
    'main: while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        unsafe {
            // The result only reports whether a key message was translated.
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        loop {
            if let Ok(c) = rx.try_recv() {
                if matches!(c, Command::Shutdown) {
                    break 'main;
                }
                rt.command(c);
            } else if let Some(s) = window::next_signal() {
                rt.signal(s);
            } else {
                break;
            }
        }
        rt.publish();
    }
    rt.close();
    tracing::info!("wallpaper engine stopped");
}

fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    match unsafe { GetSystemPowerStatus(&mut s) } {
        Ok(()) => s.ACLineStatus == 0,
        Err(e) => {
            tracing::warn!("GetSystemPowerStatus failed: {e}");
            false
        }
    }
}

impl Runtime {
    fn command(&mut self, c: Command) {
        match c {
            Command::SetSurfaces(s) => {
                self.desired = s;
                self.failures.clear();
                self.reconcile();
            }
            Command::SetOptions(o) => {
                let restart = o.hardware_acceleration != self.options.hardware_acceleration;
                self.options = o;
                if restart {
                    self.reset_environment();
                }
                for p in &self.players {
                    log_err("apply options", p.apply_options(&self.options));
                }
                self.reconcile();
            }
            Command::SetUserPaused(p) => {
                self.system.user_paused = p;
                self.apply_policy();
            }
            Command::RestoreOrder => self.restore_order(),
            Command::Probe(path, reply) => {
                self.probes.push_back((path, reply));
                self.start_probe();
            }
            Command::Shutdown => unreachable!("handled by the message loop"),
        }
    }

    fn signal(&mut self, s: Signal) {
        match s {
            Signal::EnvironmentReady(generation, result) => {
                if generation != self.env_generation {
                    return;
                }
                self.env_pending = false;
                match result {
                    Ok(env) => self.env = Some(env),
                    Err(e) => {
                        tracing::error!("WebView2 is not available: {e}");
                        let text = format!("The WebView2 runtime could not start: {e}");
                        for s in &self.desired {
                            self.failures.insert(s.key.clone(), text.clone());
                        }
                        for (_, reply) in self.probes.drain(..) {
                            let _ = reply.send(Err(text.clone())); // Caller may have timed out.
                        }
                        return;
                    }
                }
                self.reconcile();
                self.start_probe();
            }
            Signal::ControllerReady(id, result) => self.controller_ready(id, result),
            Signal::Message(id, text) => match serde_json::from_str(&text) {
                Ok(m) => self.page_message(id, m),
                Err(e) => tracing::warn!("unexpected message from player {id}: {e}"),
            },
            Signal::RendererFailed(id) => self.renderer_failed(id),
            Signal::BrowserExited(id) => {
                // Every player reports the same exit; the first report replaces them all.
                if self.players.iter().any(|p| p.id == id) {
                    let retry = self.note_crash();
                    self.reset_environment();
                    if !retry {
                        for s in &self.desired {
                            self.failures.insert(s.key.clone(), CRASHING.into());
                        }
                    }
                    self.reconcile();
                }
            }
            Signal::HostDestroyed(hwnd) => {
                if self.players.iter().any(|p| p.hwnd.0 as isize == hwnd) {
                    tracing::warn!("Explorer removed a wallpaper surface; reattaching");
                    self.detach_all();
                    self.schedule_attach();
                }
            }
            Signal::ShellRestarted => {
                tracing::info!("Explorer restarted");
                // Often the retry timer has already reattached by the time Explorer announces itself.
                if self.host.is_some_and(|h| h.is_alive()) {
                    self.restore_order();
                } else {
                    self.detach_all();
                    self.reconcile();
                }
                (self.sink)(EngineEvent::ShellRestarted);
            }
            // Windows sends several of these per change, so wait until the layout settles.
            Signal::DisplaysChanged => self.timer(TIMER_DISPLAYS, 400),
            Signal::Locked(l) => {
                tracing::info!("session locked: {l}");
                self.system.locked = l;
                self.apply_policy();
            }
            Signal::Suspended(s) => {
                tracing::info!("system suspended: {s}");
                if !s && self.system.suspended && !self.options.resume_after_sleep {
                    self.system.user_paused = true;
                }
                self.system.suspended = s;
                self.apply_policy();
            }
            Signal::PowerSourceChanged => {
                self.system.on_battery = on_battery();
                self.apply_policy();
            }
            Signal::DisplayOff(off) => {
                self.system.display_off = off;
                self.apply_policy();
            }
            Signal::WindowsMoved => self.timer(TIMER_COVERAGE, 200),
            Signal::Timer(id) => self.timer_fired(id),
        }
    }

    fn timer(&self, id: usize, ms: u32) {
        if unsafe { SetTimer(Some(self.events), id, ms, None) } == 0 {
            tracing::error!("SetTimer {id} failed");
        }
    }

    /// All timers are one-shot.
    fn timer_fired(&mut self, id: usize) {
        if let Err(e) = unsafe { KillTimer(Some(self.events), id) } {
            tracing::debug!("KillTimer {id}: {e}");
        }
        match id {
            TIMER_ATTACH => self.reconcile(),
            TIMER_COVERAGE => {
                if let Some(h) = &mut self.hooks {
                    h.follow_foreground();
                }
                self.update_coverage();
                self.apply_policy();
            }
            TIMER_HIDE => {
                for i in 0..self.players.len() {
                    if self.is_invisible(&self.players[i].surface) {
                        log_err("suspend player", self.players[i].hide());
                    }
                }
            }
            TIMER_DISPLAYS => {
                (self.sink)(EngineEvent::DisplaysChanged);
            }
            TIMER_PROBE => self.finish_probe(Err("The video did not load in time".into())),
            _ => {}
        }
    }

    // ----- desktop attachment -------------------------------------------------------------

    fn schedule_attach(&mut self) {
        if self.attach_attempts < ATTACH_ATTEMPTS {
            self.attach_attempts += 1;
            self.timer(TIMER_ATTACH, ATTACH_RETRY_MS);
        }
    }

    fn detach_all(&mut self) {
        self.players.clear();
        self.host = None;
        self.attach_attempts = 0;
    }

    fn ensure_host(&mut self) -> Option<DesktopHost> {
        if let Some(h) = self.host.filter(DesktopHost::is_alive) {
            return Some(h);
        }
        match DesktopHost::find() {
            Ok(h) => {
                tracing::info!("attached to desktop, layout {:?}", h.layout);
                self.host = Some(h);
                self.host_error = None;
                self.attach_attempts = 0;
                Some(h)
            }
            Err(e) => {
                tracing::warn!("desktop attachment failed: {e}");
                self.host = None;
                // Explorer is briefly gone during every restart; only report a lasting failure.
                if self.attach_attempts >= ATTACH_REPORT_AFTER {
                    self.host_error = Some(e.to_string());
                }
                self.schedule_attach();
                None
            }
        }
    }

    fn restore_order(&mut self) {
        if self.players.is_empty() {
            return;
        }
        let Some(host) = self.ensure_host() else { return };
        for p in &self.players {
            log_err("restore order", host.place(p.hwnd, &p.surface.rect));
        }
    }

    // ----- environment --------------------------------------------------------------------

    fn ensure_environment(&mut self) -> Option<ICoreWebView2Environment> {
        if self.env.is_none() && !self.env_pending {
            self.env_pending = true;
            let generation = self.env_generation;
            if let Err(e) = self.create_environment(generation) {
                window::push(Signal::EnvironmentReady(generation, Err(e)));
            }
        }
        self.env.clone()
    }

    fn create_environment(&self, generation: u32) -> windows::core::Result<()> {
        // Browser arguments are fixed per user data folder, so each variant gets its own.
        let (folder, extra) = match self.options.hardware_acceleration {
            true => ("engine", ""),
            false => ("engine-software", " --disable-accelerated-video-decode"),
        };
        let options = CoreWebView2EnvironmentOptions::default();
        unsafe {
            options.set_additional_browser_arguments(format!(
                // Windows considers a surface behind the icons "occluded"; pausing is our job.
                "--autoplay-policy=no-user-gesture-required \
                 --disable-features=CalculateNativeWinOcclusion,msSmartScreenProtection,HardwareMediaKeyHandling{extra}"
            ));
        }
        let options: ICoreWebView2EnvironmentOptions = options.into();
        let done = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |hr, env| {
            let r = hr.and_then(|_| env.ok_or_else(windows::core::Error::empty));
            window::push(Signal::EnvironmentReady(generation, r));
            Ok(())
        }));
        let folder = HSTRING::from(self.data_dir.join(folder).as_os_str());
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &done)
        }
    }

    fn reset_environment(&mut self) {
        self.players.clear();
        self.finish_probe(Err("The video engine restarted".into()));
        self.env = None;
        self.env_pending = false;
        self.env_generation += 1;
    }

    // ----- players ------------------------------------------------------------------------

    /// Brings the running players in line with the desired surfaces.
    fn reconcile(&mut self) {
        if self.desired.is_empty() {
            let had_players = !self.players.is_empty();
            self.players.clear();
            self.hooks = None;
            self.covered.clear();
            self.host_error = None;
            if had_players {
                if let Some(h) = self.host.filter(DesktopHost::is_alive) {
                    h.refresh();
                }
            }
            // Ends the engine's WebView2 processes; static wallpapers need none.
            if self.active_probe.is_none() && self.probes.is_empty() {
                self.reset_environment();
            }
            return;
        }
        let Some(host) = self.ensure_host() else { return };
        let Some(env) = self.ensure_environment() else { return };

        for want in self.desired.clone() {
            if self.failures.contains_key(&want.key) {
                continue;
            }
            // The newest player for a key is the current one; older ones are being replaced.
            let current =
                self.players.iter().rposition(|p| p.surface.key == want.key && p.surface.path == want.path)
                .filter(|i| !self.players[i + 1..].iter().any(|p| p.surface.key == want.key));
            if let Some(i) = current {
                let p = &mut self.players[i];
                if p.surface != want {
                    p.surface = want;
                    log_err("move surface", host.place(p.hwnd, &p.surface.rect));
                    log_err("resize surface", p.resize());
                    log_err("update surface", p.apply_options(&self.options));
                }
                continue;
            }
            let key = want.key.clone();
            if let Err(e) = self.create_player(&host, &env, want) {
                tracing::error!("could not create a video surface: {e}");
                self.failures.insert(key, e.to_string());
            }
        }
        if self.hooks.is_none() && self.options.pause_on_fullscreen {
            let mut h = CoverageHooks::new();
            h.follow_foreground();
            self.hooks = Some(h);
        } else if !self.options.pause_on_fullscreen {
            self.hooks = None;
        }
        self.update_coverage();
        self.apply_policy();
        self.retire_replaced();
    }

    fn create_player(
        &mut self, host: &DesktopHost, env: &ICoreWebView2Environment, surface: Surface,
    ) -> Result<()> {
        let hwnd = window::create_surface_window(&surface.rect)?;
        let id = self.next_id;
        self.next_id += 1;
        let rect = surface.rect;
        // From here the player owns the window and destroys it on any error.
        let player = Player::new(id, surface, hwnd, env)?;
        host.attach(hwnd, &rect)?;
        self.players.push(player);
        Ok(())
    }

    fn controller_ready(
        &mut self, id: PlayerId, result: windows::core::Result<ICoreWebView2Controller>,
    ) {
        let player = self
            .players
            .iter_mut()
            .chain(self.active_probe.as_mut().map(|(p, _)| p))
            .find(|p| p.id == id);
        let Some(player) = player else {
            // Replaced while starting.
            if let Ok(c) = result {
                if let Err(e) = unsafe { c.Close() } {
                    tracing::debug!("closing unused controller: {e}");
                }
            }
            return;
        };
        if let Err(e) = result.map_err(Error::from).and_then(|c| player.attach_view(c)) {
            tracing::error!("player {id} could not start: {e}");
            self.player_failed(id, e.to_string());
        }
    }

    fn page_message(&mut self, id: PlayerId, m: PageMessage) {
        if self.active_probe.as_ref().is_some_and(|(p, _)| p.id == id) {
            match m {
                PageMessage::Hello => {
                    let options = self.options;
                    if let Some((p, _)) = &mut self.active_probe {
                        if let Err(e) = p.load(&options, false, true) {
                            self.finish_probe(Err(e.to_string()));
                        }
                    }
                }
                PageMessage::Error { message } => self.finish_probe(Err(message)),
                PageMessage::Probe { width, height, duration, jpeg } => {
                    self.finish_probe(Ok(ProbeResult { width, height, duration, jpeg }))
                }
                PageMessage::Ready => {}
            }
            return;
        }
        let Some(i) = self.players.iter().position(|p| p.id == id) else { return };
        match m {
            PageMessage::Hello => {
                let play = self.reasons(&self.players[i].surface).is_empty();
                let options = self.options;
                if let Err(e) = self.players[i].load(&options, play, false) {
                    self.player_failed(id, e.to_string());
                }
            }
            PageMessage::Ready => {
                self.players[i].ready = true;
                log_err("show surface", window::set_opacity(self.players[i].hwnd, 255));
                self.retire_replaced();
                self.apply_policy();
            }
            PageMessage::Error { message } => {
                tracing::error!("player {id} ({}): {message}", self.players[i].surface.path.display());
                self.player_failed(id, message);
            }
            PageMessage::Probe { .. } => {}
        }
    }

    fn player_failed(&mut self, id: PlayerId, message: String) {
        if self.active_probe.as_ref().is_some_and(|(p, _)| p.id == id) {
            return self.finish_probe(Err(message));
        }
        if let Some(p) = self.players.iter_mut().find(|p| p.id == id) {
            p.error = Some(message);
            log_err("hide failed surface", window::set_opacity(p.hwnd, 0));
        }
        self.retire_replaced();
    }

    /// Destroys old players once every wanted surface shows its first frame (or has failed).
    fn retire_replaced(&mut self) {
        let mut newest: HashMap<&str, PlayerId> = HashMap::new();
        for s in &self.desired {
            if let Some(p) = self.players.iter().rev().find(|p| p.surface == *s) {
                if !p.is_settled() {
                    return;
                }
                newest.insert(&s.key, p.id);
            }
        }
        let keep: Vec<PlayerId> = newest.into_values().collect();
        self.players.retain(|p| keep.contains(&p.id));
    }

    fn renderer_failed(&mut self, id: PlayerId) {
        if self.active_probe.as_ref().is_some_and(|(p, _)| p.id == id) {
            return self.finish_probe(Err("The video decoder crashed".into()));
        }
        let Some(i) = self.players.iter().position(|p| p.id == id) else { return };
        let key = self.players.remove(i).surface.key.clone();
        if self.note_crash() {
            self.reconcile();
        } else {
            self.failures.insert(key, CRASHING.into());
        }
    }

    /// Records a crash. Returns false when there were too many to keep retrying.
    fn note_crash(&mut self) -> bool {
        let now = Instant::now();
        self.crashes.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        self.crashes.push_back(now);
        self.crashes.len() <= MAX_CRASHES_PER_MINUTE
    }

    // ----- playback policy ----------------------------------------------------------------

    fn policy(&self) -> PolicySettings {
        PolicySettings {
            pause_on_fullscreen: self.options.pause_on_fullscreen,
            pause_on_battery: self.options.pause_on_battery,
        }
    }

    fn reasons(&self, s: &Surface) -> Vec<PauseReason> {
        let covered: Vec<bool> =
            s.monitors.iter().map(|m| self.covered.get(m).copied().unwrap_or(false)).collect();
        surface_reasons(&self.system, &self.policy(), &covered)
    }

    /// Paused by the user or on battery keeps the frozen frame visible; the rest is unseen.
    fn is_invisible(&self, s: &Surface) -> bool {
        self.reasons(s)
            .iter()
            .any(|r| !matches!(r, PauseReason::User | PauseReason::Battery))
    }

    fn update_coverage(&mut self) {
        let mut rects: Vec<Rect> =
            self.desired.iter().flat_map(|s| s.monitors.iter().copied()).collect();
        rects.sort_by_key(|r| (r.x, r.y));
        rects.dedup();
        let covering = match self.options.pause_on_fullscreen {
            true => covered_monitors(&rects),
            false => vec![None; rects.len()],
        };
        if let Some(h) = &mut self.hooks {
            h.follow_covering(covering.iter().flatten().copied());
        }
        self.covered = rects.into_iter().zip(covering.iter().map(Option::is_some)).collect();
    }

    fn apply_policy(&mut self) {
        let mut hide_later = false;
        for i in 0..self.players.len() {
            let surface = &self.players[i].surface;
            let (play, invisible) = (self.reasons(surface).is_empty(), self.is_invisible(surface));
            let p = &mut self.players[i];
            if !p.ready {
                continue; // Decided when it becomes ready.
            }
            log_err("change playback", p.set_playing(play));
            if invisible {
                hide_later = true;
            } else {
                log_err("show player", p.show());
            }
        }
        if hide_later {
            // Short interruptions such as Alt+Tab should resume instantly.
            self.timer(TIMER_HIDE, 5000);
        }
    }

    // ----- probing ------------------------------------------------------------------------

    fn start_probe(&mut self) {
        if self.active_probe.is_some() || self.probes.is_empty() {
            return;
        }
        let Some(env) = self.ensure_environment() else { return };
        let Some((path, reply)) = self.probes.pop_front() else { return };
        // Far outside any display: WebView2 needs a real window to decode a frame.
        let rect = Rect::new(-32000, -32000, 320, 180);
        let surface =
            Surface { key: String::new(), rect, monitors: vec![], path, fit: Default::default() };
        let id = self.next_id;
        self.next_id += 1;
        match window::create_surface_window(&rect).and_then(|h| Player::new(id, surface, h, &env)) {
            Ok(p) => {
                self.active_probe = Some((p, reply));
                self.timer(TIMER_PROBE, 15_000);
            }
            Err(e) => {
                let _ = reply.send(Err(e.to_string())); // Caller may have timed out.
                self.start_probe();
            }
        }
    }

    fn finish_probe(&mut self, result: std::result::Result<ProbeResult, String>) {
        let Some((player, reply)) = self.active_probe.take() else { return };
        drop(player);
        let _ = reply.send(result); // Caller may have timed out.
        if !self.probes.is_empty() {
            self.start_probe();
        } else if self.desired.is_empty() {
            self.env = None;
        }
    }

    // ----- status -------------------------------------------------------------------------

    fn status(&self) -> EngineStatus {
        let surfaces = self.desired.iter().map(|s| {
            let player = self.players.iter().rev().find(|p| p.surface == *s);
            let error = self
                .failures
                .get(&s.key)
                .or(player.and_then(|p| p.error.as_ref()))
                .cloned();
            let reasons = self.reasons(s);
            let state = match player {
                _ if error.is_some() => PlayState::Error,
                Some(p) if p.ready && reasons.is_empty() => PlayState::Playing,
                Some(p) if p.ready => PlayState::Paused,
                _ => PlayState::Loading,
            };
            SurfaceStatus { key: s.key.clone(), state, reasons, error }
        });
        EngineStatus {
            layout: self.host.map(|h| h.layout),
            error: self.host_error.clone(),
            user_paused: global_reasons(&self.system, &self.policy()).contains(&PauseReason::User),
            surfaces: surfaces.collect(),
        }
    }

    fn publish(&mut self) {
        let status = self.status();
        if self.last_status.as_ref() != Some(&status) {
            self.last_status = Some(status.clone());
            (self.sink)(EngineEvent::Status(status));
        }
    }

    fn close(&mut self) {
        self.desired.clear();
        self.probes.clear();
        self.active_probe = None;
        self.reconcile();
        if let Err(e) = unsafe { DestroyWindow(self.events) } {
            tracing::warn!("could not destroy the event window: {e}");
        }
    }
}

fn log_err(what: &str, r: Result<()>) {
    if let Err(e) = r {
        tracing::warn!("{what}: {e}");
    }
}
