//! KDE Plasma (Wayland) backend: turns portal signals and Wayland outputs into
//! core events, and shows the core's buffer on a layer-shell surface.
//!
//! Everything runs on one thread in a `calloop` event loop, without polling:
//! the Wayland socket and the portal futures wake the loop only when needed.

mod portal;
mod wayland;

use calloop::{EventLoop, channel, futures::executor};
use calloop_wayland_source::WaylandSource;
use hotkey_overlay_core::{Core, Event};
use smithay_client_toolkit::reexports::client::{Connection, globals::registry_queue_init};

use portal::PortalEvent;
use wayland::State;

/// The id the portal knows this program by (not the App id of the active window);
/// a `.desktop` file with this name must exist.
pub const PORTAL_APP_ID: &str = "io.github.oleksiialieksieienko.HotkeyOverlay";

type Error = Box<dyn std::error::Error>;

/// Runs until a fatal error.
pub fn run(core: Core) -> Result<(), Error> {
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
        .insert_source(portal_events, move |event, _, state: &mut State| {
            let channel::Event::Msg(event) = event else {
                return;
            };
            match event {
                PortalEvent::PeekPressed => state.handle(Event::PeekPressed, &qh),
                PortalEvent::PeekReleased => state.handle(Event::PeekReleased, &qh),
                PortalEvent::Failed(error) => {
                    state.fatal = Some(format!("GlobalShortcuts portal: {error}"));
                }
            }
        })
        .map_err(|e| format!("Cannot listen to the portal: {}", e.error))?;

    log::debug!("Running");
    loop {
        event_loop.dispatch(None, &mut state)?;
        if let Some(error) = state.fatal.take() {
            return Err(error.into());
        }
    }
}
