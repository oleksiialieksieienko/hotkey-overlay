//! The commands that act on the installed program: `install` copies this program
//! to `%LOCALAPPDATA%\Programs\HotkeyOverlay`, has it start with the session,
//! prepares the configuration folder and starts the copy, once the running
//! instance has stopped. Also `uninstall` and `quit`.

use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use hotkey_overlay_core::write_starter_files;
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows_sys::Win32::System::Console::{
    GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::files::{self, Removal};
use crate::instance::{self, Instance};
use crate::log_file::LOG;
use crate::{Error, FOLDER, autostart, local_app_data};

/// Installs the running program for this user and starts the installed copy,
/// reporting each step on stdout.
pub fn install() -> Result<(), Error> {
    let binary = installed_binary()?;
    let source = std::env::current_exe()?;
    let config_dir = crate::config_dir()?;
    // Before stopping: if this fails, the running instance goes on.
    let written = write_starter_files(&config_dir)
        .map_err(|e| format!("Cannot prepare {}: {e}", config_dir.display()))?;
    for folder in &written {
        println!("Wrote {}", folder.display());
    }
    // Held until the file is in place: no other instance starts from it.
    let instance = stop()?;
    let marked = files::install(&source, &binary).map_err(|e| {
        format!(
            "Cannot copy {} to {}: {e}",
            source.display(),
            binary.display()
        )
    })?;
    println!("Installed {}", binary.display());
    if marked {
        println!(
            "Removed the \"from the internet\" mark (Zone.Identifier) from the installed copy"
        );
    }
    autostart::enable(&binary).map_err(|e| format!("Cannot set the start with Windows: {e}"))?;
    if autostart::is_turned_off() {
        println!("The start with Windows stays turned off, as set in Settings > Apps > Startup");
    } else {
        println!("Set to start with Windows");
    }
    drop(instance);
    start(&binary)
}

/// Stops the running instance and removes the program and its start with
/// Windows, reporting each step on stdout. Settings and Cheat sheets stay.
pub fn uninstall() -> Result<(), Error> {
    let binary = installed_binary()?;
    let running = std::env::current_exe()?;
    let _instance = stop()?;
    let disabled =
        autostart::disable().map_err(|e| format!("Cannot remove the start with Windows: {e}"))?;
    if disabled {
        println!("Removed the start with Windows");
    }
    let removal = files::uninstall(&binary, &running)
        .map_err(|e| format!("Cannot remove {}: {e}", binary.display()))?;
    if let Removal::SetAside(file) = &removal {
        delete_after_exit(file).map_err(|e| format!("Delete {} yourself: {e}", file.display()))?;
    }
    if removal != Removal::Missing {
        println!("Removed {}", binary.display());
    } else if !disabled {
        println!("Hotkey Overlay was not installed");
    }
    Ok(())
}

/// Asks the running instance to quit and reports on stdout whether one ran.
pub fn quit() -> Result<(), Error> {
    if !stop()?.replaced {
        println!("Hotkey Overlay is not running");
    }
    Ok(())
}

/// [`instance::take_over`], reporting on stdout when it stopped one.
fn stop() -> Result<Instance, Error> {
    let instance = instance::take_over().map_err(|e| format!("Cannot stop Hotkey Overlay: {e}"))?;
    if instance.replaced {
        println!("Stopped the running Hotkey Overlay");
    }
    Ok(instance)
}

fn installed_binary() -> Result<PathBuf, Error> {
    let programs = local_app_data()?.join("Programs");
    Ok(programs.join(FOLDER).join("hotkey-overlay.exe"))
}

/// A command that runs `program` without the input and output of this one.
fn background(program: &Path) -> Command {
    // Windows would pass them on all the same, and whoever reads the output of
    // this program through a pipe would wait for the other one to end.
    for handle in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        unsafe { SetHandleInformation(GetStdHandle(handle), HANDLE_FLAG_INHERIT, 0) };
    }
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// Starts `binary` on its own, so that it outlives the terminal.
fn start(binary: &Path) -> Result<(), Error> {
    let mut command = background(binary);
    // Nor does it keep the folder of the terminal in use.
    if let Some(folder) = binary.parent() {
        command.current_dir(folder);
    }
    command
        .spawn()
        .map_err(|e| format!("Cannot start {}: {e}", binary.display()))?;
    println!("Started Hotkey Overlay");
    println!("Log: {}", crate::log_dir()?.join(LOG).display());
    Ok(())
}

/// Leaves a hidden `cmd` behind that deletes `file`, this program, once it has
/// exited, and then its folder if that is empty. It gives up after about 20 s.
fn delete_after_exit(file: &Path) -> io::Result<()> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let system = std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    let system = Path::new(&system).join("System32");
    // Both names are the program's own, safe for `cmd`; the rest of the path may
    // not be, so `cmd` starts in the folder above.
    let file = format!(r"{FOLDER}\{}", name.display());
    let script = format!(
        r#"/d /c "(for /l %i in (1,1,20) do @if exist {file} (del /f /q {file} & if exist {file} "%SystemRoot%\System32\ping.exe" -n 2 127.0.0.1)) & rmdir {FOLDER}""#
    );
    background(&system.join("cmd.exe"))
        .raw_arg(script)
        .current_dir(folder.parent().unwrap_or(folder))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    Ok(())
}
