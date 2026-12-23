//! What `install` puts in the configuration folder: the schemas and format
//! documents, the skill for AI agents, and the System cheat sheets to start with. The running program
//! never writes there.

use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::SYSTEM_CHEAT_SHEETS;
use crate::library::CHEAT_SHEETS;

/// The schemas and format documents, by file name, for editors and for people.
const SCHEMA_FILES: [(&str, &str); 4] = [
    (
        "cheat-sheet.schema.json",
        include_str!("../../../schema/cheat-sheet.schema.json"),
    ),
    (
        "settings.schema.json",
        include_str!("../../../schema/settings.schema.json"),
    ),
    (
        "cheat-sheet-format.md",
        include_str!("../../../schema/cheat-sheet-format.md"),
    ),
    (
        "settings-format.md",
        include_str!("../../../schema/settings-format.md"),
    ),
];

/// The skill that tells an AI agent how to write the files of the configuration folder.
const SKILL_FILES: [(&str, &str); 1] = [("SKILL.md", include_str!("../../../skill/SKILL.md"))];

/// Where agents started in the configuration folder look for the skill: Codex in
/// the first, Claude Code in the second. Copies, not a link: the folder may be
/// synced to a system without links.
const SKILL_DIRS: [&str; 2] = [
    ".agents/skills/hotkey-overlay",
    ".claude/skills/hotkey-overlay",
];

/// Prepares the configuration folder at `dir`, creating it if needed, and
/// returns the subfolders written. `schema/` and the skill belong to the program
/// and are written every time; `cheat-sheets/` belongs to the person and is written
/// only when it is not there at all.
pub fn write_starter_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let schema = dir.join("schema");
    write_files(&schema, &SCHEMA_FILES)?;
    let mut written = vec![schema];
    for skill in SKILL_DIRS {
        let skill = dir.join(skill);
        write_files(&skill, &SKILL_FILES)?;
        written.push(skill);
    }

    let sheets = dir.join(CHEAT_SHEETS);
    // Not `exists`: a link to a folder that is missing now is still the person's.
    match fs::symlink_metadata(&sheets) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            // Complete before it gets its name: after a failure halfway, the
            // next `install` would take a partial folder for the person's own.
            let temp = dir.join(format!(".cheat-sheets.tmp-{}", std::process::id()));
            let result =
                write_files(&temp, &SYSTEM_CHEAT_SHEETS).and_then(|()| fs::rename(&temp, &sheets));
            if result.is_err() {
                let _ = fs::remove_dir_all(&temp);
            }
            result?;
            written.push(sheets);
        }
        Err(e) => return Err(e),
    }
    Ok(written)
}

