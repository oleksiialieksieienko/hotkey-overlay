//! `hotkey-overlay install`: copies this binary to `~/.local/bin`, writes its
//! `.desktop` file (the portal needs it, and it puts the program in the menu
//! and KRunner) and the same one in `~/.config/autostart`, prepares the
//! configuration folder, has KDE ask for the keys if it does not know them yet,
//! and starts the installed copy, once the running instance has stopped. Also
//! `uninstall` and `quit`: the commands that act on the installed program.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use hotkey_overlay_core::write_starter_files;

use crate::{Error, PORTAL_APP_ID, instance, portal};

/// The `.desktop` file, with `@EXEC@` in place of the command line.
const DESKTOP_TEMPLATE: &str =
    include_str!("../assets/io.github.oleksiialieksieienko.HotkeyOverlay.desktop.in");

/// Where `install` puts its files.
struct Paths {
    /// The installed binary, normally `~/.local/bin/hotkey-overlay`.
    binary: PathBuf,
    /// Normally `~/.local/share/applications/<app id>.desktop`.
    desktop_file: PathBuf,
    /// Normally `~/.config/autostart/<app id>.desktop`.
    autostart_file: PathBuf,
}

/// Installs the running binary for this user and starts the installed copy,
/// reporting each step on stdout.
pub fn install() -> Result<(), Error> {
    let paths = Paths::for_user()?;
    let config_dir = crate::config_dir()?;
    // Before stopping: if this fails, the running instance goes on.
    let written = write_starter_files(&config_dir)
        .map_err(|e| format!("Cannot prepare {}: {e}", config_dir.display()))?;
    for folder in &written {
        println!("Wrote {}", folder.display());
    }
    // The running file itself, even if the build has replaced it since.
    stop()?;
    install_files(Path::new("/proc/self/exe"), &paths)?;
    println!("Installed {}", paths.binary.display());
    println!("Wrote {}", paths.desktop_file.display());
    println!("Wrote {}", paths.autostart_file.display());
    bind_keys();
    start(&paths.binary)
}

/// Binds the keys and reports on stdout what they are, or how to bind them.
/// Needs the `.desktop` file. Without keys the program is installed all the same.
fn bind_keys() {
    println!(
        "Binding the keys. If KDE Plasma asks about them, accept or change them in its dialog"
    );
    match portal::bind_keys() {
        Ok(bindings) => println!("{}", portal::describe(&bindings)),
        Err(error) => eprintln!("Cannot bind the keys: {error}"),
    }
}

/// Stops the running instance and removes the binary and both `.desktop`
/// files, reporting each step on stdout. Settings, Cheat sheets and the key
/// bindings stay.
pub fn uninstall() -> Result<(), Error> {
    let paths = Paths::for_user()?;
    stop()?;
    let removed = uninstall_files(&paths)?;
    for file in &removed {
        println!("Removed {}", file.display());
    }
    if removed.is_empty() {
        println!("Hotkey Overlay was not installed");
    }
    Ok(())
}

/// Asks the running instance to quit and reports on stdout whether one ran.
pub fn quit() -> Result<(), Error> {
    if !stop()? {
        println!("Hotkey Overlay is not running");
    }
    Ok(())
}

/// [`instance::stop`], reporting on stdout when it stopped one.
fn stop() -> Result<bool, Error> {
    let stopped = instance::stop()
        .map_err(|e| -> Error { format!("Cannot stop Hotkey Overlay: {e}").into() })?;
    if stopped {
        println!("Stopped the running Hotkey Overlay");
    }
    Ok(stopped)
}

impl Paths {
    /// `~/.local/bin`, `$XDG_DATA_HOME/applications` and `$XDG_CONFIG_HOME/autostart`.
    fn for_user() -> Result<Self, Error> {
        let home = std::env::var_os("HOME")
            .filter(|h| Path::new(h).is_absolute())
            .ok_or("HOME is not set to an absolute path")?;
        let home = PathBuf::from(home);
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|d| d.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"));
        Ok(Self {
            binary: home.join(".local/bin/hotkey-overlay"),
            desktop_file: data_home.join(format!("applications/{PORTAL_APP_ID}.desktop")),
            autostart_file: crate::config_home()?
                .join(format!("autostart/{PORTAL_APP_ID}.desktop")),
        })
    }
}

/// Starts `binary` as a transient user service, the way Plasma starts a program
/// from the menu, so that it outlives the terminal and logs to the journal.
fn start(binary: &Path) -> Result<(), Error> {
    let instance = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|t| t.as_millis())
        .unwrap_or_default();
    let unit = format!("app-{PORTAL_APP_ID}@{instance}.service");
    let status = Command::new("systemd-run")
        .args([
            "--user",
            "--quiet",
            "--collect",
            "--description=Hotkey Overlay",
        ])
        .arg(format!("--unit={unit}"))
        .arg(binary)
        .status()
        .map_err(|e| format!("Cannot run systemd-run to start {}: {e}", binary.display()))?;
    if !status.success() {
        return Err(format!(
            "systemd-run could not start {} ({status})",
            binary.display()
        )
        .into());
    }
    println!("Started {unit}");
    println!("Log: journalctl --user --unit '{unit}'");
    Ok(())
}

