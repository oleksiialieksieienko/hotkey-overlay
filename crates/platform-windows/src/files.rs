//! The program's own file: how `install` puts it in place and `uninstall`
//! removes it. Windows lets nobody overwrite or delete the file of a running
//! program, but lets anybody rename it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io, process, thread};

/// How long to go on trying to replace or remove the file: right after the
/// program quits, Windows or an antivirus may still hold it.
const RETRY_WAIT: Duration = Duration::from_secs(3);

/// What became of the installed file.
#[derive(Debug, PartialEq)]
pub enum Removal {
    /// There was none.
    Missing,
    Removed,
    /// It is the running program: it now has this name, in the same folder, and
    /// can be deleted once the program exits.
    SetAside(PathBuf),
}

/// Copies `source`, the running program, to `target` and removes the "from the
/// internet" mark from the copy; tells whether it had one. With the mark,
/// Windows would ask for a confirmation at every start.
pub fn install(source: &Path, target: &Path) -> io::Result<bool> {
    if is_same(source, target) {
        return remove_mark(target);
    }
    fs::create_dir_all(target.parent().unwrap_or(Path::new(".")))?;
    let temp = beside(target, "tmp");
    let result = fs::copy(source, &temp).and_then(|_| {
        let marked = remove_mark(&temp)?;
        retry(|| fs::rename(&temp, target))?;
        Ok(marked)
    });
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Removes `target`, and its folder if nothing else is there. `running` is the
/// file of this program.
pub fn uninstall(target: &Path, running: &Path) -> io::Result<Removal> {
    if is_same(running, target) {
        let aside = beside(target, "removed");
        retry(|| fs::rename(target, &aside))?;
        return Ok(Removal::SetAside(aside));
    }
    match retry(|| fs::remove_file(target)) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Removal::Missing),
        Err(e) => return Err(e),
    }
    if let Some(folder) = target.parent() {
        // Fails if the person keeps something there.
        let _ = fs::remove_dir(folder);
    }
    Ok(Removal::Removed)
}

/// Whether both paths lead to one existing file.
fn is_same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// A name for a file of this process next to `target`.
fn beside(target: &Path, purpose: &str) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{purpose}-{}", process::id()));
    target.with_file_name(name)
}

/// Removes the alternate stream where Windows notes that `file` came from the
/// internet, as `Unblock-File` does; tells whether there was one.
fn remove_mark(file: &Path) -> io::Result<bool> {
    let mut stream = OsString::from(file);
    stream.push(":Zone.Identifier");
    match fs::remove_file(stream) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Repeats `action` for up to [`RETRY_WAIT`] until it succeeds or the file is missing.
fn retry(action: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match action() {
            Err(e) if e.kind() != io::ErrorKind::NotFound && start.elapsed() < RETRY_WAIT => {
                thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A downloaded program and the place to install it.
    fn downloaded(home: &Path) -> (PathBuf, PathBuf) {
        let source = home.join("download.exe");
        fs::write(&source, "v1").unwrap();
        (
            source,
            home.join("Programs/HotkeyOverlay/hotkey-overlay.exe"),
        )
    }

    fn count(dir: &Path) -> usize {
        fs::read_dir(dir).unwrap().count()
    }

    #[test]
    fn installing_copies_the_program_and_again_replaces_it() {
        let home = tempfile::tempdir().unwrap();
        let (source, target) = downloaded(home.path());
        for version in ["v1", "v2"] {
            fs::write(&source, version).unwrap();
            assert!(!install(&source, &target).unwrap());
            assert_eq!(fs::read_to_string(&target).unwrap(), version);
            assert_eq!(count(target.parent().unwrap()), 1);
        }
        assert!(source.exists());
    }

    #[test]
    fn the_installed_program_can_install_itself() {
        let home = tempfile::tempdir().unwrap();
        let (source, target) = downloaded(home.path());
        install(&source, &target).unwrap();
        install(&target, &target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "v1");
    }

    #[test]
    fn a_failed_install_leaves_nothing_behind() {
        let home = tempfile::tempdir().unwrap();
        let (source, target) = downloaded(home.path());
        fs::remove_file(&source).unwrap();
        assert!(install(&source, &target).is_err());
        assert_eq!(count(target.parent().unwrap()), 0);
    }

    #[test]
    fn uninstalling_removes_the_program_and_its_folder() {
        let home = tempfile::tempdir().unwrap();
        let (source, target) = downloaded(home.path());
        install(&source, &target).unwrap();
        assert_eq!(uninstall(&target, &source).unwrap(), Removal::Removed);
        assert!(!target.parent().unwrap().exists());
        assert_eq!(uninstall(&target, &source).unwrap(), Removal::Missing);
    }

    #[test]
    fn uninstalling_keeps_other_files_in_the_folder() {
        let home = tempfile::tempdir().unwrap();
        let (source, target) = downloaded(home.path());
        install(&source, &target).unwrap();
        let other = target.with_file_name("mine.txt");
        fs::write(&other, "").unwrap();
        assert_eq!(uninstall(&target, &source).unwrap(), Removal::Removed);
        assert!(other.exists());
    }

    #[test]
    fn the_installed_program_sets_itself_aside() {
        let home = tempfile::tempdir().unwrap();
        let (source, target) = downloaded(home.path());
        install(&source, &target).unwrap();
        let Removal::SetAside(aside) = uninstall(&target, &target).unwrap() else {
            panic!("not set aside");
        };
        assert!(!target.exists());
        assert_eq!(aside.parent(), target.parent());
        assert_eq!(fs::read_to_string(aside).unwrap(), "v1");
    }
}
