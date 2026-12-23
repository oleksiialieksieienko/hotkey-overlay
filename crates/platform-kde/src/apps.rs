//! `hotkey-overlay apps`: the App ids of the open Apps.
//!
//! Like the active App, they come from a KWin script (see [`kwin`]), here one
//! that reports once and is unloaded again. Its name and its file differ from
//! those of the running Overlay, which goes on undisturbed. Only one `apps` at a
//! time uses KWin.

use std::{
    fs::{self, File},
    path::Path,
    sync::mpsc::{self, Sender},
    time::Duration,
};

use hotkey_overlay_core::AppKeys;
use serde::Deserialize;
use zbus::{Connection, connection, fdo::DBusProxy, names::BusName};

use crate::{OBJECT_PATH, PORTAL_APP_ID, kwin};

const SCRIPT: &str = include_str!("../assets/list-windows.js");
const SCRIPT_FILE: &str = "list-windows.js";
/// Must match the `#[zbus::interface]` name below.
const INTERFACE: &str = "io.github.oleksiialieksieienko.HotkeyOverlay.Apps";

/// How long to wait for the script's message, for each answer on D-Bus and for
/// another `apps` to finish.
const REPLY_WAIT: Duration = Duration::from_secs(3);

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Receives the script's call.
struct Receiver {
    messages: Sender<String>,
}

#[zbus::interface(name = "io.github.oleksiialieksieienko.HotkeyOverlay.Apps")]
impl Receiver {
    fn windows_listed(&self, message: String) {
        let _ = self.messages.send(message);
    }
}

/// The App ids of the open Apps as text to print, with the titles of their
/// windows if `titles`. Blocks.
pub fn apps(titles: bool) -> Result<String, crate::Error> {
    let message = list_windows(titles).map_err(|e| -> crate::Error { e })?;
    describe(&message, titles).map_err(|e| format!("Bad message from the KWin script: {e}").into())
}

/// Has KWin run the script once; returns its message.
fn list_windows(titles: bool) -> Result<String, Error> {
    let (sender, messages) = mpsc::channel();
    let connection = zbus::block_on(connect(sender))
        .map_err(|e| format!("Cannot reach KDE Plasma, which this command needs: {e}"))?;
    let service = connection
        .unique_name()
        .ok_or("the D-Bus connection has no name")?
        .to_string();
    let _turn = wait_for_turn()?;
    let script = SCRIPT.replace("@TITLES@", if titles { "true" } else { "false" });
    let path = kwin::write_script(SCRIPT_FILE, &script, &service, INTERFACE)?;

    let message = zbus::block_on(start(&connection, &path)).and_then(|()| {
        messages
            .recv_timeout(REPLY_WAIT)
            .map_err(|_| format!("KWin did not list the windows within {REPLY_WAIT:?}").into())
    });
    // Also after an error: KWin may have loaded the script all the same.
    if let Err(e) = zbus::block_on(unload_all(&connection)) {
        log::warn!("Cannot unload the KWin script: {e}");
    }
    if let Err(e) = fs::remove_file(&path) {
        log::warn!("Cannot remove {}: {e}", path.display());
    }
    message
}

/// The name KWin knows copy `n` of the script by; see [`start`].
fn plugin_name(n: usize) -> String {
    format!("{PORTAL_APP_ID}.apps{n}")
}

/// Loads the script in the file `path` into KWin and runs it.
///
/// KWin numbers a script by how many are loaded, and runs it by that number. If
/// a script loaded earlier is gone by now, the number may belong to another
/// one, such as the Overlay's. Each copy loaded raises the number, so load
/// copies until one gets a free number, and run only that one.
async fn start(connection: &Connection, path: &Path) -> Result<(), Error> {
    // A run that was killed leaves its scripts loaded.
    unload_all(connection).await?;
    let others = kwin::introspect_scripts(connection).await?;
    for n in 0.. {
        let id = kwin::load_script(connection, path, &plugin_name(n)).await?;
        if !others.contains(&format!("\"Script{id}\"")) {
            return kwin::run_script(connection, id).await;
        }
    }
    unreachable!("the numbers grow past those taken")
}

/// Unloads every copy of the script from KWin.
async fn unload_all(connection: &Connection) -> Result<(), Error> {
    let mut n = 0;
    while kwin::unload(connection, &plugin_name(n)).await? {
        n += 1;
    }
    Ok(())
}

/// Waits until no other `apps` uses KWin; the turn lasts until the returned lock
/// is dropped. Runs share the names and the file of the script, and [`start`]
/// needs that no other run loads or unloads one meanwhile.
fn wait_for_turn() -> Result<File, Error> {
    let dir = File::open(kwin::script_dir()?)?;
    let (sender, turn) = mpsc::channel();
    // `lock` has no timeout, so it waits on a thread of its own.
    std::thread::spawn(move || {
        let _ = sender.send(dir.lock().map(|()| dir));
    });
    let dir = turn
        .recv_timeout(REPLY_WAIT)
        .map_err(|_| "another `hotkey-overlay apps` is still running")??;
    Ok(dir)
}