/// Puts `source` at `paths.binary` and writes the `.desktop` files that start
/// it: one for the menu and the portal, one for autostart, which keeps
/// autostart off if it was turned off.
fn install_files(source: &Path, paths: &Paths) -> Result<(), Error> {
    // Copying to a new file also covers installing from `paths.binary` itself.
    replace_file(&paths.binary, |temp| {
        fs::copy(source, temp)?;
        fs::set_permissions(temp, fs::Permissions::from_mode(0o755))
    })
    .map_err(|e| {
        format!(
            "Cannot copy {} to {}: {e}",
            source.display(),
            paths.binary.display()
        )
    })?;
    let entry = desktop_entry(&paths.binary);
    // Turned off in System Settings → Autostart: stays off.
    let autostart_entry = match fs::read_to_string(&paths.autostart_file) {
        Ok(old) if is_hidden(&old) => format!("{entry}Hidden=true\n"),
        _ => entry.clone(),
    };
    for (file, entry) in [
        (&paths.desktop_file, &entry),
        (&paths.autostart_file, &autostart_entry),
    ] {
        replace_file(file, |temp| fs::write(temp, entry))
            .map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
    }
    Ok(())
}

/// Whether a `.desktop` file has `Hidden=true` in its `[Desktop Entry]` group:
/// for autostart, the entry is turned off.
fn is_hidden(desktop_file: &str) -> bool {
    let mut in_entry = false;
    desktop_file.lines().map(str::trim).any(|line| {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            return false;
        }
        in_entry
            && line
                .split_once('=')
                .is_some_and(|(key, value)| key.trim() == "Hidden" && value.trim() == "true")
    })
}

/// Removes what [`install_files`] put in place and returns the files that
/// were there; files already gone are no error.
fn uninstall_files(paths: &Paths) -> Result<Vec<PathBuf>, Error> {
    let mut removed = Vec::new();
    for file in [&paths.binary, &paths.desktop_file, &paths.autostart_file] {
        match fs::remove_file(file) {
            Ok(()) => removed.push(file.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Cannot remove {}: {e}", file.display()).into()),
        }
    }
    Ok(removed)
}

/// The `.desktop` file that starts `binary`.
fn desktop_entry(binary: &Path) -> String {
    DESKTOP_TEMPLATE.replace("@EXEC@", &exec_value(&binary.display().to_string()))
}

/// `path` as the value of the `Exec` key, by the Desktop Entry spec: quoted if
/// it has a reserved character, with `%` doubled, then escaped as a string value.
fn exec_value(path: &str) -> String {
    const RESERVED: &[char] = &[
        ' ', '\t', '\n', '"', '\'', '\\', '>', '<', '~', '|', '&', ';', '$', '*', '?', '#', '(',
        ')', '`',
    ];
    let argument = if path.contains(RESERVED) {
        let mut quoted = String::from('"');
        for c in path.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                quoted.push('\\');
            }
            quoted.push(c);
        }
        quoted.push('"');
        quoted
    } else {
        path.to_owned()
    };
    argument.replace('%', "%%").replace('\\', r"\\")
}

