//! The active App from KWin.
//!
//! KWin has no D-Bus call for the active window, so the program brings its own
//! KWin script, built into the binary. At start it writes the script to
//! `$XDG_RUNTIME_DIR/<PORTAL_APP_ID>/` and loads it with
//! `org.kde.kwin.Scripting.loadScript`; the script then calls
//! `ActiveWindowChanged` on this program's D-Bus connection whenever the active
//! window changes. Nothing gets installed; on exit the script is unloaded.
//!
//! The functions that write, load, run and unload a script serve
//! [`crate::apps`] as well.

use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

use calloop::channel::Sender;
use hotkey_overlay_core::{ActiveWindow, AppKeys, MonitorId, WindowGeometry};
use serde::Deserialize;

use crate::{OBJECT_PATH, PORTAL_APP_ID};

const SCRIPT: &str = include_str!("../assets/active-window.js");
const SCRIPT_FILE: &str = "active-window.js";
/// The name KWin knows the script by; only one script per name can be loaded.
const PLUGIN_NAME: &str = PORTAL_APP_ID;
/// Must match the `#[zbus::interface]` name below.
const INTERFACE: &str = "io.github.oleksiialieksieienko.HotkeyOverlay.ActiveWindow";

/// The name of KWin on the session bus.
pub const KWIN: &str = "org.kde.KWin";
const SCRIPTING_PATH: &str = "/Scripting";
const SCRIPTING_INTERFACE: &str = "org.kde.kwin.Scripting";

type Error = Box<dyn std::error::Error + Send + Sync>;

/// What the KWin side tells the event loop.
#[derive(Debug)]
pub enum KwinEvent {
    /// The script runs; keep this to unload it on exit.
    Loaded(Script),
    /// A message of the script about the active window, for [`parse`].
    Window(String),
    /// The script cannot be loaded; the program cannot work without it.
    Failed(String),
}

/// Where the KWin script is in its life.
#[derive(Debug)]
pub enum KwinScript {
    Loading,
    Running(Script),
    /// Failed to load, or unloaded.
    Stopped,
}

/// The loaded script and the D-Bus connection it reports to.
#[derive(Debug)]
pub struct Script {
    connection: zbus::Connection,
    path: PathBuf,
}

impl Script {
    /// Unloads the script from KWin and removes its file. Blocks; call it only
    /// from outside an async task.
    pub fn unload(self) {
        if let Err(e) = zbus::block_on(unload(&self.connection, PLUGIN_NAME)) {
            log::warn!("Cannot unload the KWin script: {e}");
        }
        let _ = fs::remove_file(&self.path);
        log::debug!("KWin script unloaded");
    }
}

/// Receives the script's calls.
struct Receiver {
    events: Sender<KwinEvent>,
}

#[zbus::interface(name = "io.github.oleksiialieksieienko.HotkeyOverlay.ActiveWindow")]
impl Receiver {
    fn active_window_changed(&self, message: String) {
        let _ = self.events.send(KwinEvent::Window(message));
    }
}

/// Loads the script and reports the result; the script's messages follow.
pub async fn run(events: Sender<KwinEvent>) {
    let event = match load(&events).await {
        Ok(script) => KwinEvent::Loaded(script),
        Err(e) => KwinEvent::Failed(e.to_string()),
    };
    let _ = events.send(event);
}

async fn load(events: &Sender<KwinEvent>) -> Result<Script, Error> {
    let mut written = None;
    let result = load_into(events, &mut written).await;
    if result.is_err()
        && let Some(path) = written
    {
        let _ = fs::remove_file(path);
    }
    result
}

/// Loads the script; `written` gets the path of its file once it is written.
async fn load_into(
    events: &Sender<KwinEvent>,
    written: &mut Option<PathBuf>,
) -> Result<Script, Error> {
    let connection = zbus::Connection::session().await?;
    connection
        .object_server()
        .at(
            OBJECT_PATH,
            Receiver {
                events: events.clone(),
            },
        )
        .await?;
    let service = connection
        .unique_name()
        .ok_or("the D-Bus connection has no name")?
        .to_string();
    let path = write_script(SCRIPT_FILE, SCRIPT, &service, INTERFACE)?;
    *written = Some(path.clone());

    // A previous run that crashed leaves its script loaded, and KWin refuses a
    // second script with the same name.
    if unload(&connection, PLUGIN_NAME).await? {
        log::debug!("Unloaded a KWin script left by a previous run");
    }
    let id = load_script(&connection, &path, PLUGIN_NAME).await?;
    run_script(&connection, id).await?;
    Ok(Script { connection, path })
}

/// Loads the script in the file `path` into KWin under the name `plugin`, not
/// running yet, and returns the number KWin gives it.
pub async fn load_script(
    connection: &zbus::Connection,
    path: &Path,
    plugin: &str,
) -> Result<i32, Error> {
    let path_text = path.to_str().ok_or("the runtime directory is not UTF-8")?;
    let id: i32 = call_scripting(connection, "loadScript", &(path_text, plugin)).await?;
    if id < 0 {
        return Err("KWin refused to load the script".into());
    }
    log::debug!("KWin script {} loaded as Script{id}", path.display());
    Ok(id)
}

/// Runs the loaded script that has the number `id`.
pub async fn run_script(connection: &zbus::Connection, id: i32) -> Result<(), Error> {
    connection
        .call_method(
            Some(KWIN),
            format!("{SCRIPTING_PATH}/Script{id}").as_str(),
            Some("org.kde.kwin.Script"),
            "run",
            &(),
        )
        .await?;
    Ok(())
}

