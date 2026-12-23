//! Checks of the committed files in `schema/`: the generated JSON Schemas and
//! the examples in the format documents.

use std::path::{Path, PathBuf};

use schemars::JsonSchema;

/// `schema/` at the root of the repository; `install` copies it to the configuration folder.
fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema")
}

/// Fails unless `schema/<file>` is the schema generated for `T` with `title`.
/// Regenerate with `UPDATE_SCHEMA=1 cargo test -p hotkey-overlay-core`.
pub fn assert_up_to_date<T: JsonSchema>(file: &str, title: &str) {
    let mut schema = schemars::generate::SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<T>();
    schema.insert("title".into(), title.into());
    let generated = serde_json::to_string_pretty(&schema).unwrap() + "\n";
    let path = dir().join(file);
    if std::env::var_os("UPDATE_SCHEMA").is_some() {
        std::fs::write(&path, &generated).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == generated,
        "{} is out of date: run UPDATE_SCHEMA=1 cargo test -p hotkey-overlay-core",
        path.display()
    );
}

/// The ```` ```yaml ```` blocks of the document `schema/<file>`; there is at least one.
pub fn yaml_examples(file: &str) -> Vec<String> {
    let document = std::fs::read_to_string(dir().join(file)).expect(file);
    let examples: Vec<String> = document
        .split("```yaml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap().to_owned())
        .collect();
    assert!(!examples.is_empty(), "{file} has no YAML examples");
    examples
}
