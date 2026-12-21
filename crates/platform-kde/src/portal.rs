//! The Peek key and the System peek key through the xdg-desktop-portal
//! GlobalShortcuts portal.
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
use futures_lite::StreamExt;

use crate::PORTAL_APP_ID;

/// The shortcuts this program binds: id, description, and the key wished for
/// the first binding in XDG shortcuts spec notation (xkb keysym names).
const SHORTCUTS: [(&str, &str, &str); 2] = [
    (
        PEEK_ID,
        "Show the cheat sheet of the current app",
        "Scroll_Lock",
    ),
    (SYSTEM_PEEK_ID, "Show the system cheat sheet", "Pause"),
];
const PEEK_ID: &str = "peek";
const SYSTEM_PEEK_ID: &str = "system-peek";
const BIND_HINT: &str = "Bind it in System Settings → Shortcuts → Hotkey Overlay";

/// What the portal tells the event loop.
#[derive(Debug)]
pub enum PortalEvent {
    PeekPressed,
    PeekReleased,
    SystemPeekPressed,
    SystemPeekReleased,
    /// The portal cannot be used; the program cannot work without it.
    Failed(String),
}

enum Signal {
    Pressed(String),
    Released(String),
    Changed(Vec<Shortcut>),
}

/// Talks to the portal until the connection ends, forwarding key events.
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

    let shortcuts = SHORTCUTS.map(|(id, description, trigger)| {
        NewShortcut::new(id, description).preferred_trigger(trigger)
    });
    let request = portal
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await?;
    match request.response() {
        Ok(bound) => report(bound.shortcuts()),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => {
            log::warn!("The shortcut dialog was cancelled, so the keys are not bound. {BIND_HINT}")
        }
        Err(error) => return Err(error.into()),
    }

    let mut signals = activated
        .map(|s| Signal::Pressed(s.shortcut_id().to_owned()))
        .or(deactivated.map(|s| Signal::Released(s.shortcut_id().to_owned())))
        .or(changed.map(|s| Signal::Changed(s.shortcuts().to_vec())));

    while let Some(signal) = signals.next().await {
        let event = match signal {
            Signal::Pressed(id) if id == PEEK_ID => PortalEvent::PeekPressed,
            Signal::Released(id) if id == PEEK_ID => PortalEvent::PeekReleased,
            Signal::Pressed(id) if id == SYSTEM_PEEK_ID => PortalEvent::SystemPeekPressed,
            Signal::Released(id) if id == SYSTEM_PEEK_ID => PortalEvent::SystemPeekReleased,
            Signal::Pressed(_) | Signal::Released(_) => continue,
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

/// Logs which keys the shortcuts are bound to, warning about those not bound.
fn report(shortcuts: &[Shortcut]) {
    for (id, name) in [(PEEK_ID, "Peek key"), (SYSTEM_PEEK_ID, "System peek key")] {
        match shortcuts.iter().find(|s| s.id() == id) {
            Some(shortcut) if !shortcut.trigger_description().is_empty() => {
                log::info!("{name}: {}", shortcut.trigger_description());
            }
            _ => log::warn!("The {name} is not bound. {BIND_HINT}"),
        }
    }
}
