//! The Peek key and the System peek key through the xdg-desktop-portal
//! GlobalShortcuts portal.
//!
//! KDE sends `Activated` when the key goes down and `Deactivated` when it goes
//! up, while focus stays in another App, and swallows the key so the App never
//! sees it. The keys are chosen once, in the dialog KDE shows for shortcuts it
//! does not know yet, normally during `install`; there the person accepts the
//! suggested keys or sets others. After that they are changed in System
//! Settings → Shortcuts.

use ashpd::desktop::{
    ResponseError, Session,
    global_shortcuts::{self, GlobalShortcuts, NewShortcut},
};
use calloop::channel::Sender;
use futures_lite::StreamExt;

use crate::PORTAL_APP_ID;

/// A shortcut this program binds.
struct PeekShortcut {
    id: &'static str,
    /// For messages.
    name: &'static str,
    /// What the portal's dialog and System Settings call it.
    description: &'static str,
    /// The key suggested for the first binding in XDG shortcuts spec notation
    /// (xkb keysym names).
    trigger: &'static str,
}

const PEEK_ID: &str = "peek";
const SYSTEM_PEEK_ID: &str = "system-peek";
const SHORTCUTS: [PeekShortcut; 2] = [
    PeekShortcut {
        id: PEEK_ID,
        name: "Peek key",
        description: "Show the cheat sheet of the current app",
        trigger: "Scroll_Lock",
    },
    PeekShortcut {
        id: SYSTEM_PEEK_ID,
        name: "System peek key",
        description: "Show the system cheat sheet",
        trigger: "Pause",
    },
];
/// Where the keys are changed.
const SETTINGS_PAGE: &str = "System Settings → Shortcuts → Hotkey Overlay";

/// What a shortcut of this program is bound to.
pub struct Binding {
    shortcut: &'static PeekShortcut,
    /// The keys as KDE names them, or `None` when nothing is bound.
    keys: Option<String>,
}

/// The bindings by the id and the keys of each shortcut the portal reports.
fn bindings<'a>(reported: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Binding> {
    let reported: Vec<_> = reported.into_iter().collect();
    SHORTCUTS
        .iter()
        .map(|shortcut| Binding {
            shortcut,
            keys: reported
                .iter()
                .find(|(id, keys)| *id == shortcut.id && !keys.is_empty())
                .map(|(_, keys)| (*keys).to_owned()),
        })
        .collect()
}

/// What `install` prints about the keys: which are bound, and how to bind the rest.
pub fn describe(bindings: &[Binding]) -> String {
    let mut lines: Vec<String> = bindings
        .iter()
        .map(|b| {
            let keys = b.keys.as_deref().unwrap_or("not bound");
            format!("{}: {keys}", b.shortcut.name)
        })
        .collect();
    if bindings.iter().any(|b| b.keys.is_none()) {
        lines.push(format!(
            "To bind the keys, open {SETTINGS_PAGE} and set a key for:"
        ));
        let unbound = bindings.iter().filter(|b| b.keys.is_none());
        lines.extend(unbound.map(|b| format!("  {}", b.shortcut.description)));
        lines.push("The running Hotkey Overlay picks them up at once.".to_owned());
    }
    lines.join("\n")
}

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
    Changed(Vec<Binding>),
}

/// Talks to the portal until the connection ends, forwarding key events.
pub async fn run(events: Sender<PortalEvent>) {
    let error = match listen(&events).await {
        Ok(()) => "the portal stopped sending signals".to_owned(),
        Err(error) => error.to_string(),
    };
    let _ = events.send(PortalEvent::Failed(error));
}

/// Binds the keys and returns what they are bound to. The first time, KDE asks
/// in a dialog, and this blocks until the person answers it.
///
/// KDE remembers a cancelled dialog too: the shortcuts stay known to it without
/// keys, and it never asks for them again.
pub fn bind_keys() -> Result<Vec<Binding>, Box<dyn std::error::Error>> {
    zbus::block_on(async {
        let (portal, session) = open().await?;
        let bindings = bind(&portal, &session).await?;
        // The installed copy opens its own session: this one must be gone first.
        if let Err(error) = session.close().await {
            log::warn!("Cannot close the portal session: {error}");
        }
        Ok(bindings)
    })
}

