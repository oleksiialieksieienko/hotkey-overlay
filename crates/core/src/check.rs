//! The check of the configuration folder behind `hotkey-overlay check`.

use std::path::Path;

use crate::library::{Library, LoadError};
use crate::settings::{SETTINGS, load_settings};

/// What a check of the configuration folder found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// How many files were checked: Settings, if there are any, and the Cheat sheets.
    pub files: usize,
    /// The problems, ordered by path, ignoring case.
    pub problems: Vec<LoadError>,
}

/// Checks `settings.yaml` and every Cheat sheet in `config_dir` as they are now,
/// the way the Overlay reads them, and the conflicts between Cheat sheets on every
/// operating system. Each file has at most one problem. Writes nothing.
pub fn check(config_dir: &Path) -> Checked {
    let settings = load_settings(config_dir);
    let library = Library::load(config_dir);
    let has_settings = settings.error.is_some() || config_dir.join(SETTINGS).exists();
    let mut problems = library.errors().to_vec();
    problems.extend(library.conflicts());
    problems.extend(settings.error);
    problems.sort_by_cached_key(|problem| problem.path.to_lowercase());
    Checked {
        files: usize::from(has_settings) + library.files(),
        problems,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A Cheat sheet with `matches` as the lines under `match:`.
    fn app(matches: &str) -> String {
        format!(
            "format: 1\nname: App\nmatch:\n{matches}\nsections:\n  - name: S\n    shortcuts:\n      - {{keys: Ctrl+A, title: All}}\n"
        )
    }

    /// Checks a folder with these files: how many were checked, and the problems.
    fn checked(files: &[(&str, &str)]) -> (usize, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let checked = check(dir.path());
        let problems = checked.problems.iter().map(|p| p.to_string()).collect();
        (checked.files, problems)
    }

    #[test]
    fn a_valid_folder_has_no_problems_and_its_files_are_counted() {
        let files = [
            ("cheat-sheets/a.yaml", &*app("  kde: {desktop_file: [a]}")),
            ("cheat-sheets/sub/b.yaml", &app("  windows: {exe: [b.exe]}")),
            ("cheat-sheets/kde.yaml", crate::SYSTEM_CHEAT_SHEETS[0].1),
            ("cheat-sheets/notes.txt", "not a cheat sheet"),
            ("settings.yaml", "format: 1\n"),
        ];
        assert_eq!(checked(&files), (4, vec![]));
        assert_eq!(checked(&files[..4]), (3, vec![]));
        assert_eq!(checked(&[]), (0, vec![]));
    }

    #[test]
    fn every_broken_file_is_a_problem() {
        let (files, problems) = checked(&[
            ("settings.yaml", "format: 1\nfont_size: 99\n"),
            ("cheat-sheets/b.yaml", "format: 2\nname: B\nsections: []\n"),
            (
                "cheat-sheets/A.yaml",
                "format: 1\nname: A\nsections:\n  - name: S\n    colour: red\n",
            ),
            (
                "cheat-sheets/good.yaml",
                &app("  kde: {desktop_file: [good]}"),
            ),
        ]);
        assert_eq!(files, 4);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert_eq!(
            problems[..2],
            [
                "cheat-sheets/A.yaml:5:5 — unknown field `colour`, expected `name` or `shortcuts`",
                "cheat-sheets/b.yaml:1:9 — unsupported format 2, expected 1",
            ]
        );
        assert!(
            problems[2].starts_with("settings.yaml:2:12 — "),
            "{problems:?}"
        );
    }

    /// The problems with two or more Cheat sheets, `a.yaml`, `b.yaml` and so on,
    /// each given as the lines under `match:`.
    fn conflicts(matches: &[&str]) -> Vec<String> {
        let files: Vec<_> = ('a'..)
            .zip(matches)
            .map(|(name, matches)| (format!("cheat-sheets/{name}.yaml"), app(matches)))
            .collect();
        let files: Vec<_> = files.iter().map(|(p, t)| (&**p, &**t)).collect();
        checked(&files).1
    }

    const B_CONFLICTS_WITH_A: &str =
        "cheat-sheets/b.yaml — ignored: cheat-sheets/a.yaml is for the same app";

    #[test]
    fn a_shared_key_without_title_is_a_conflict_on_either_system() {
        for (a, b) in [
            (
                "  kde: {desktop_file: [firefox]}",
                "  kde: {desktop_file: [x, Firefox]}",
            ),
            (
                "  kde: {resource_class: [Code]}",
                "  kde: {resource_class: [code]}",
            ),
            (
                "  windows: {exe: [Code.exe]}",
                "  windows: {exe: [code.exe]}",
            ),
            ("  windows: {aumid: [A!b]}", "  windows: {aumid: [a!B]}"),
        ] {
            assert_eq!(conflicts(&[a, b]), [B_CONFLICTS_WITH_A], "{a} and {b}");
        }
    }

    #[test]
    fn a_shared_key_with_a_shared_title_is_a_conflict() {
        assert_eq!(
            conflicts(&[
                "  kde: {desktop_file: [firefox], title: [Gmail, Inbox]}",
                "  kde: {desktop_file: [firefox], title: [gmail]}",
            ]),
            [B_CONFLICTS_WITH_A]
        );
        assert_eq!(
            conflicts(&[
                "  windows: {exe: [chrome.exe], title: [Gmail]}",
                "  windows: {exe: [chrome.exe], title: [gmail]}",
            ]),
            [B_CONFLICTS_WITH_A]
        );
    }

    #[test]
    fn cheat_sheets_that_cannot_fit_equally_well_do_not_conflict() {
        for (a, b) in [
            // `title` wins over no `title`.
            (
                "  kde: {desktop_file: [firefox]}",
                "  kde: {desktop_file: [firefox], title: [Gmail]}",
            ),
            (
                "  kde: {desktop_file: [firefox], title: [Gmail]}",
                "  kde: {desktop_file: [firefox], title: [Calendar]}",
            ),
            (
                "  kde: {desktop_file: [vim], title: [x]}",
                "  kde: {desktop_file: [emacs], title: [x]}",
            ),
            // The key is shared on one system, the lack of `title` on the other.
            (
                "  kde: {desktop_file: [a]}\n  windows: {exe: [a.exe]}",
                "  kde: {desktop_file: [a], title: [x]}\n  windows: {exe: [b.exe]}",
            ),
            // An empty key fits no App.
            (
                "  kde: {desktop_file: [\"\"]}",
                "  kde: {desktop_file: [\"\"]}",
            ),
        ] {
            assert_eq!(conflicts(&[a, b]), Vec::<String>::new(), "{a} and {b}");
        }
    }

    #[test]
    fn each_file_has_one_line_however_many_it_conflicts_with() {
        let firefox = "  kde: {desktop_file: [firefox]}\n  windows: {exe: [firefox.exe]}";
        assert_eq!(
            conflicts(&[firefox, firefox, firefox]),
            [
                B_CONFLICTS_WITH_A,
                "cheat-sheets/c.yaml — ignored: cheat-sheets/a.yaml is for the same app",
            ]
        );
    }

    #[test]
    fn a_second_system_cheat_sheet_is_a_problem() {
        let kde = crate::SYSTEM_CHEAT_SHEETS[0].1;
        assert_eq!(
            checked(&[("cheat-sheets/a.yaml", kde), ("cheat-sheets/b.yaml", kde)]),
            (
                2,
                vec![
                    "cheat-sheets/b.yaml — ignored: cheat-sheets/a.yaml is the system cheat sheet for KDE"
                        .to_owned()
                ]
            )
        );
    }
}
