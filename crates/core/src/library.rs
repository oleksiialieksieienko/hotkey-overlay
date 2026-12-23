//! The Cheat sheets read from the configuration folder, and the problems found there.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ActiveWindow;
use crate::cheat_sheet::{self, CheatSheet, Fit, System};

/// The folder of Cheat sheets inside the configuration folder.
pub const CHEAT_SHEETS: &str = "cheat-sheets";

/// A file that could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    /// Relative to the configuration folder, with `/` as the separator.
    pub path: String,
    /// 1-based line and column, when known.
    pub location: Option<(usize, usize)>,
    pub message: String,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)?;
        if let Some((line, column)) = self.location {
            write!(f, ":{line}:{column}")?;
        }
        write!(f, " — {}", self.message)
    }
}

/// A valid Cheat sheet and its path relative to the configuration folder.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    /// Relative to the configuration folder, with `/` as the separator.
    path: String,
    sheet: CheatSheet,
}

/// The valid Cheat sheets of the configuration folder and the problems with
/// the other files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    /// How many Cheat sheet files were read, the invalid ones included.
    files: usize,
    /// App Cheat sheets, ordered by path relative to `cheat-sheets/`, ignoring case.
    apps: Vec<Entry>,
    /// The System cheat sheet of each operating system that has one.
    systems: Vec<Entry>,
    /// Ordered by path, ignoring case.
    errors: Vec<LoadError>,
}

/// The last valid version of each Cheat sheet file read in this run, by path
/// relative to the configuration folder.
#[derive(Debug, Default)]
pub(crate) struct LastValid(HashMap<String, CheatSheet>);

/// The Cheat sheet for a window, and the other Cheat sheets that fit it just as well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<'a> {
    /// The Cheat sheet to show, if any fits.
    pub sheet: Option<&'a CheatSheet>,
    /// One problem for each Cheat sheet ignored in favour of `sheet`.
    pub conflicts: Vec<LoadError>,
}

impl Library {
    /// Reads every `*.yaml` under `cheat-sheets/` in `config_dir`, subfolders
    /// included, except folders whose name starts with a dot. A missing folder
    /// is not an error. Invalid files are skipped and logged.
    pub fn load(config_dir: &Path) -> Self {
        Self::load_remembering(config_dir, &mut LastValid::default())
    }

