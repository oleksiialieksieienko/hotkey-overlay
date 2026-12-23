//! The configuration folder, read again after every change, with the last
//! valid version of each file kept for the files that turned invalid.

use std::path::{Path, PathBuf};

use crate::library::{LastValid, Library};
use crate::settings::{LoadedSettings, Settings, load_settings_remembering};

/// The configuration folder of one run of the program.
#[derive(Debug)]
pub struct ConfigFolder {
    dir: PathBuf,
    /// The last valid Settings read in this run; `None` also when the file is gone.
    settings: Option<Settings>,
    sheets: LastValid,
}

impl ConfigFolder {
    /// The folder at `dir`, not read yet.
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            settings: None,
            sheets: LastValid::default(),
        }
    }

    /// The folder itself.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Reads `settings.yaml` and every Cheat sheet again. A file that is
    /// invalid now is replaced by its last valid version read since this
    /// `ConfigFolder` was made, together with its problem; without one, it is
    /// as if the file were not there. A file that is gone is forgotten.
    pub fn read(&mut self) -> (LoadedSettings, Library) {
        let settings = load_settings_remembering(&self.dir, &mut self.settings);
        let library = Library::load_remembering(&self.dir, &mut self.sheets);
        (settings, library)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{System, error_line};

    fn sheet(name: &str) -> String {
        format!(
            "format: 1\nname: {name}\nmatch:\n  kde:\n    desktop_file: [{name}]\nsections:\n  - name: S\n    shortcuts:\n      - {{keys: Ctrl+A, title: All}}\n"
        )
    }

    const BROKEN: &str = "format: 1\nname: Broken\nsections:\n  - colour: red\n";

    struct Folder {
        _temp: tempfile::TempDir,
        root: PathBuf,
        config: ConfigFolder,
    }

    impl Folder {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().to_owned();
            Self {
                _temp: temp,
                config: ConfigFolder::new(root.clone()),
                root,
            }
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn remove(&self, path: &str) {
            fs::remove_file(self.root.join(path)).unwrap();
        }

        /// The names of the App Cheat sheets and the error line.
        fn read(&mut self) -> (Vec<String>, Option<String>) {
            let (settings, library) = self.config.read();
            let names = library.apps().map(|s| s.name.0.clone()).collect();
            let errors = library.errors().iter().chain(&settings.error);
            (names, error_line(errors))
        }
    }

    #[test]
    fn an_invalid_cheat_sheet_is_replaced_by_its_last_valid_version() {
        let mut folder = Folder::new();
        folder.write("cheat-sheets/a.yaml", &sheet("A"));
        assert_eq!(folder.read(), (vec!["A".to_owned()], None));

        folder.write("cheat-sheets/a.yaml", BROKEN);
        let (names, error) = folder.read();
        assert_eq!(names, ["A"]);
        assert!(
            error
                .as_deref()
                .unwrap()
                .starts_with("cheat-sheets/a.yaml:4:5 — "),
            "{error:?}"
        );
    }

    #[test]
    fn a_deleted_cheat_sheet_is_gone_and_forgotten() {
        let mut folder = Folder::new();
        folder.write("cheat-sheets/a.yaml", &sheet("A"));
        folder.write("cheat-sheets/b.yaml", &sheet("B"));
        folder.read();

        folder.remove("cheat-sheets/a.yaml");
        assert_eq!(folder.read(), (vec!["B".to_owned()], None));

        folder.write("cheat-sheets/a.yaml", BROKEN);
        let (names, error) = folder.read();
        assert_eq!(names, ["B"]);
        assert!(error.is_some());
    }

    fn font_size(folder: &mut Folder) -> (u32, Option<String>) {
        let (settings, _) = folder.config.read();
        (
            settings.settings.font_size,
            settings.error.map(|e| e.to_string()),
        )
    }

    #[test]
    fn invalid_settings_are_replaced_by_their_last_valid_version_until_fixed() {
        let mut folder = Folder::new();
        folder.write("settings.yaml", "format: 1\nfont_size: 24\n");
        assert_eq!(font_size(&mut folder), (24, None));

        folder.write("settings.yaml", "format: 1\nfont_size: 99\n");
        let (size, error) = font_size(&mut folder);
        assert_eq!(size, 24);
        assert!(error.unwrap().starts_with("settings.yaml:2:12 — "));

        folder.write("settings.yaml", "format: 1\nfont_size: 30\n");
        assert_eq!(font_size(&mut folder), (30, None));
    }

    #[test]
    fn deleted_settings_give_the_defaults_and_are_forgotten() {
        let mut folder = Folder::new();
        folder.write("settings.yaml", "format: 1\nfont_size: 24\n");
        folder.config.read();

        folder.remove("settings.yaml");
        assert_eq!(
            font_size(&mut folder),
            (Settings::default().font_size, None)
        );

        folder.write("settings.yaml", "format: 1\nfont_size: 99\n");
        assert_eq!(font_size(&mut folder).0, Settings::default().font_size);
    }

    #[test]
    fn the_error_line_goes_once_the_cheat_sheet_is_fixed() {
        let mut folder = Folder::new();
        folder.write("cheat-sheets/a.yaml", &sheet("A"));
        folder.read();
        folder.write("cheat-sheets/a.yaml", BROKEN);
        folder.read();
        folder.write("cheat-sheets/a.yaml", &sheet("A2"));
        assert_eq!(folder.read(), (vec!["A2".to_owned()], None));
    }

    #[test]
    fn a_system_cheat_sheet_deleted_and_added_again_is_picked_up() {
        let kde = "format: 1\nname: KDE\nsystem: kde\nsections:\n  - name: S\n    shortcuts:\n      - {keys: Meta, title: Menu}\n";
        let mut folder = Folder::new();
        let has_kde = |folder: &mut Folder| folder.config.read().1.system(System::Kde).is_some();
        folder.write("cheat-sheets/system-kde.yaml", kde);
        assert!(has_kde(&mut folder));
        folder.remove("cheat-sheets/system-kde.yaml");
        assert!(!has_kde(&mut folder));
        folder.write("cheat-sheets/system/kde.yaml", kde);
        assert!(has_kde(&mut folder));
    }
}
