//! KDE Plasma (Wayland) backend: turns portal signals, the active window from
//! KWin and Wayland outputs into core events, and shows the core's buffer on a
//! layer-shell surface.
//!
//! Everything runs on one thread in a `calloop` event loop, without polling:
//! the Wayland socket, the D-Bus futures and signals wake the loop only when needed.
#![cfg(target_os = "linux")]

mod apps;
mod config_watch;
mod install;
mod instance;
mod kwin;
mod portal;
mod screen_lock;
#[cfg(test)]
mod test_bus;
mod wayland;

use std::time::{Duration, Instant};

use calloop::{
    EventLoop, channel,
    futures::executor,
    signals::{Signal, Signals},
};
use calloop_wayland_source::WaylandSource;
use hotkey_overlay_core::{ConfigFolder, Core, Event};
use smithay_client_toolkit::reexports::client::{Connection, globals::registry_queue_init};

pub use apps::apps;
pub use install::{install, quit, uninstall};
use kwin::{KwinEvent, KwinScript};
use portal::PortalEvent;
use wayland::State;

/// The id the portal knows this program by (not the App id of the active window);
/// a `.desktop` file with this name must exist.
pub const PORTAL_APP_ID: &str = "io.github.oleksiialieksieienko.HotkeyOverlay";

/// Where this program serves its D-Bus interfaces: the one the KWin script
/// calls, and `Quit`.
const OBJECT_PATH: &str = "/io/github/oleksiialieksieienko/HotkeyOverlay";

type Error = Box<dyn std::error::Error>;

/// The configuration folder: `$XDG_CONFIG_HOME/hotkey-overlay`, by default
/// `~/.config/hotkey-overlay`.
pub fn config_dir() -> Result<std::path::PathBuf, Error> {
    Ok(config_home()?.join("hotkey-overlay"))
}

/// `$XDG_CONFIG_HOME`, by default `~/.config`.
fn config_home() -> Result<std::path::PathBuf, Error> {
    use std::path::{Path, PathBuf};
    match std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|d| d.is_absolute())
    {
        Some(dir) => Ok(dir),
        None => std::env::var_os("HOME")
            .filter(|h| Path::new(h).is_absolute())
            .map(|h| PathBuf::from(h).join(".config"))
            .ok_or_else(|| "HOME is not set to an absolute path".into()),
    }
}

/// How long exiting waits for the KWin script to finish loading, to unload it.
const KWIN_LOAD_WAIT: Duration = Duration::from_secs(1);