/// KWin's description of the loaded scripts: D-Bus introspection XML with a
/// `<node name="ScriptN"/>` for each.
pub async fn introspect_scripts(connection: &zbus::Connection) -> Result<String, Error> {
    Ok(connection
        .call_method(
            Some(KWIN),
            SCRIPTING_PATH,
            Some("org.freedesktop.DBus.Introspectable"),
            "Introspect",
            &(),
        )
        .await?
        .body()
        .deserialize()?)
}

/// Unloads the script named `plugin`; tells whether one was loaded.
pub async fn unload(connection: &zbus::Connection, plugin: &str) -> Result<bool, Error> {
    call_scripting(connection, "unloadScript", &plugin).await
}

/// Calls `method` of KWin's `org.kde.kwin.Scripting` and returns its result.
async fn call_scripting<R>(
    connection: &zbus::Connection,
    method: &str,
    args: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> Result<R, Error>
where
    R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
{
    Ok(connection
        .call_method(
            Some(KWIN),
            SCRIPTING_PATH,
            Some(SCRIPTING_INTERFACE),
            method,
            args,
        )
        .await?
        .body()
        .deserialize()?)
}

/// The private directory for the scripts under `$XDG_RUNTIME_DIR`, created if
/// it is not there yet.
pub fn script_dir() -> Result<PathBuf, Error> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;
    let dir = PathBuf::from(runtime).join(PORTAL_APP_ID);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    Ok(dir)
}

/// Writes `script`, addressed to `interface` of `service`, as `file_name` into
/// [`script_dir`], and returns its path.
pub fn write_script(
    file_name: &str,
    script: &str,
    service: &str,
    interface: &str,
) -> Result<PathBuf, Error> {
    let dir = script_dir()?;
    let path = dir.join(file_name);
    let script = script
        .replace("@SERVICE@", service)
        .replace("@PATH@", OBJECT_PATH)
        .replace("@INTERFACE@", interface);
    fs::write(&path, script).map_err(|e| {
        // It may be there in part, when the disk is full.
        let _ = fs::remove_file(&path);
        format!("Cannot write {}: {e}", path.display())
    })?;
    Ok(path)
}

/// What the script sends about the active window: KWin property names, the
/// frame geometry in logical pixels (fractional since KWin 6), the name of
/// its output, which is the `wl_output` name, and whether it is maximized or
/// full screen.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WindowMessage {
    desktop_file_name: String,
    resource_class: String,
    caption: String,
    output: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    maximized: bool,
}

/// Turns a message of the script into the active window; `null` means none.
/// `monitor` finds a monitor by its output name.
pub fn parse(
    json: &str,
    monitor: impl Fn(&str) -> Option<MonitorId>,
) -> Result<Option<ActiveWindow>, serde_json::Error> {
    let Some(message) = serde_json::from_str::<Option<WindowMessage>>(json)? else {
        return Ok(None);
    };
    Ok(Some(ActiveWindow {
        keys: AppKeys::Kde {
            desktop_file: message.desktop_file_name,
            resource_class: message.resource_class,
        },
        title: message.caption,
        geometry: WindowGeometry {
            monitor: monitor(&message.output),
            x: message.x.round() as i32,
            y: message.y.round() as i32,
            width: message.width.round().max(0.0) as u32,
            height: message.height.round().max(0.0) as u32,
            maximized: message.maximized,
        },
    }))
}

#[cfg(test)]
mod tests {
    use hotkey_overlay_core::{AppKeys, WindowGeometry};

    use super::*;

    fn dp1(name: &str) -> Option<MonitorId> {
        (name == "DP-1").then_some(MonitorId(42))
    }

    #[test]
    fn parses_the_active_window() {
        let json = r#"{"desktopFileName":"org.kde.konsole","resourceClass":"org.kde.konsole",
            "caption":"~ : bash","output":"DP-1","x":100,"y":-20.4,"width":800.6,"height":600,
            "maximized":false}"#;
        assert_eq!(
            parse(json, dp1).unwrap(),
            Some(ActiveWindow {
                keys: AppKeys::Kde {
                    desktop_file: "org.kde.konsole".into(),
                    resource_class: "org.kde.konsole".into(),
                },
                title: "~ : bash".into(),
                geometry: WindowGeometry {
                    monitor: Some(MonitorId(42)),
                    x: 100,
                    y: -20,
                    width: 801,
                    height: 600,
                    maximized: false,
                },
            })
        );
    }

    #[test]
    fn null_means_no_active_window() {
        assert_eq!(parse("null", dp1).unwrap(), None);
    }

    #[test]
    fn unknown_output_leaves_the_monitor_unknown() {
        let json = r#"{"desktopFileName":"","resourceClass":"steam","caption":"Steam",
            "output":"HDMI-A-1","x":0,"y":0,"width":10,"height":10,"maximized":false}"#;
        let window = parse(json, dp1).unwrap().unwrap();
        assert_eq!(window.geometry.monitor, None);
    }

    #[test]
    fn message_without_a_field_is_an_error() {
        let json = r#"{"resourceClass":"steam","caption":"Steam",
            "output":"DP-1","x":0,"y":0,"width":10,"height":10,"maximized":false}"#;
        assert!(parse(json, dp1).is_err());
    }

    #[test]
    fn a_maximized_or_full_screen_window_is_maximized() {
        let json = r#"{"desktopFileName":"firefox","resourceClass":"firefox","caption":"",
            "output":"DP-1","x":0,"y":0,"width":3440,"height":1400,"maximized":true}"#;
        assert!(parse(json, dp1).unwrap().unwrap().geometry.maximized);
    }
}
