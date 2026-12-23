//! The arguments of `hotkey-overlay apps`, checked on the binary itself.
#![cfg(target_os = "linux")]

use std::process::{Command, Output};

/// Runs the program where it can reach neither a session bus nor a compositor,
/// so that a mistake here never touches the running Overlay.
fn hotkey_overlay(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hotkey-overlay"))
        .args(args)
        .env_clear()
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/bus")
        .output()
        .expect("the program runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn titles_go_with_apps_in_any_order_and_without_plasma_the_command_fails() {
    for args in [&["apps"][..], &["apps", "--titles"], &["--titles", "apps"]] {
        let output = hotkey_overlay(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(stderr(&output).contains("KDE Plasma"), "{args:?}");
    }
}

#[test]
fn titles_without_apps_are_a_usage_error() {
    for args in [&["--titles"][..], &["quit", "--titles"]] {
        let output = hotkey_overlay(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("--titles works only with apps"),
            "{args:?}"
        );
    }
}
