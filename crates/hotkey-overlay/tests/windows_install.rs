//! `install`, `quit` and `uninstall` with the real program. On Linux:
//! `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target
//! x86_64-pc-windows-gnu --test windows_install -- --ignored`
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use std::{fs, thread};

struct User(tempfile::TempDir);

impl User {
    fn installed(&self) -> PathBuf {
        self.0
            .path()
            .join(r"Programs\HotkeyOverlay\hotkey-overlay.exe")
    }

    /// Runs `program` with a command that succeeds, and returns its output.
    fn run(&self, program: &Path, command: &str) -> String {
        let output = Command::new(program)
            .arg(command)
            .env("LOCALAPPDATA", self.0.path())
            .env("APPDATA", self.0.path().join("Roaming"))
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{command}: {text}{errors}");
        text
    }
}

/// What starts with Windows, if anything.
fn autostart() -> Option<String> {
    let output = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        ])
        .args(["/v", "HotkeyOverlay"])
        .output()
        .unwrap();
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Turns the start off, as Windows does when the person asks for it.
fn turn_autostart_off() {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    let status = Command::new("reg")
        .args(["add", key, "/v", "HotkeyOverlay", "/t", "REG_BINARY"])
        .args(["/d", "030000000000000000000000", "/f"])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
#[ignore = "replaces the program installed for this user"]
fn the_program_is_installed_replaced_stopped_and_removed() {
    let user = User(tempfile::tempdir().unwrap());
    let download = Path::new(env!("CARGO_BIN_EXE_hotkey-overlay"));
    let installed = user.installed();
    let config = user.0.path().join(r"Roaming\HotkeyOverlay");
    user.run(download, "quit");

    let output = user.run(download, "install");
    assert!(!output.contains("Stopped"), "{output}");
    assert!(installed.exists());
    assert!(config.join("schema/settings.schema.json").exists());
    assert!(config.join("cheat-sheets/system-windows.yaml").exists());
    let run = autostart().unwrap();
    let quoted = format!("\"{}\"", installed.display());
    assert!(run.contains(&quoted), "{run}");

    // Over the running copy, from outside and from the copy itself.
    for program in [download, &installed] {
        let output = user.run(program, "install");
        assert!(output.contains("Stopped the running"), "{output}");
    }

    assert!(user.run(download, "quit").contains("Stopped the running"));
    assert!(user.run(download, "quit").contains("is not running"));

    turn_autostart_off();
    let output = user.run(download, "install");
    assert!(output.contains("stays turned off"), "{output}");
    let output = user.run(&installed, "uninstall");
    assert!(output.contains("Stopped the running"), "{output}");
    assert!(!installed.exists());
    assert_eq!(autostart(), None);
    assert!(config.join("cheat-sheets/system-windows.yaml").exists());
    let start = Instant::now();
    while installed.parent().unwrap().exists() {
        assert!(start.elapsed() < Duration::from_secs(15), "leftovers");
        thread::sleep(Duration::from_millis(100));
    }

    // Turned off before `uninstall`: on again after a new `install`.
    let output = user.run(download, "install");
    assert!(output.contains("Set to start with Windows"), "{output}");
    user.run(download, "uninstall");
    let output = user.run(download, "uninstall");
    assert!(output.contains("was not installed"), "{output}");
    // The copies started above are gone, so the folder can be removed.
    fs::remove_dir_all(user.0.path()).unwrap();
}
