//! The Peek key through the xdg-desktop-portal GlobalShortcuts portal.
//!
//! KDE sends `Activated` when the key goes down and `Deactivated` when it goes
//! up, while focus stays in another App, and swallows the key so the App never
//! sees it. The key is chosen once, in the portal's dialog on the first run;
//! after that it is changed in System Settings → Shortcuts.

use ashpd::desktop::{
    ResponseError,
    global_shortcuts::{GlobalShortcuts, NewShortcut, Shortcut},
};
use calloop::channel::Sender;
use futures_lite::{Stream, StreamExt};

use crate::PORTAL_APP_ID;

const PEEK_ID: &str = "peek";
const PEEK_DESCRIPTION: &str = "Show the cheat sheet of the current app";
/// Only a wish for the first binding, in XDG shortcuts spec notation (xkb keysym names).
const PEEK_PREFERRED_TRIGGER: &str = "Scroll_Lock";
const BIND_HINT: &str = "Bind it in System Settings → Shortcuts → Hotkey Overlay";

/// What the portal tells the event loop.
#[derive(Debug)]
pub enum PortalEvent {
    PeekPressed,
    PeekReleased,
    /// The portal cannot be used; the program cannot work without it.
    Failed(String),
}

enum Signal {
    Pressed,
    Released,
    Changed(Vec<Shortcut>),
}

/// Talks to the portal until the connection ends, forwarding Peek key events.
pub async fn run(events: Sender<PortalEvent>) {
    let error = match listen(&events).await {
        Ok(()) => "the portal stopped sending signals".to_owned(),
        Err(error) => error.to_string(),
    };
    let _ = events.send(PortalEvent::Failed(error));
}

async fn listen(events: &Sender<PortalEvent>) -> Result<(), Box<dyn std::error::Error>> {
    // Since xdg-desktop-portal 1.21, an unsandboxed program needs an app id,
    // registered before any other portal call and matching a `.desktop` file.
    if let Err(error) = ashpd::register_host_app(PORTAL_APP_ID.try_into()?).await {
        return Err(format!(
            "{error}. The portal needs {PORTAL_APP_ID}.desktop: run `hotkey-overlay install`"
        )
        .into());
    }
    let portal = GlobalShortcuts::new().await?;
    log::debug!("GlobalShortcuts portal version {}", portal.version());
    let session = portal.create_session(Default::default()).await?;

    // Subscribe before binding, so that no signal is missed.
    let activated = portal.receive_activated().await?;
    let deactivated = portal.receive_deactivated().await?;
    let changed = portal.receive_shortcuts_changed().await?;

    let peek =
        NewShortcut::new(PEEK_ID, PEEK_DESCRIPTION).preferred_trigger(PEEK_PREFERRED_TRIGGER);
    let request = portal
        .bind_shortcuts(&session, &[peek], None, Default::default())
        .await?;
    match request.response() {
        Ok(bound) => report(bound.shortcuts()),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => {
            log::warn!(
                "The shortcut dialog was cancelled, so the Peek key is not bound. {BIND_HINT}"
            )
        }
        Err(error) => return Err(error.into()),
    }

    let mut signals = peek_only(activated.map(|s| (s.shortcut_id().to_owned(), Signal::Pressed)))
        .or(peek_only(
            deactivated.map(|s| (s.shortcut_id().to_owned(), Signal::Released)),
        ))
        .or(changed.map(|s| Signal::Changed(s.shortcuts().to_vec())));

    while let Some(signal) = signals.next().await {
        let event = match signal {
            Signal::Pressed => PortalEvent::PeekPressed,
            Signal::Released => PortalEvent::PeekReleased,
            Signal::Changed(shortcuts) => {
                report(&shortcuts);
                continue;
            }
        };
        log::debug!("{event:?}");
        if events.send(event).is_err() {
            // The event loop is gone: the program is exiting.
            break;
        }
    }
    drop(session);
    Ok(())
}

fn peek_only(signals: impl Stream<Item = (String, Signal)>) -> impl Stream<Item = Signal> {
    signals.filter_map(|(id, signal)| (id == PEEK_ID).then_some(signal))
}

/// Logs which key the Peek key is bound to, warning when it is not bound.
fn report(shortcuts: &[Shortcut]) {
    match shortcuts.iter().find(|s| s.id() == PEEK_ID) {
        Some(peek) if !peek.trigger_description().is_empty() => {
            log::info!("Peek key: {}", peek.trigger_description());
        }
        _ => log::warn!("The Peek key is not bound. {BIND_HINT}"),
    }
}
