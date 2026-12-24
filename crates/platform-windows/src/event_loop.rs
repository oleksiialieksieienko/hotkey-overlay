//! The message loop: feeds the core and carries out what it answers.

use std::ptr;
use std::time::Instant;

use hotkey_overlay_core::{ActiveWindow, Command, Core, Event, Frame, WindowsKeys};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};

use crate::active_window::ActiveWindowWatch;
use crate::monitors::{Screen, screens};
use crate::window::{ACTIVE_WINDOW_CHANGED, KEY_EVENT, MONITORS_CHANGED, OverlayWindow};
use crate::{Error, hook, last_error};

struct State {
    core: Core,
    window: OverlayWindow,
    watch: ActiveWindowWatch,
    /// The active window the core knows.
    active: Option<ActiveWindow>,
    /// The monitors the core knows.
    screens: Vec<Screen>,
}

/// Runs until the Overlay window is closed or a fatal error. `core` has already
/// been fed the Settings and the Cheat sheets; `keys` are the ones to listen to.
pub fn run(core: Core, keys: WindowsKeys) -> Result<(), Error> {
    let window = OverlayWindow::new()?;
    let mut state = State {
        core,
        watch: ActiveWindowWatch::start(window.handle, ACTIVE_WINDOW_CHANGED)?,
        window,
        active: None,
        screens: Vec::new(),
    };
    state.update_monitors();
    let events = hook::start(keys, state.window.handle, KEY_EVENT)?;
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
                for (event, at) in events.try_iter() {
                    // Not every change comes with an event: a UWP app gets its
                    // inner window some time after it becomes active.
                    state.update_active_window();
                    state.handle(event.into(), at);
                }
            }
            MONITORS_CHANGED => state.update_monitors(),
            ACTIVE_WINDOW_CHANGED => state.update_active_window(),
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

    fn update_active_window(&mut self) {
        let active = self.watch.read(&self.screens);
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
