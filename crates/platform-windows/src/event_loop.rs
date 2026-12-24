//! The message loop: feeds the core and carries out what it answers.

use std::ptr;
use std::time::Instant;

use hotkey_overlay_core::{ActiveWindow, Command, ConfigFolder, Core, Event, Frame, WindowsKeys};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, KillTimer, MSG, SetTimer, WM_TIMER,
};

use crate::active_window::ActiveWindowWatch;
use crate::hook::KeyboardHook;
use crate::monitors::screens;
use crate::screen::Screen;
use crate::window::{
    ACTIVE_WINDOW_CHANGED, CONFIG_CHANGED, DESKTOP_SWITCHED, KEY_EVENT, MONITORS_CHANGED,
    OverlayWindow, SCREEN_LOCKED,
};
use crate::{Error, config_watch, hook, instance, last_error, session};

/// The timer of the Overlay window that waits for the configuration folder to
/// stay unchanged.
const RELOAD_TIMER: usize = 1;

/// How long, in milliseconds, the folder has to stay unchanged before it is read
/// again, so that an editor's save or a sync's partial writes are read once,
/// complete.
const PAUSE: u32 = 300;

struct State {
    core: Core,
    window: OverlayWindow,
    watch: ActiveWindowWatch,
    hook: KeyboardHook,
    config: ConfigFolder,
    /// The keys the hook listens to.
    keys: WindowsKeys,
    /// The active window the core knows.
    active: Option<ActiveWindow>,
    /// The monitors the core knows.
    screens: Vec<Screen>,
}

/// Runs in place of the instance that was running, until the Overlay window is
/// closed, also by another instance, or a fatal error. `core` has already
/// been fed the Settings and the Cheat sheets of `config`, which are read again
/// when they change; `keys` are the ones of these Settings.
pub fn run(core: Core, config: ConfigFolder, keys: WindowsKeys) -> Result<(), Error> {
    let instance = instance::take_over()?;
    if instance.replaced {
        log::info!("Replaced the instance that was running");
    }
    let window = OverlayWindow::new()?;
    let mut state = State {
        core,
        watch: ActiveWindowWatch::start(window.handle, ACTIVE_WINDOW_CHANGED)?,
        hook: hook::start(keys, window.handle, KEY_EVENT)?,
        config,
        keys,
        window,
        active: None,
        screens: Vec::new(),
    };
    state.update_monitors();
    session::watch(state.window.handle, DESKTOP_SWITCHED);
    // Dropping the watcher would end the watch.
    let _watcher = config_watch::watch(state.config.dir(), state.window.handle, CONFIG_CHANGED);
    log::debug!(
        "Running; the Peek key is {}, the System peek key is {}",
        keys.peek_key,
        keys.system_peek_key
    );

    let mut message = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) } {
            -1 => return Err(last_error("Cannot wait for messages")),
            0 => return Ok(()),
            _ => {}
        }
        match message.message {
            KEY_EVENT => {
                let events: Vec<_> = state.hook.events().collect();
                for (event, at) in events {
                    // Not every change comes with an event: a UWP app gets its
                    // inner window some time after it becomes active.
                    state.update_active_window();
                    state.handle(event.into(), at);
                }
            }
            MONITORS_CHANGED => state.update_monitors(),
            ACTIVE_WINDOW_CHANGED => state.update_active_window(),
            SCREEN_LOCKED => {
                log::debug!("Screen locked");
                state.hook.forget_held();
                state.handle(Event::ScreenLocked, Instant::now());
            }
            DESKTOP_SWITCHED => {
                log::debug!("Desktop switched");
                state.hook.forget_held();
            }
            // Each change starts the wait over.
            CONFIG_CHANGED => {
                if unsafe { SetTimer(state.window.handle, RELOAD_TIMER, PAUSE, None) } == 0 {
                    let error = last_error("Cannot wait to read the configuration folder");
                    log::error!("{error}");
                }
            }
            WM_TIMER if message.wParam == RELOAD_TIMER => {
                unsafe { KillTimer(state.window.handle, RELOAD_TIMER) };
                state.read_config();
            }
            _ => {
                unsafe { DispatchMessageW(&message) };
            }
        }
    }
}

impl State {
    fn update_monitors(&mut self) {
        let screens = screens();
        if screens == self.screens {
            return;
        }
        let monitors = screens.iter().map(|s| s.monitor).collect();
        self.screens = screens;
        self.handle(Event::MonitorsChanged(monitors), Instant::now());
        // Its position is relative to the monitors.
        self.update_active_window();
    }

    fn read_config(&mut self) {
        log::debug!("Reading the configuration folder again");
        let (settings, library) = self.config.read();
        let keys = settings.settings.windows;
        if keys != self.keys {
            log::debug!(
                "The Peek key is now {}, the System peek key is {}",
                keys.peek_key,
                keys.system_peek_key
            );
            self.keys = keys;
            self.hook.set_keys(keys);
        }
        self.handle(Event::SettingsLoaded(settings), Instant::now());
        self.handle(Event::CheatSheetsLoaded(library), Instant::now());
    }

    fn update_active_window(&mut self) {
        let was_elevated = self.watch.is_elevated();
        let active = self.watch.read(&self.screens);
        if self.watch.is_elevated() && !was_elevated {
            log::debug!("The active window is elevated: the keys are not seen over it");
            self.hook.forget_held();
        }
        if active == self.active {
            return;
        }
        self.active = active.clone();
        self.handle(Event::AppChanged(active), Instant::now());
    }

    /// Feeds the core an event that happened `at` that time and carries out its answer.
    fn handle(&mut self, event: Event, at: Instant) {
        let pressed = matches!(event, Event::PeekPressed | Event::SystemPeekPressed);
        match self.core.handle_at(event, at) {
            Some(Command::Show(frame)) => {
                if let Err(e) = self.show(&frame) {
                    log::error!("{e}");
                } else if pressed && log::log_enabled!(log::Level::Debug) {
                    // Returns once the desktop with the Overlay has been composed.
                    unsafe { DwmFlush() };
                    log::debug!("First Overlay frame {:?} after the key", at.elapsed());
                }
            }
            Some(Command::Hide) => self.window.hide(),
            None => {}
        }
    }

    fn show(&self, frame: &Frame) -> Result<(), Error> {
        let screen = self
            .screens
            .iter()
            .find(|s| s.monitor.id == frame.monitor)
            .ok_or_else(|| format!("Monitor {:?} is gone", frame.monitor))?;
        self.window.show(frame, screen)
    }
}