/// Writes `target` through a temporary file next to it and renames it into
/// place: a running binary cannot be overwritten (`ETXTBSY`), but it can be
/// replaced, and a reader never sees half a file.
fn replace_file(
    target: &Path,
    write: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let dir = target.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut name = std::ffi::OsString::from(".");
    name.push(target.file_name().unwrap_or_default());
    name.push(format!(".tmp-{}", std::process::id()));
    let temp = dir.join(name);
    let result = write(&temp).and_then(|()| fs::rename(&temp, target));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh empty directory, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("hotkey-overlay-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn paths_in(home: &Path) -> Paths {
        Paths {
            binary: home.join(".local/bin/hotkey-overlay"),
            desktop_file: home.join(format!(".local/share/applications/{PORTAL_APP_ID}.desktop")),
            autostart_file: home.join(format!(".config/autostart/{PORTAL_APP_ID}.desktop")),
        }
    }

    #[test]
    fn installs_an_executable_copy_and_a_desktop_file_that_starts_it() {
        let home = TempDir::new("fresh");
        let source = home.0.join("build/hotkey-overlay");
        std::fs::create_dir_all(source.parent().unwrap()).unwrap();
        std::fs::write(&source, b"binary v1").unwrap();
        let paths = paths_in(&home.0);

        install_files(&source, &paths).unwrap();

        assert_eq!(std::fs::read(&paths.binary).unwrap(), b"binary v1");
        let mode = std::fs::metadata(&paths.binary)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "not executable: {mode:o}");
        let entry = std::fs::read_to_string(&paths.desktop_file).unwrap();
        let exec = format!("Exec={}\n", paths.binary.display());
        assert!(entry.starts_with("[Desktop Entry]\n"), "{entry}");
        assert!(entry.contains(&exec), "{entry}");
        assert!(entry.contains("Name=Hotkey Overlay\n"), "{entry}");
        let autostart = std::fs::read_to_string(&paths.autostart_file).unwrap();
        assert!(autostart.starts_with("[Desktop Entry]\n"), "{autostart}");
        assert!(autostart.contains(&exec), "{autostart}");
    }

    #[test]
    fn reinstalling_keeps_autostart_turned_off() {
        let home = TempDir::new("autostart-off");
        let source = home.0.join("hotkey-overlay");
        std::fs::write(&source, b"binary").unwrap();
        let paths = paths_in(&home.0);
        install_files(&source, &paths).unwrap();
        // What System Settings → Autostart leaves when the entry is turned off.
        let off = std::fs::read_to_string(&paths.autostart_file).unwrap() + "Hidden=true\n";
        std::fs::write(&paths.autostart_file, off).unwrap();

        install_files(&source, &paths).unwrap();

        let autostart = std::fs::read_to_string(&paths.autostart_file).unwrap();
        assert!(autostart.contains("\nHidden=true\n"), "{autostart}");
        let exec = format!("Exec={}\n", paths.binary.display());
        assert!(autostart.contains(&exec), "{autostart}");
        let menu = std::fs::read_to_string(&paths.desktop_file).unwrap();
        assert!(!menu.contains("Hidden"), "{menu}");
    }

    #[test]
    fn reinstalling_replaces_the_binary_while_it_runs() {
        let home = TempDir::new("running");
        let paths = paths_in(&home.0);
        std::fs::create_dir_all(paths.binary.parent().unwrap()).unwrap();
        std::fs::copy("/usr/bin/sleep", &paths.binary).unwrap();
        // A fork in another test thread can briefly inherit the descriptor the
        // copy wrote through, and exec fails with ETXTBSY until it closes.
        let mut running = (0..50)
            .find_map(
                |_| match std::process::Command::new(&paths.binary).arg("30").spawn() {
                    Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        None
                    }
                    other => Some(other.unwrap()),
                },
            )
            .expect("the copy stays busy");
        let source = home.0.join("hotkey-overlay-v2");
        std::fs::write(&source, b"binary v2").unwrap();

        let result = install_files(&source, &paths);
        running.kill().unwrap();
        running.wait().unwrap();

        result.unwrap();
        assert_eq!(std::fs::read(&paths.binary).unwrap(), b"binary v2");
    }

    #[test]
    fn installing_from_the_installed_binary_keeps_it() {
        let home = TempDir::new("self");
        let paths = paths_in(&home.0);
        std::fs::create_dir_all(paths.binary.parent().unwrap()).unwrap();
        std::fs::write(&paths.binary, b"binary v1").unwrap();

        install_files(&paths.binary, &paths).unwrap();

        assert_eq!(std::fs::read(&paths.binary).unwrap(), b"binary v1");
        let leftovers: Vec<_> = std::fs::read_dir(paths.binary.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(leftovers, ["hotkey-overlay"]);
    }

    #[test]
    fn uninstalling_removes_the_binary_and_both_desktop_files_only() {
        let home = TempDir::new("uninstall");
        let source = home.0.join("hotkey-overlay");
        std::fs::write(&source, b"binary").unwrap();
        let paths = paths_in(&home.0);
        install_files(&source, &paths).unwrap();
        let settings = home.0.join(".config/hotkey-overlay/settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, b"{}").unwrap();

        let removed = uninstall_files(&paths).unwrap();

        assert_eq!(
            removed,
            [
                paths.binary.clone(),
                paths.desktop_file.clone(),
                paths.autostart_file.clone()
            ]
        );
        assert!(!paths.binary.exists());
        assert!(!paths.desktop_file.exists());
        assert!(!paths.autostart_file.exists());
        assert!(settings.exists());
    }

    #[test]
    fn uninstalling_skips_files_already_gone() {
        let home = TempDir::new("uninstall-twice");
        let paths = paths_in(&home.0);

        let removed = uninstall_files(&paths).unwrap();

        assert!(removed.is_empty());
    }

    fn exec_line(binary: &str) -> String {
        desktop_entry(Path::new(binary))
            .lines()
            .find(|l| l.starts_with("Exec="))
            .unwrap()
            .to_owned()
    }

    #[test]
    fn exec_line_keeps_a_plain_path_as_it_is() {
        assert_eq!(
            exec_line("/home/me/.local/bin/hotkey-overlay"),
            "Exec=/home/me/.local/bin/hotkey-overlay"
        );
    }

    #[test]
    fn exec_line_quotes_a_path_with_reserved_characters() {
        // Desktop Entry spec, "The Exec key": quote, backslash-escape `"`, `` ` ``,
        // `$` and `\` inside the quotes, then escape `\` again as a string value.
        assert_eq!(
            exec_line(r#"/home/a b/it's $x "y" \z/hotkey-overlay"#),
            r#"Exec="/home/a b/it's \\$x \\"y\\" \\\\z/hotkey-overlay""#
        );
    }

    #[test]
    fn exec_line_doubles_a_percent_sign() {
        assert_eq!(
            exec_line("/home/100%/hotkey-overlay"),
            "Exec=/home/100%%/hotkey-overlay"
        );
    }
}
