//! Windows 11 backend: turns key presses from a keyboard hook, the active
//! window and the list of monitors into core events, and shows the core's
//! buffer in a layered window.
//!
//! The hook has a thread of its own, everything else runs on the thread that
//! calls [`run`]. Both sleep in a message loop, without polling.
//!
//! What does not touch the system, [`files`], [`keys`], [`log_file`] and
//! [`screen`], compiles on any system, so that its tests run on Linux.

#[cfg(windows)]
mod active_window;
#[cfg(windows)]
mod aumid;
#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod config_watch;
#[cfg(windows)]
mod console;
#[cfg(windows)]
mod event_loop;
pub mod files;
#[cfg(windows)]
mod hook;
#[cfg(windows)]
mod install;
#[cfg(windows)]
mod instance;
pub mod keys;
pub mod log_file;
#[cfg(windows)]
mod monitors;
pub mod screen;
#[cfg(windows)]
mod session;
#[cfg(windows)]
mod window;

use std::path::PathBuf;

#[cfg(windows)]
pub use console::attach_console;
#[cfg(windows)]
pub use event_loop::run;
#[cfg(windows)]
pub use install::{install, quit, uninstall};

type Error = Box<dyn std::error::Error>;

/// The folder of this program inside the folders Windows gives each user.
const FOLDER: &str = "HotkeyOverlay";

/// The configuration folder: `%APPDATA%\HotkeyOverlay`.
pub fn config_dir() -> Result<PathBuf, Error> {
    Ok(folder("APPDATA")?.join(FOLDER))
}

/// Where the log is: `%LOCALAPPDATA%\HotkeyOverlay`.
pub fn log_dir() -> Result<PathBuf, Error> {
    Ok(local_app_data()?.join(FOLDER))
}

fn local_app_data() -> Result<PathBuf, Error> {
    folder("LOCALAPPDATA")
}

/// The folder Windows names in `variable`.
fn folder(variable: &str) -> Result<PathBuf, Error> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .ok_or_else(|| format!("{variable} is not set to an absolute path").into())
}

/// `what` failed: with the reason Windows gives for the last call.
#[cfg(windows)]
fn last_error(what: &str) -> Error {
    format!("{what}: {}", std::io::Error::last_os_error()).into()
}