    /// Like [`Library::load`], but an invalid file is replaced by its version
    /// in `last_valid`, if there is one; `last_valid` is then updated: it keeps
    /// the files read now that are valid, and forgets those that are gone.
    pub(crate) fn load_remembering(config_dir: &Path, last_valid: &mut LastValid) -> Self {
        let mut files = Vec::new();
        let mut errors = Vec::new();
        let root = config_dir.join(CHEAT_SHEETS);
        match fs::metadata(&root) {
            Ok(_) => find_yaml(
                &root,
                CHEAT_SHEETS,
                &mut HashSet::new(),
                &mut files,
                &mut errors,
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => errors.push(io_error(CHEAT_SHEETS.to_owned(), e)),
        }
        for error in &errors {
            log::warn!("{error}");
        }
        let texts = files.into_iter().filter_map(|(path, file)| {
            match read_text(&file, &path) {
                Ok(Some(text)) => Some((path, Ok(text))),
                // Gone between listing the folder and reading it.
                Ok(None) => None,
                Err(e) => Some((path, Err(e))),
            }
        });
        let mut library = Self::build(texts, last_valid);
        library.errors.extend(errors);
        library.errors.sort_by_cached_key(|e| e.path.to_lowercase());
        library
    }

    /// Builds the library from the texts of Cheat sheet files, each with its path
    /// relative to the configuration folder. Of two System cheat sheets for one
    /// operating system, the first by path is used and the other is a problem.
    #[cfg(test)]
    pub(crate) fn parse(files: impl IntoIterator<Item = (String, String)>) -> Self {
        Self::build(
            files.into_iter().map(|(path, text)| (path, Ok(text))),
            &mut LastValid::default(),
        )
    }

    /// Builds the library from the texts of Cheat sheet files, or the problems
    /// reading them, each with its path relative to the configuration folder;
    /// see [`Library::load_remembering`] for `last_valid`.
    fn build(
        files: impl IntoIterator<Item = (String, Result<String, LoadError>)>,
        last_valid: &mut LastValid,
    ) -> Self {
        let mut files: Vec<_> = files.into_iter().collect();
        files.sort_by_cached_key(|(path, _)| path.to_lowercase());
        last_valid
            .0
            .retain(|path, _| files.iter().any(|(p, _)| p == path));
        let mut library = Self {
            files: files.len(),
            ..Self::default()
        };
        for (path, text) in files {
            let parsed = text.inspect_err(|e| log::warn!("{e}")).and_then(|text| {
                cheat_sheet::parse(&text).map_err(|e| {
                    log::warn!("{path}: {}", e.detail);
                    LoadError {
                        path: path.clone(),
                        location: e.location,
                        message: e.message,
                    }
                })
            });
            let sheet = match parsed {
                Ok(sheet) => {
                    log::debug!("Loaded {path}");
                    last_valid.0.insert(path.clone(), sheet.clone());
                    sheet
                }
                Err(error) => {
                    library.errors.push(error);
                    match last_valid.0.get(&path) {
                        Some(sheet) => {
                            log::warn!("Using the last valid version of {path}");
                            sheet.clone()
                        }
                        None => {
                            log::warn!("Skipping {path}");
                            continue;
                        }
                    }
                }
            };
            let Some(system) = sheet.system() else {
                library.apps.push(Entry { path, sheet });
                continue;
            };
            match library
                .systems
                .iter()
                .find(|e| e.sheet.system() == Some(system))
            {
                Some(used) => {
                    let error = LoadError {
                        path,
                        location: None,
                        message: format!(
                            "ignored: {} is the system cheat sheet for {system}",
                            used.path
                        ),
                    };
                    log::warn!("{error}");
                    library.errors.push(error);
                }
                None => library.systems.push(Entry { path, sheet }),
            }
        }
        library
    }

    /// The Cheat sheet for the active window: of those that fit, the ones with
    /// `title` win over the others, and among them the first by path wins. The
    /// others that fit just as well are conflicts.
    pub fn find(&self, window: &ActiveWindow) -> Found<'_> {
        let fits: Vec<(Fit, &Entry)> = self
            .apps
            .iter()
            .filter_map(|entry| Some((entry.sheet.fit(window)?, entry)))
            .collect();
        let Some(best) = fits.iter().map(|(fit, _)| *fit).max() else {
            return Found {
                sheet: None,
                conflicts: Vec::new(),
            };
        };
        let mut winners = fits.iter().filter(|(fit, _)| *fit == best).map(|(_, e)| e);
        let used = winners.next().expect("the best fit is one of the fits");
        Found {
            sheet: Some(&used.sheet),
            conflicts: winners.map(|entry| conflict(entry, used)).collect(),
        }
    }

    /// The conflicts that need no active window to be seen, on every operating
    /// system: one problem for each App Cheat sheet that ties with an earlier one.
    pub(crate) fn conflicts(&self) -> impl Iterator<Item = LoadError> {
        self.apps.iter().enumerate().filter_map(|(i, entry)| {
            let used = self.apps[..i]
                .iter()
                .find(|used| used.sheet.ties_with(&entry.sheet))?;
            Some(conflict(entry, used))
        })
    }

    /// The System cheat sheet of `system`, if there is a valid one.
    pub fn system(&self, system: System) -> Option<&CheatSheet> {
        self.systems
            .iter()
            .find(|entry| entry.sheet.system() == Some(system))
            .map(|entry| &entry.sheet)
    }

    /// The App Cheat sheets, ordered by path relative to `cheat-sheets/`, ignoring case.
    pub fn apps(&self) -> impl Iterator<Item = &CheatSheet> {
        self.apps.iter().map(|entry| &entry.sheet)
    }

    /// How many Cheat sheet files were read, the invalid ones included.
    pub(crate) fn files(&self) -> usize {
        self.files
    }

    /// The problems with the files, ordered by path.
    pub fn errors(&self) -> &[LoadError] {
        &self.errors
    }
}

/// The problem with `ignored`, which fits an App just as well as `used`.
fn conflict(ignored: &Entry, used: &Entry) -> LoadError {
    LoadError {
        path: ignored.path.clone(),
        location: None,
        message: format!("ignored: {} is for the same app", used.path),
    }
}

/// The line the Overlay shows at the top while there are problems: the first
/// problem and how many others there are.
pub fn error_line<E: fmt::Display>(errors: impl IntoIterator<Item = E>) -> Option<String> {
    let mut errors = errors.into_iter();
    let first = errors.next()?;
    Some(match errors.count() {
        0 => first.to_string(),
        1 => format!("{first} (+1 more error)"),
        more => format!("{first} (+{more} more errors)"),
    })
}

