//! `hotkey-overlay check`, run as a program: its output and exit code.
#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::Command;

const GOOD: &str = "format: 1\nname: A\nmatch:\n  kde: {desktop_file: [a]}\nsections:\n  - name: S\n    shortcuts:\n      - {keys: Ctrl+A, title: All}\n";

/// The exit code, stdout and stderr of `check` with `config_home` as
/// `XDG_CONFIG_HOME` and nothing else in the environment: no graphical session.
fn check(config_home: &Path) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_hotkey-overlay"))
        .arg("check")
        .env_clear()
        .env("XDG_CONFIG_HOME", config_home)
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn without_problems_it_prints_the_number_of_files_and_succeeds() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("hotkey-overlay");
    fs::create_dir_all(folder.join("cheat-sheets")).unwrap();
    fs::write(folder.join("cheat-sheets/a.yaml"), GOOD).unwrap();
    let line = |files| format!("No problems in {}: {files}\n", folder.display());
    assert_eq!(
        check(home.path()),
        (Some(0), line("1 file checked"), String::new())
    );
    fs::write(folder.join("settings.yaml"), "format: 1\n").unwrap();
    assert_eq!(
        check(home.path()),
        (Some(0), line("2 files checked"), String::new())
    );
}

#[test]
fn each_problem_is_printed_once_and_the_exit_code_is_1() {
    let home = tempfile::tempdir().unwrap();
    let sheets = home.path().join("hotkey-overlay/cheat-sheets");
    fs::create_dir_all(&sheets).unwrap();
    fs::write(sheets.join("a.yaml"), GOOD).unwrap();
    fs::write(sheets.join("b.yaml"), GOOD).unwrap();
    fs::write(sheets.join("c.yaml"), "format: 2\nname: C\nsections: []\n").unwrap();
    assert_eq!(
        check(home.path()),
        (
            Some(1),
            "cheat-sheets/b.yaml — ignored: cheat-sheets/a.yaml is for the same app\n\
             cheat-sheets/c.yaml:1:9 — unsupported format 2, expected 1\n"
                .to_owned(),
            String::new()
        )
    );
}

#[test]
fn it_writes_nothing() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(check(home.path()).0, Some(0));
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
}
