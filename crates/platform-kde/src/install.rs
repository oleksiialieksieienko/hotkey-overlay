//! `hotkey-overlay install`: copies this binary to `~/.local/bin`, writes its
//! `.desktop` file (the portal needs it, and it puts the program in the menu
//! and KRunner) and starts the installed copy.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{Error, PORTAL_APP_ID};

/// The `.desktop` file, with `@EXEC@` in place of the command line.
const DESKTOP_TEMPLATE: &str =
    include_str!("../assets/io.github.oleksiialieksieienko.HotkeyOverlay.desktop.in");

/// Where `install` puts its files.
struct Paths {
    /// The installed binary, normally `~/.local/bin/hotkey-overlay`.
    binary: PathBuf,
    /// Normally `~/.local/share/applications/<app id>.desktop`.
    desktop_file: PathBuf,
}

/// Installs the running binary for this user and starts the installed copy,
/// reporting each step on stdout.
pub fn install() -> Result<(), Error> {
    let paths = Paths::for_user()?;
    // The running file itself, even if the build has replaced it since.
    install_files(Path::new("/proc/self/exe"), &paths)?;
    println!("Installed {}", paths.binary.display());
    println!("Wrote {}", paths.desktop_file.display());
    start(&paths.binary)
}

impl Paths {
    /// `~/.local/bin` and `$XDG_DATA_HOME/applications`.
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

/// Puts `source` at `paths.binary` and writes the `.desktop` file that starts it.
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
    replace_file(&paths.desktop_file, |temp| fs::write(temp, &entry))
        .map_err(|e| format!("Cannot write {}: {e}", paths.desktop_file.display()))?;
    Ok(())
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
    }

    #[test]
    fn reinstalling_replaces_the_binary_while_it_runs() {
        let home = TempDir::new("running");
        let paths = paths_in(&home.0);
        std::fs::create_dir_all(paths.binary.parent().unwrap()).unwrap();
        std::fs::copy("/usr/bin/sleep", &paths.binary).unwrap();
        let mut running = std::process::Command::new(&paths.binary)
            .arg("30")
            .spawn()
            .unwrap();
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