/// Writes `files`, by name, into `dir`, creating it if needed.
fn write_files(dir: &Path, files: &[(&str, &str)]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    for (name, text) in files {
        fs::write(dir.join(name), text)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ConfigFolder, System};

    const SCHEMA_NAMES: [&str; 4] = [
        "cheat-sheet-format.md",
        "cheat-sheet.schema.json",
        "settings-format.md",
        "settings.schema.json",
    ];

    /// The folders in `dir` that every `install` writes.
    fn always_written(dir: &Path) -> Vec<PathBuf> {
        ["schema"]
            .iter()
            .chain(&SKILL_DIRS)
            .map(|folder| dir.join(folder))
            .collect()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_new_folder_gets_the_schemas_and_working_system_cheat_sheets() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("config/hotkey-overlay");

        let written = write_starter_files(&dir).unwrap();

        let mut expected = always_written(&dir);
        expected.push(dir.join("cheat-sheets"));
        assert_eq!(written, expected);
        assert_eq!(
            names(&dir),
            [".agents", ".claude", "cheat-sheets", "schema"]
        );
        assert_eq!(names(&dir.join("schema")), SCHEMA_NAMES);
        let (settings, library) = ConfigFolder::new(dir).read();
        assert!(settings.error.is_none());
        assert!(library.errors().is_empty(), "{:?}", library.errors());
        assert!(library.system(System::Kde).is_some());
        assert!(library.system(System::Windows).is_some());
    }

    #[test]
    fn existing_cheat_sheets_stay_as_they_are_and_deleted_ones_stay_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let sheets = temp.path().join("cheat-sheets");
        fs::create_dir(&sheets).unwrap();
        fs::write(sheets.join("system-kde.yaml"), "mine").unwrap();

        let written = write_starter_files(temp.path()).unwrap();

        assert_eq!(written, always_written(temp.path()));
        assert_eq!(names(&sheets), ["system-kde.yaml"]);
        let kept = fs::read_to_string(sheets.join("system-kde.yaml")).unwrap();
        assert_eq!(kept, "mine");
    }

    #[test]
    fn the_schemas_are_replaced_every_time() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir(temp.path().join("schema")).unwrap();
        for file in SCHEMA_NAMES {
            fs::write(temp.path().join("schema").join(file), "old").unwrap();
        }

        write_starter_files(temp.path()).unwrap();

        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema");
        for file in SCHEMA_NAMES {
            assert_eq!(
                fs::read_to_string(temp.path().join("schema").join(file)).unwrap(),
                fs::read_to_string(repo.join(file)).unwrap(),
                "{file}"
            );
        }
    }

    #[test]
    fn the_skill_is_replaced_in_both_places_and_other_skills_stay() {
        let temp = tempfile::tempdir().unwrap();
        for agent in [".agents", ".claude"] {
            let skills = temp.path().join(agent).join("skills");
            for skill in ["hotkey-overlay", "mine"] {
                fs::create_dir_all(skills.join(skill)).unwrap();
                fs::write(skills.join(skill).join("SKILL.md"), "old").unwrap();
            }
        }

        write_starter_files(temp.path()).unwrap();

        for agent in [".agents", ".claude"] {
            let skills = temp.path().join(agent).join("skills");
            let read = |skill| fs::read_to_string(skills.join(skill).join("SKILL.md")).unwrap();
            assert_eq!(read("hotkey-overlay"), SKILL_FILES[0].1, "{agent}");
            assert_eq!(read("mine"), "old", "{agent}");
        }
    }

    #[test]
    fn the_skill_has_the_name_of_its_folder_and_a_description() {
        // Codex needs both fields.
        let mut lines = SKILL_FILES[0].1.lines();
        assert_eq!(lines.next(), Some("---"));
        assert_eq!(lines.next(), Some("name: hotkey-overlay"));
        let description = lines.next().unwrap().strip_prefix("description: ").unwrap();
        assert!(description.len() <= 1024);
        // Unquoted in YAML, `: ` would start another value and ` #` a comment.
        assert!(!description.contains(": ") && !description.contains(" #"));
        assert_eq!(lines.next(), Some("---"));
    }

    #[test]
    fn the_files_the_skill_points_to_are_written() {
        let temp = tempfile::tempdir().unwrap();
        write_starter_files(temp.path()).unwrap();
        let paths: Vec<_> = SKILL_FILES[0]
            .1
            .split('`')
            .filter(|code| code.starts_with("schema/") && code.ends_with(".md"))
            .collect();
        assert!(!paths.is_empty());
        for path in paths {
            assert!(temp.path().join(path).is_file(), "{path}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_missing_cheat_sheet_folder_is_left_alone() {
        // For example, a cloud folder that is not mounted yet.
        let temp = tempfile::tempdir().unwrap();
        let sheets = temp.path().join("cheat-sheets");
        std::os::unix::fs::symlink(temp.path().join("missing"), &sheets).unwrap();

        let written = write_starter_files(temp.path()).unwrap();

        assert_eq!(written, always_written(temp.path()));
        assert!(sheets.is_symlink());
        assert!(!temp.path().join("missing").exists());
    }
}