/// Opens a session with the portal under this program's app id.
async fn open() -> Result<(GlobalShortcuts, Session<GlobalShortcuts>), Box<dyn std::error::Error>> {
    // Since xdg-desktop-portal 1.21, an unsandboxed program needs an app id,
    // registered before any other portal call and matching a `.desktop` file.
    if let Err(error) = ashpd::register_host_app(PORTAL_APP_ID.try_into()?).await {
        return Err(format!(
            "{error}. The portal needs {PORTAL_APP_ID}.desktop, which `hotkey-overlay install` writes"
        )
        .into());
    }
    let portal = GlobalShortcuts::new().await?;
    log::debug!("GlobalShortcuts portal version {}", portal.version());
    let session = portal.create_session(Default::default()).await?;
    Ok((portal, session))
}

/// Binds the shortcuts in `session`. A cancelled dialog is no error: nothing is bound.
async fn bind(
    portal: &GlobalShortcuts,
    session: &Session<GlobalShortcuts>,
) -> Result<Vec<Binding>, Box<dyn std::error::Error>> {
    let shortcuts =
        SHORTCUTS.map(|s| NewShortcut::new(s.id, s.description).preferred_trigger(s.trigger));
    let request = portal
        .bind_shortcuts(session, &shortcuts, None, Default::default())
        .await?;
    match request.response() {
        Ok(bound) => Ok(from_portal(bound.shortcuts())),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => {
            log::info!("The shortcut dialog was cancelled");
            Ok(bindings([]))
        }
        Err(error) => Err(error.into()),
    }
}

fn from_portal(shortcuts: &[global_shortcuts::Shortcut]) -> Vec<Binding> {
    bindings(shortcuts.iter().map(|s| (s.id(), s.trigger_description())))
}

async fn listen(events: &Sender<PortalEvent>) -> Result<(), Box<dyn std::error::Error>> {
    let (portal, session) = open().await?;

    // Subscribe before binding, so that no signal is missed.
    let activated = portal.receive_activated().await?;
    let deactivated = portal.receive_deactivated().await?;
    let changed = portal.receive_shortcuts_changed().await?;

    report(&bind(&portal, &session).await?);

    let mut signals = activated
        .map(|s| Signal::Pressed(s.shortcut_id().to_owned()))
        .or(deactivated.map(|s| Signal::Released(s.shortcut_id().to_owned())))
        .or(changed.map(|s| Signal::Changed(from_portal(s.shortcuts()))));

    while let Some(signal) = signals.next().await {
        let event = match signal {
            Signal::Pressed(id) if id == PEEK_ID => PortalEvent::PeekPressed,
            Signal::Released(id) if id == PEEK_ID => PortalEvent::PeekReleased,
            Signal::Pressed(id) if id == SYSTEM_PEEK_ID => PortalEvent::SystemPeekPressed,
            Signal::Released(id) if id == SYSTEM_PEEK_ID => PortalEvent::SystemPeekReleased,
            Signal::Pressed(_) | Signal::Released(_) => continue,
            Signal::Changed(bindings) => {
                report(&bindings);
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
fn report(bindings: &[Binding]) {
    for Binding { shortcut, keys } in bindings {
        match keys {
            Some(keys) => log::info!("{}: {keys}", shortcut.name),
            None => log::warn!(
                "The {} is not bound. Bind it in {SETTINGS_PAGE}",
                shortcut.name
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_keys_are_shown_as_the_person_chose_them() {
        let text = describe(&bindings([
            ("peek", "Launch (5)"),
            ("system-peek", "Pause"),
        ]));

        assert_eq!(text, "Peek key: Launch (5)\nSystem peek key: Pause");
    }

    #[test]
    fn a_cancelled_dialog_is_explained_with_both_shortcuts_to_bind() {
        let text = describe(&bindings([]));

        assert_eq!(
            text,
            "Peek key: not bound\n\
             System peek key: not bound\n\
             To bind the keys, open System Settings → Shortcuts → Hotkey Overlay and set a key for:\n  \
             Show the cheat sheet of the current app\n  \
             Show the system cheat sheet\n\
             The running Hotkey Overlay picks them up at once."
        );
    }

    #[test]
    fn a_shortcut_known_to_kde_without_keys_is_not_bound() {
        // What KDE answers after a dialog cancelled earlier: success, no keys.
        let text = describe(&bindings([("system-peek", ""), ("peek", "Scroll Lock")]));

        assert!(
            text.starts_with("Peek key: Scroll Lock\nSystem peek key: not bound\n"),
            "{text}"
        );
        assert!(text.contains("\n  Show the system cheat sheet\n"), "{text}");
        assert!(
            !text.contains("Show the cheat sheet of the current app"),
            "{text}"
        );
    }
}
