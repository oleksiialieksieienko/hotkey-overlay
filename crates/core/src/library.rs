//! The Cheat sheets read from the configuration folder, and the problems found there.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ActiveWindow;
use crate::cheat_sheet::{self, CheatSheet};

/// The folder of Cheat sheets inside the configuration folder.
const CHEAT_SHEETS: &str = "cheat-sheets";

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

/// The valid Cheat sheets of the configuration folder, ordered by path, and the
/// problems with the other files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    /// Ordered by path relative to `cheat-sheets/`, ignoring case.
    sheets: Vec<CheatSheet>,
    errors: Vec<LoadError>,
}

impl Library {
    /// Reads every `*.yaml` under `cheat-sheets/` in `config_dir`, subfolders
    /// included, except folders whose name starts with a dot. A missing folder
    /// is not an error. Invalid files are skipped and logged.
    pub fn load(config_dir: &Path) -> Self {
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

        let mut texts = Vec::new();
        for (path, file) in files {
            match fs::read(&file).map(String::from_utf8) {
                Ok(Ok(text)) => texts.push((path, text)),
                Ok(Err(_)) => errors.push(LoadError {
                    path,
                    location: None,
                    message: "not UTF-8 text".to_owned(),
                }),
                Err(e) => errors.push(io_error(path, e)),
            }
        }
        for error in &errors {
            log::warn!("{error}");
        }
        let mut library = Self::parse(texts);
        library.errors.extend(errors);
        library.errors.sort_by_cached_key(|e| e.path.to_lowercase());
        library
    }

    /// Builds the library from the texts of Cheat sheet files, each with its path
    /// relative to the configuration folder.
    pub(crate) fn parse(files: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut files: Vec<_> = files.into_iter().collect();
        files.sort_by_cached_key(|(path, _)| path.to_lowercase());
        let mut library = Self::default();
        for (path, text) in files {
            match cheat_sheet::parse(&text) {
                Ok(sheet) => {
                    log::debug!("Loaded {path}");
                    library.sheets.push(sheet);
                }
                Err(e) => {
                    log::warn!("Skipping {path}: {}", e.detail);
                    library.errors.push(LoadError {
                        path,
                        location: e.location,
                        message: e.message,
                    });
                }
            }
        }
        library
    }

    /// The Cheat sheet for the active window: the first, by path, whose keys for
    /// the window's operating system match.
    pub fn find(&self, window: &ActiveWindow) -> Option<&CheatSheet> {
        self.sheets.iter().find(|sheet| sheet.fits(window))
    }

    /// The valid Cheat sheets, ordered by path relative to `cheat-sheets/`, ignoring case.
    pub fn sheets(&self) -> impl Iterator<Item = &CheatSheet> {
        self.sheets.iter()
    }

    /// The line the Overlay shows at the top while files have problems: the first
    /// problem and how many others there are.
    pub fn error_line(&self) -> Option<String> {
        let first = self.errors.first()?;
        Some(match self.errors.len() - 1 {
            0 => first.to_string(),
            1 => format!("{first} (+1 more error)"),
            more => format!("{first} (+{more} more errors)"),
        })
    }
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
        library.sheets().map(|s| s.name.0.as_str()).collect()
    }

    #[test]
    fn a_missing_folder_gives_an_empty_library_without_errors() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::load(dir.path());
        assert_eq!(names(&library), Vec::<&str>::new());
        assert_eq!(library.error_line(), None);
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
        assert_eq!(library.error_line(), None);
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
            library.error_line().as_deref(),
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
            library.error_line().as_deref(),
            Some("cheat-sheets/a.yaml:1:9 — unsupported format 2, expected 1 (+2 more errors)")
        );
        write(dir.path(), "cheat-sheets/c.yaml", &sheet("c"));
        let library = Library::load(dir.path());
        assert!(
            library.error_line().unwrap().ends_with("(+1 more error)"),
            "{:?}",
            library.error_line()
        );
    }

    #[test]
    fn a_file_that_is_not_utf8_is_an_error_without_a_location() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("cheat-sheets")).unwrap();
        fs::write(dir.path().join("cheat-sheets/x.yaml"), [0xff, 0xfe, 0x00]).unwrap();
        let library = Library::load(dir.path());
        let line = library.error_line().unwrap();
        assert!(line.starts_with("cheat-sheets/x.yaml — "), "{line}");
    }
}