/// Collects the `*.yaml` files under `dir`, whose path relative to the
/// configuration folder is `relative`. Symbolic links are followed, each folder once.
fn find_yaml(
    dir: &Path,
    relative: &str,
    visited: &mut HashSet<PathBuf>,
    files: &mut Vec<(String, PathBuf)>,
    errors: &mut Vec<LoadError>,
) {
    if let Ok(real) = fs::canonicalize(dir)
        && !visited.insert(real)
    {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return errors.push(io_error(relative.to_owned(), e)),
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                errors.push(io_error(relative.to_owned(), e));
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let child = format!("{relative}/{name}");
        // `fs::metadata` follows symbolic links, so linked folders are read too.
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            if !name.starts_with('.') {
                find_yaml(&path, &child, visited, files, errors);
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("yaml"))
        {
            files.push((child, path));
        }
    }
}

/// Reads the text of `file`, whose path relative to the configuration folder
/// is `path`; `None` when there is no such file.
pub(crate) fn read_text(file: &Path, path: &str) -> Result<Option<String>, LoadError> {
    match fs::read(file).map(String::from_utf8) {
        Ok(Ok(text)) => Ok(Some(text)),
        Ok(Err(_)) => Err(LoadError {
            path: path.to_owned(),
            location: None,
            message: "not UTF-8 text".to_owned(),
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io_error(path.to_owned(), e)),
    }
}

fn io_error(path: String, error: io::Error) -> LoadError {
    LoadError {
        path,
        location: None,
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    fn sheet(name: &str) -> String {
        format!(
            "format: 1\nname: {name}\nmatch:\n  kde:\n    desktop_file: [{name}]\nsections:\n  - name: S\n    shortcuts:\n      - {{keys: Ctrl+A, title: All}}\n"
        )
    }

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn names(library: &Library) -> Vec<&str> {
        library.apps().map(|s| s.name.0.as_str()).collect()
    }

    fn parsed(files: &[(&str, &str)]) -> Library {
        Library::parse(
            files
                .iter()
                .map(|(path, text)| (format!("cheat-sheets/{path}"), text.to_string())),
        )
    }

    fn app(name: &str, kde: &str) -> String {
        format!(
            "format: 1\nname: {name}\nmatch:\n  kde:\n{kde}\nsections:\n  - name: S\n    shortcuts:\n      - {{keys: Ctrl+A, title: All}}\n"
        )
    }

    fn system(name: &str, system: &str) -> String {
        format!(
            "format: 1\nname: {name}\nsystem: {system}\nsections:\n  - name: S\n    shortcuts:\n      - {{keys: Meta, title: Menu}}\n"
        )
    }

    fn firefox(title: &str) -> ActiveWindow {
        ActiveWindow {
            keys: crate::AppKeys::Kde {
                desktop_file: "firefox".into(),
                resource_class: "firefox".into(),
            },
            title: title.into(),
            geometry: crate::WindowGeometry {
                monitor: None,
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                maximized: false,
            },
        }
    }

    fn found<'a>(library: &'a Library, window: &ActiveWindow) -> (Option<&'a str>, Vec<String>) {
        let found = library.find(window);
        (
            found.sheet.map(|s| s.name.0.as_str()),
            found.conflicts.iter().map(|e| e.to_string()).collect(),
        )
    }

    #[test]
    fn a_cheat_sheet_with_title_wins_over_one_without() {
        let library = parsed(&[
            (
                "a-firefox.yaml",
                &app("Firefox", "    desktop_file: [firefox]"),
            ),
            (
                "z-gmail.yaml",
                &app(
                    "Gmail",
                    "    desktop_file: [firefox]\n    title: [\" - Gmail\"]",
                ),
            ),
        ]);
        assert_eq!(
            found(&library, &firefox("Inbox - Gmail")),
            (Some("Gmail"), vec![])
        );
        assert_eq!(found(&library, &firefox("News")), (Some("Firefox"), vec![]));
    }

    #[test]
    fn among_equally_specific_the_first_path_wins_and_the_rest_conflict() {
        let library = parsed(&[
            ("b.yaml", &app("B", "    resource_class: [Firefox]")),
            ("apps/A.yaml", &app("A", "    desktop_file: [firefox]")),
            ("c.yaml", &app("C", "    desktop_file: [chromium]")),
        ]);
        assert_eq!(
            found(&library, &firefox("x")),
            (
                Some("A"),
                vec![
                    "cheat-sheets/b.yaml — ignored: cheat-sheets/apps/A.yaml is for the same app"
                        .to_owned()
                ]
            )
        );
    }

    #[test]
    fn less_specific_cheat_sheets_lose_without_a_conflict() {
        let library = parsed(&[
            ("a.yaml", &app("A", "    desktop_file: [firefox]")),
            ("b.yaml", &app("B", "    desktop_file: [firefox]")),
            (
                "c.yaml",
                &app("C", "    desktop_file: [firefox]\n    title: [mail]"),
            ),
        ]);
        assert_eq!(found(&library, &firefox("Mail")), (Some("C"), vec![]));
    }

    #[test]
    fn the_first_system_cheat_sheet_of_a_system_wins_and_the_rest_conflict() {
        let library = parsed(&[
            ("system/kde.yaml", &system("KDE 2", "kde")),
            ("kde.yaml", &system("KDE 1", "kde")),
            ("windows.yaml", &system("Windows", "windows")),
        ]);
        assert_eq!(
            library.system(System::Kde).map(|s| s.name.0.as_str()),
            Some("KDE 1")
        );
        assert_eq!(
            library.system(System::Windows).map(|s| s.name.0.as_str()),
            Some("Windows")
        );
        let errors: Vec<String> = library.errors().iter().map(|e| e.to_string()).collect();
        assert_eq!(
            errors,
            [
                "cheat-sheets/system/kde.yaml — ignored: cheat-sheets/kde.yaml is the system cheat sheet for KDE"
            ]
        );
        assert_eq!(found(&library, &firefox("x")), (None, vec![]));
    }

    #[test]
    fn without_a_system_cheat_sheet_there_is_none() {
        let library = parsed(&[("windows.yaml", &system("Windows", "windows"))]);
        assert!(library.system(System::Kde).is_none());
    }

    #[test]
    fn a_missing_folder_gives_an_empty_library_without_errors() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::load(dir.path());
        assert_eq!(names(&library), Vec::<&str>::new());
        assert_eq!(error_line(library.errors()), None);
    }

    #[test]
    fn yaml_files_are_read_from_subfolders_but_not_from_dot_folders() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "cheat-sheets/b.yaml", &sheet("b"));
        write(dir.path(), "cheat-sheets/apps/a.yaml", &sheet("a"));
        write(dir.path(), "cheat-sheets/.git/c.yaml", &sheet("c"));
        write(dir.path(), "cheat-sheets/notes.txt", &sheet("d"));
        write(dir.path(), "other.yaml", &sheet("e"));
        let library = Library::load(dir.path());
        assert_eq!(names(&library), ["a", "b"]);
        assert_eq!(error_line(library.errors()), None);
    }

    #[test]
    fn an_invalid_file_is_skipped_and_its_first_error_shown() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "cheat-sheets/good.yaml", &sheet("good"));
        write(
            dir.path(),
            "cheat-sheets/apps/bad.yaml",
            "format: 1\nname: Bad\nsections:\n  - name: S\n    colour: red\n    shortcuts: []\n",
        );
        let library = Library::load(dir.path());
        assert_eq!(names(&library), ["good"]);
        assert_eq!(
            error_line(library.errors()).as_deref(),
            Some(
                "cheat-sheets/apps/bad.yaml:5:5 — unknown field `colour`, expected `name` or `shortcuts`"
            )
        );
    }

    #[test]
    fn the_error_line_counts_the_other_errors() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "cheat-sheets/a.yaml",
            "format: 2\nname: A\nsections: []\n",
        );
        write(dir.path(), "cheat-sheets/B.yaml", "format: 1\n");
        write(dir.path(), "cheat-sheets/c.yaml", "format: 1\n");
        let library = Library::load(dir.path());
        assert_eq!(
            error_line(library.errors()).as_deref(),
            Some("cheat-sheets/a.yaml:1:9 — unsupported format 2, expected 1 (+2 more errors)")
        );
        write(dir.path(), "cheat-sheets/c.yaml", &sheet("c"));
        let library = Library::load(dir.path());
        assert!(
            error_line(library.errors())
                .unwrap()
                .ends_with("(+1 more error)"),
            "{:?}",
            error_line(library.errors())
        );
    }

    #[test]
    fn a_file_that_is_not_utf8_is_an_error_without_a_location() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("cheat-sheets")).unwrap();
        fs::write(dir.path().join("cheat-sheets/x.yaml"), [0xff, 0xfe, 0x00]).unwrap();
        let library = Library::load(dir.path());
        let line = error_line(library.errors()).unwrap();
        assert!(line.starts_with("cheat-sheets/x.yaml — "), "{line}");
    }
}