/// Runs until SIGINT, SIGTERM or `Quit` on D-Bus, or until a fatal error;
/// first asks the instance already running to quit. `core` has already
/// been fed what `config` read; it is fed again after every change in the folder.
pub fn run(core: Core, config: ConfigFolder) -> Result<(), Error> {
    // First, before any thread starts: threads inherit the blocked signals.
    let signals = Signals::new(&[Signal::SIGINT, Signal::SIGTERM])?;

    // Before KWin and the portal: the old instance unloads its KWin script by
    // the same name as ours, and holds the name until it has.
    let (quit_sender, quits) = channel::channel::<()>();
    let instance = zbus::block_on(async {
        let connection = zbus::Connection::session().await?;
        let on_quit = move || {
            let _ = quit_sender.send(());
        };
        instance::take_over(
            &connection,
            instance::BUS_NAME,
            on_quit,
            instance::QUIT_WAIT,
        )
        .await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(connection)
    })
    .map_err(|e| format!("Cannot take the place of the running instance: {e}"))?;

    let connection = Connection::connect_to_env()
        .map_err(|e| format!("Cannot connect to the Wayland compositor: {e}"))?;
    let (globals, queue) = registry_queue_init(&connection)?;
    let qh = queue.handle();

    let mut event_loop: EventLoop<State> = EventLoop::try_new()?;
    let handle = event_loop.handle();
    let mut state = State::new(&globals, &qh, core)?;

    WaylandSource::new(connection, queue)
        .insert(handle.clone())
        .map_err(|e| format!("Cannot listen to the Wayland compositor: {}", e.error))?;

    let (portal_sender, portal_events) = channel::channel::<PortalEvent>();
    let (portal_executor, scheduler) = executor::<()>()?;
    scheduler.schedule(portal::run(portal_sender))?;
    handle
        .insert_source(portal_executor, |(), _, _| {})
        .map_err(|e| format!("Cannot start the portal executor: {}", e.error))?;
    handle
        .insert_source(portal_events, {
            let qh = qh.clone();
            move |event, _, state: &mut State| {
                let channel::Event::Msg(event) = event else {
                    return;
                };
                match event {
                    PortalEvent::PeekPressed => state.handle(Event::PeekPressed, &qh),
                    PortalEvent::PeekReleased => state.handle(Event::PeekReleased, &qh),
                    PortalEvent::SystemPeekPressed => state.handle(Event::SystemPeekPressed, &qh),
                    PortalEvent::SystemPeekReleased => state.handle(Event::SystemPeekReleased, &qh),
                    PortalEvent::Failed(error) => {
                        state.fatal = Some(format!("GlobalShortcuts portal: {error}"));
                    }
                }
            }
        })
        .map_err(|e| format!("Cannot listen to the portal: {}", e.error))?;

    let _watcher = config_watch::watch(config, &handle, &qh);

    let (lock_sender, locks) = channel::channel::<()>();
    scheduler.schedule(screen_lock::run(lock_sender))?;
    handle
        .insert_source(locks, {
            let qh = qh.clone();
            move |event, _, state: &mut State| {
                if let channel::Event::Msg(()) = event {
                    state.handle(Event::ScreenLocked, &qh);
                }
            }
        })
        .map_err(|e| format!("Cannot listen to the screen locker: {}", e.error))?;

    let (kwin_sender, kwin_events) = channel::channel::<KwinEvent>();
    scheduler.schedule(kwin::run(kwin_sender))?;
    handle
        .insert_source(kwin_events, move |event, _, state: &mut State| {
            let channel::Event::Msg(event) = event else {
                return;
            };
            match event {
                KwinEvent::Loaded(script) => state.kwin = KwinScript::Running(script),
                KwinEvent::Window(message) => {
                    match kwin::parse(&message, |name| state.monitor_named(name)) {
                        Ok(window) => state.handle(Event::AppChanged(window), &qh),
                        Err(e) => log::warn!("Bad message from the KWin script: {e}: {message}"),
                    }
                }
                KwinEvent::Failed(error) => {
                    state.kwin = KwinScript::Stopped;
                    state.fatal = Some(format!("KWin script: {error}"));
                }
            }
        })
        .map_err(|e| format!("Cannot listen to KWin: {}", e.error))?;

    handle
        .insert_source(quits, |event, _, state: &mut State| {
            if let channel::Event::Msg(()) = event {
                state.quit = true;
            }
        })
        .map_err(|e| format!("Cannot listen to Quit: {}", e.error))?;

    handle
        .insert_source(signals, |signal, _, state: &mut State| {
            log::debug!("{:?}: exiting", signal.signal());
            state.quit = true;
        })
        .map_err(|e| format!("Cannot listen to signals: {}", e.error))?;

    log::debug!("Running");
    let result = loop {
        if let Err(e) = event_loop.dispatch(None, &mut state) {
            break Err(e.into());
        }
        if let Some(error) = state.fatal.take() {
            break Err(error.into());
        }
        if state.quit {
            break Ok(());
        }
    };
    // A load still under way would leave the script in KWin: let it finish first.
    let deadline = Instant::now() + KWIN_LOAD_WAIT;
    while matches!(state.kwin, KwinScript::Loading) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || event_loop.dispatch(left, &mut state).is_err() {
            break;
        }
    }
    if let KwinScript::Running(script) = std::mem::replace(&mut state.kwin, KwinScript::Stopped) {
        script.unload();
    }
    // Free the surface and the portal session, and only then the name, which
    // tells a new instance that this one is gone.
    drop(event_loop);
    drop(state);
    drop(instance);
    result
}