/// Connects to the session bus, where KWin must be, and serves [`Receiver`].
async fn connect(messages: Sender<String>) -> Result<Connection, Error> {
    let connection = connection::Builder::session()
        .method_timeout(REPLY_WAIT)
        .serve_at(OBJECT_PATH, Receiver { messages })
        .build()
        .await?;
    let bus = DBusProxy::new(&connection).await?;
    if !bus.name_has_owner(BusName::try_from(kwin::KWIN)?).await? {
        return Err("KWin is not running in this session".into());
    }
    Ok(connection)
}

/// What the script sends about each window: KWin property names, and the
/// title only when titles were asked for.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WindowMessage {
    desktop_file_name: String,
    resource_class: String,
    #[serde(default)]
    caption: String,
}

/// An open App and the different titles of its windows.
struct OpenApp {
    keys: AppKeys,
    titles: Vec<String>,
}

/// Turns the message of the script into the text to print: a block per App, in
/// the order the script lists the windows, with the fields `match.kde` has in a
/// Cheat sheet, written so that they can be copied there.
fn describe(json: &str, titles: bool) -> Result<String, serde_json::Error> {
    let mut apps: Vec<OpenApp> = Vec::new();
    for window in serde_json::from_str::<Vec<WindowMessage>>(json)? {
        let no_keys = window.desktop_file_name.is_empty() && window.resource_class.is_empty();
        let keys = AppKeys::Kde {
            desktop_file: window.desktop_file_name,
            resource_class: window.resource_class,
        };
        // Without any key there is nothing a Cheat sheet could match.
        if keys.is_shell() || no_keys {
            continue;
        }
        let index = apps
            .iter()
            .position(|app| app.keys == keys)
            .unwrap_or_else(|| {
                apps.push(OpenApp {
                    keys,
                    titles: Vec::new(),
                });
                apps.len() - 1
            });
        let known = &mut apps[index].titles;
        if titles && !window.caption.is_empty() && !known.contains(&window.caption) {
            known.push(window.caption);
        }
    }
    if apps.is_empty() {
        return Ok("No apps are open\n".into());
    }
    let blocks: Vec<String> = apps.iter().map(match_fields).collect();
    Ok(blocks.join("\n"))
}

/// The fields of `match.kde` that fit one App.
fn match_fields(app: &OpenApp) -> String {
    let AppKeys::Kde {
        desktop_file,
        resource_class,
    } = &app.keys;
    let mut text = String::new();
    for (name, value) in [
        ("desktop_file", desktop_file),
        ("resource_class", resource_class),
    ] {
        if !value.is_empty() {
            text.push_str(&format!("{name}: [{}]\n", quoted(value)));
        }
    }
    if !app.titles.is_empty() {
        text.push_str("title:\n");
        for title in &app.titles {
            text.push_str(&format!("  - {}\n", quoted(title)));
        }
    }
    text
}

/// `text` as a JSON string, which is a valid YAML string too.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_app_is_listed_once_with_the_fields_of_match() {
        let json = r#"[
            {"desktopFileName":"org.kde.konsole","resourceClass":"org.kde.konsole"},
            {"desktopFileName":"code","resourceClass":"Code"},
            {"desktopFileName":"org.kde.konsole","resourceClass":"org.kde.konsole"}]"#;
        assert_eq!(
            describe(json, false).unwrap(),
            "desktop_file: [\"org.kde.konsole\"]\n\
             resource_class: [\"org.kde.konsole\"]\n\
             \n\
             desktop_file: [\"code\"]\n\
             resource_class: [\"Code\"]\n"
        );
    }

    #[test]
    fn the_desktop_and_the_panels_are_not_an_app() {
        let json = r#"[
            {"desktopFileName":"org.kde.plasmashell","resourceClass":"plasmashell"},
            {"desktopFileName":"","resourceClass":"plasmashell"},
            {"desktopFileName":"code","resourceClass":"Code"}]"#;
        assert_eq!(
            describe(json, false).unwrap(),
            "desktop_file: [\"code\"]\nresource_class: [\"Code\"]\n"
        );
    }

    #[test]
    fn titles_are_listed_under_their_app_only_when_asked() {
        let json = r#"[
            {"desktopFileName":"firefox","resourceClass":"firefox","caption":"Mail: \"new\""},
            {"desktopFileName":"code","resourceClass":"Code","caption":""},
            {"desktopFileName":"firefox","resourceClass":"firefox","caption":"Docs"},
            {"desktopFileName":"firefox","resourceClass":"firefox","caption":"Docs"}]"#;
        assert_eq!(
            describe(json, true).unwrap(),
            r#"desktop_file: ["firefox"]
resource_class: ["firefox"]
title:
  - "Mail: \"new\""
  - "Docs"

desktop_file: ["code"]
resource_class: ["Code"]
"#
        );
        assert!(!describe(json, false).unwrap().contains("title"));
    }

    #[test]
    fn an_empty_field_is_left_out() {
        let json = r#"[
            {"desktopFileName":"","resourceClass":"steam"},
            {"desktopFileName":"","resourceClass":""}]"#;
        assert_eq!(
            describe(json, false).unwrap(),
            "resource_class: [\"steam\"]\n"
        );
    }

    #[test]
    fn no_open_app_is_said_in_words() {
        assert_eq!(describe("[]", false).unwrap(), "No apps are open\n");
    }
}
