//! The Cheat sheet file: a YAML document of format 1 (ADR 0001).
//!
//! The doc comments of the types below become the descriptions in
//! `schema/cheat-sheet.schema.json`, so they are written for the person, or the
//! AI, who writes a Cheat sheet.

use std::fmt;

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, de::value::MapAccessDeserializer};
use serde_saphyr::{DefaultMessageFormatter, MessageFormatter};

use crate::{ActiveWindow, AppKeys};

/// A checked Cheat sheet: the Shortcuts of one App, or of the operating system.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "CheatSheetFile")]
pub struct CheatSheet {
    /// Name of the App or of the operating system.
    pub name: Text,
    /// Which Apps this Cheat sheet is for, or which operating system.
    pub target: Target,
    /// Colours of the Overlay while this Cheat sheet is shown, each optional.
    pub colors: Colors,
    /// Groups of Shortcuts, in the order the Overlay shows them.
    pub sections: Vec<Section>,
}

/// What a Cheat sheet is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The Apps whose keys match.
    App(Match),
    /// The System cheat sheet of one operating system.
    System(System),
}

/// A Cheat sheet: the Shortcuts of one App, or of the operating system.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(extend(
        "oneOf" = [{ "required": ["match"] }, { "required": ["system"] }],
        "if" = { "required": ["system"] },
        "then" = {
            "properties": { "sections": { "items": { "properties": { "shortcuts": {
                "items": { "properties": { "keys": { "type": "string" } } }
            } } } } }
        }
    ))
)]
#[serde(deny_unknown_fields)]
struct CheatSheetFile {
    /// Version of this file format. Always 1.
    format: Format,
    /// Name of the App, for example `Visual Studio Code`.
    name: Text,
    /// Which Apps this Cheat sheet is for. A file has either `match` or `system`.
    #[serde(rename = "match", default)]
    matches: Option<Match>,
    /// Makes this file the System cheat sheet of one operating system instead of
    /// a Cheat sheet for an App. A file has either `match` or `system`. Its
    /// `keys` are plain strings.
    #[serde(default)]
    system: Option<System>,
    /// Colours of the Overlay for this App, each optional.
    #[serde(default)]
    colors: Colors,
    /// Groups of Shortcuts. The Overlay keeps the order of Sections and Shortcuts.
    sections: Vec<Section>,
}

impl TryFrom<CheatSheetFile> for CheatSheet {
    type Error = String;

    fn try_from(file: CheatSheetFile) -> Result<Self, String> {
        let CheatSheetFile {
            format: Format,
            name,
            matches,
            system,
            colors,
            sections,
        } = file;
        let target = match (matches, system) {
            (Some(_), Some(_)) => {
                return Err("both `match` and `system`: a file has only one of them".into());
            }
            (None, None) => return Err("give `match` or `system`".into()),
            (Some(matches), None) => {
                matches.check()?;
                Target::App(matches)
            }
            (None, Some(system)) => {
                let per_system = sections
                    .iter()
                    .flat_map(|section| &section.shortcuts)
                    .find(|shortcut| matches!(shortcut.keys, Keys::PerSystem(_)));
                if let Some(shortcut) = per_system {
                    return Err(format!(
                        "`keys` of \"{}\": a system cheat sheet takes a plain string, not a map",
                        shortcut.title.0
                    ));
                }
                Target::System(system)
            }
        };
        Ok(CheatSheet {
            name,
            target,
            colors,
            sections,
        })
    }
}

/// Version of the file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format;

/// Text that is not empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text(pub String);

/// Keys of the active window that select this Cheat sheet, per operating system.
/// The Cheat sheet fits when any key of the current operating system is equal to
/// the window's, ignoring case. There are no wildcards or regular expressions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Match {
    /// Keys on Windows.
    #[serde(default)]
    pub windows: Option<WindowsMatch>,
    /// Keys on KDE Plasma.
    #[serde(default)]
    pub kde: Option<KdeMatch>,
}

/// Keys of an App on Windows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(extend(
    "if" = { "required": ["title"], "properties": { "title": { "minItems": 1 } } },
    "then" = { "anyOf": [
        { "required": ["exe"], "properties": { "exe": { "minItems": 1 } } },
        { "required": ["aumid"], "properties": { "aumid": { "minItems": 1 } } }
    ] }
)))]
#[serde(deny_unknown_fields)]
pub struct WindowsMatch {
    /// File names of the executable, for example `Code.exe`.
    #[serde(default)]
    pub exe: Vec<String>,
    /// AppUserModelIDs of packaged apps and PWAs.
    #[serde(default)]
    pub aumid: Vec<String>,
    /// Parts of the window title, ignoring case. Works only together with
    /// `exe` or `aumid`: the Cheat sheet then fits when a key and a part of the
    /// title both match, and wins over a Cheat sheet without `title`.
    #[serde(default)]
    pub title: Vec<Text>,
}

/// Keys of an App on KDE Plasma.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(extend(
    "if" = { "required": ["title"], "properties": { "title": { "minItems": 1 } } },
    "then" = { "anyOf": [
        { "required": ["desktop_file"], "properties": { "desktop_file": { "minItems": 1 } } },
        { "required": ["resource_class"], "properties": { "resource_class": { "minItems": 1 } } }
    ] }
)))]
#[serde(deny_unknown_fields)]
pub struct KdeMatch {
    /// Desktop file names without `.desktop`, as KWin reports them in
    /// `desktopFileName`, for example `code` or `com.visualstudio.code`.
    #[serde(default)]
    pub desktop_file: Vec<String>,
    /// Window classes, as KWin reports them in `resourceClass`.
    #[serde(default)]
    pub resource_class: Vec<String>,
    /// Parts of the window title, ignoring case. Works only together with
    /// `desktop_file` or `resource_class`: the Cheat sheet then fits when a key
    /// and a part of the title both match, and wins over a Cheat sheet without
    /// `title`.
    #[serde(default)]
    pub title: Vec<Text>,
}

/// An operating system that has a System cheat sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum System {
    Windows,
    Kde,
}

impl fmt::Display for System {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            System::Windows => "Windows",
            System::Kde => "KDE",
        })
    }
}

/// Colours of the Overlay, each optional: a colour left out keeps the one from
/// before (the default, or the one from Settings for a Cheat sheet).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Colors {
    /// Colour of ordinary Shortcuts.
    #[serde(default)]
    pub normal: Option<Color>,
    /// Colour of Highlights and of error lines.
    #[serde(default)]
    pub highlight: Option<Color>,
    /// Colour of the outline and the shadow around the text.
    #[serde(default)]
    pub outline: Option<Color>,
}

/// A colour written as `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub [u8; 3]);

/// A named group of Shortcuts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Name of the Section, for example `Editing`.
    pub name: Text,
    /// Shortcuts of this Section, in the order the Overlay shows them.
    pub shortcuts: Vec<Shortcut>,
}

/// One key combination and what it does.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Shortcut {
    /// The key combination, shown as written, for example `Ctrl+Shift+P`.
    /// When it differs between operating systems, write
    /// `{windows: ..., kde: ...}`; the Shortcut is then hidden on an operating
    /// system without a value.
    pub keys: Keys,
    /// Short description of the action, a few words.
    pub title: Text,
    /// Long description of one or two sentences, shown for Highlights.
    #[serde(default)]
    pub description: Option<String>,
    /// `true` marks the Shortcut as interesting right now: the Overlay shows it
    /// larger, at the top.
    #[serde(default)]
    pub highlight: bool,
}

/// The key combination of a Shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keys {
    /// The same on every operating system.
    Same(Text),
    /// Different per operating system.
    PerSystem(PerSystemKeys),
}

/// Key combinations per operating system; at least one is given.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(extend("minProperties" = 1)))]
#[serde(deny_unknown_fields)]
pub struct PerSystemKeys {
    /// The key combination on Windows.
    #[serde(default)]
    pub windows: Option<Text>,
    /// The key combination on KDE Plasma.
    #[serde(default)]
    pub kde: Option<Text>,
}

impl Keys {
    /// The key combination on `system`, if the Shortcut has one there.
    pub fn on(&self, system: System) -> Option<&str> {
        match self {
            Keys::Same(text) => Some(&text.0),
            Keys::PerSystem(keys) => match system {
                System::Windows => keys.windows.as_ref(),
                System::Kde => keys.kde.as_ref(),
            }
            .map(|text| text.0.as_str()),
        }
    }
}

impl Match {
    /// `title` works only together with a key of the same operating system.
    fn check(&self) -> Result<(), String> {
        if let Some(windows) = &self.windows
            && !windows.title.is_empty()
            && windows.exe.is_empty()
            && windows.aumid.is_empty()
        {
            return Err("`match.windows`: `title` needs `exe` or `aumid`".into());
        }
        if let Some(kde) = &self.kde
            && !kde.title.is_empty()
            && kde.desktop_file.is_empty()
            && kde.resource_class.is_empty()
        {
            return Err("`match.kde`: `title` needs `desktop_file` or `resource_class`".into());
        }
        Ok(())
    }
}

/// How well an App Cheat sheet fits a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    /// A key of the App matches.
    Key,
    /// A key and a part of the title match: wins over [`Fit::Key`].
    KeyAndTitle,
}

impl CheatSheet {
    /// How this Cheat sheet fits the App of `window`, if it does: any key of the
    /// window's operating system is equal, ignoring case, and when `title` is
    /// given, the window title contains one of its parts, ignoring case.
    /// A System cheat sheet fits no window.
    pub fn fit(&self, window: &ActiveWindow) -> Option<Fit> {
        let Target::App(matches) = &self.target else {
            return None;
        };
        let (key_fits, titles) = match &window.keys {
            AppKeys::Kde {
                desktop_file,
                resource_class,
            } => {
                let kde = matches.kde.as_ref()?;
                (
                    any_equal(&kde.desktop_file, desktop_file)
                        || any_equal(&kde.resource_class, resource_class),
                    &kde.title,
                )
            }
            AppKeys::Windows { exe, aumid, .. } => {
                let windows = matches.windows.as_ref()?;
                (
                    any_equal(&windows.exe, exe) || any_equal(&windows.aumid, aumid),
                    &windows.title,
                )
            }
        };
        if !key_fits {
            return None;
        }
        if titles.is_empty() {
            return Some(Fit::Key);
        }
        let title = window.title.to_lowercase();
        titles
            .iter()
            .any(|part| title.contains(&part.0.to_lowercase()))
            .then_some(Fit::KeyAndTitle)
    }

    /// Whether this Cheat sheet and `other` are bound to fit some App equally
    /// well: on one operating system they share a key, and either neither has
    /// `title` or they share a part of it, ignoring case. Different parts that
    /// one window title happens to contain are not looked for. Follows the
    /// matching rule of [`CheatSheet::fit`]: change them together.
    pub(crate) fn ties_with(&self, other: &CheatSheet) -> bool {
        let (Target::App(a), Target::App(b)) = (&self.target, &other.target) else {
            return false;
        };
        let on_windows = a.windows.as_ref().zip(b.windows.as_ref());
        let on_kde = a.kde.as_ref().zip(b.kde.as_ref());
        on_windows.is_some_and(|(a, b)| {
            (share_key(&a.exe, &b.exe) || share_key(&a.aumid, &b.aumid))
                && titles_tie(&a.title, &b.title)
        }) || on_kde.is_some_and(|(a, b)| {
            (share_key(&a.desktop_file, &b.desktop_file)
                || share_key(&a.resource_class, &b.resource_class))
                && titles_tie(&a.title, &b.title)
        })
    }

    /// The operating system this is the System cheat sheet of, if it is one.
    pub fn system(&self) -> Option<System> {
        match self.target {
            Target::System(system) => Some(system),
            Target::App(_) => None,
        }
    }
}

/// Whether `value`, when not empty, is one of `keys`, ignoring case.
fn any_equal(keys: &[String], value: &str) -> bool {
    !value.is_empty()
        && keys
            .iter()
            .any(|key| key.to_lowercase() == value.to_lowercase())
}

/// Whether some window key is one of both `a` and `b`.
fn share_key(a: &[String], b: &[String]) -> bool {
    a.iter().any(|key| any_equal(b, key))
}

/// Whether `title` lists are both empty or have a part in common, ignoring case.
fn titles_tie(a: &[Text], b: &[Text]) -> bool {
    (a.is_empty() && b.is_empty())
        || a.iter()
            .any(|a| b.iter().any(|b| a.0.to_lowercase() == b.0.to_lowercase()))
}

/// Why a Cheat sheet file is invalid: the first problem in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// 1-based line and column, when known.
    pub location: Option<(usize, usize)>,
    pub message: String,
    /// The message with an excerpt of the file around the problem, for the log.
    pub detail: String,
}

/// Reads one Cheat sheet file. The whole file is checked: any problem makes it invalid.
pub fn parse(yaml: &str) -> Result<CheatSheet, ParseError> {
    parse_yaml(yaml)
}

/// Reads a YAML file into `T`, keeping where the first problem is.
pub(crate) fn parse_yaml<T: de::DeserializeOwned>(yaml: &str) -> Result<T, ParseError> {
    serde_saphyr::from_str(yaml).map_err(|error| ParseError {
        location: error
            .location()
            .map(|l| (l.line() as usize, l.column() as usize)),
        message: DefaultMessageFormatter
            .format_message(error.without_snippet())
            .into_owned(),
        detail: error.to_string(),
    })
}

impl<'de> Deserialize<'de> for Format {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match u64::deserialize(deserializer)? {
            1 => Ok(Format),
            other => Err(de::Error::custom(format!(
                "unsupported format {other}, expected 1"
            ))),
        }
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.trim().is_empty() {
            return Err(de::Error::custom("empty text"));
        }
        Ok(Text(text))
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let invalid = || de::Error::custom(format!("invalid colour {text:?}, expected #rrggbb"));
        let hex = text.strip_prefix('#').ok_or_else(invalid)?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| invalid());
        Ok(Color([byte(0)?, byte(2)?, byte(4)?]))
    }
}

impl<'de> Deserialize<'de> for Keys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeysVisitor;

        impl<'de> Visitor<'de> for KeysVisitor {
            type Value = Keys;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a key combination, or a map with `windows` and `kde`")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Keys, E> {
                if value.trim().is_empty() {
                    return Err(E::custom("empty key combination"));
                }
                Ok(Keys::Same(Text(value.to_owned())))
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Keys, A::Error> {
                let keys = PerSystemKeys::deserialize(MapAccessDeserializer::new(map))?;
                if keys.windows.is_none() && keys.kde.is_none() {
                    return Err(de::Error::custom(
                        "no key combination: give `windows`, `kde` or both",
                    ));
                }
                Ok(Keys::PerSystem(keys))
            }
        }

        deserializer.deserialize_any(KeysVisitor)
    }
}

/// Hand-written schemas of the types whose YAML form differs from their Rust form.
#[cfg(test)]
mod schema {
    use std::borrow::Cow;

    use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

    use super::*;

    /// A Cheat sheet is checked after reading, so its schema is that of the file.
    impl JsonSchema for CheatSheet {
        fn schema_name() -> Cow<'static, str> {
            CheatSheetFile::schema_name()
        }
        fn json_schema(generator: &mut SchemaGenerator) -> Schema {
            CheatSheetFile::json_schema(generator)
        }
    }

    impl JsonSchema for Format {
        fn schema_name() -> Cow<'static, str> {
            "Format".into()
        }
        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "const": 1 })
        }
    }

    impl JsonSchema for Text {
        fn schema_name() -> Cow<'static, str> {
            "Text".into()
        }
        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "type": "string", "minLength": 1 })
        }
    }

    impl JsonSchema for Color {
        fn schema_name() -> Cow<'static, str> {
            "Color".into()
        }
        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "type": "string", "pattern": "^#[0-9A-Fa-f]{6}$" })
        }
    }

    impl JsonSchema for Keys {
        fn schema_name() -> Cow<'static, str> {
            "Keys".into()
        }
        fn json_schema(generator: &mut SchemaGenerator) -> Schema {
            json_schema!({
                "anyOf": [
                    generator.subschema_for::<Text>(),
                    generator.subschema_for::<PerSystemKeys>(),
                ]
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VS_CODE: &str = r##"
format: 1
name: Visual Studio Code
match:
  windows:
    exe: [Code.exe]
    aumid: []
  kde:
    desktop_file: [code, com.visualstudio.code]
    resource_class: [Code]
colors:
  highlight: "#ffd23f"
sections:
  - name: General
    shortcuts:
      - keys: Ctrl+Shift+P
        title: Command palette
        description: Run any command by name.
        highlight: true
      - keys:
          windows: Shift+Alt+F
          kde: Ctrl+Shift+I
        title: Format document
"##;

    fn text(s: &str) -> Text {
        Text(s.to_owned())
    }

    fn error(yaml: &str) -> ParseError {
        parse(yaml).expect_err("the file is invalid")
    }

    #[test]
    fn the_example_from_the_format_decision_parses() {
        let sheet = parse(VS_CODE).expect("valid");
        assert_eq!(sheet.name, text("Visual Studio Code"));
        let Target::App(matches) = sheet.target else {
            panic!("an App Cheat sheet");
        };
        let kde = matches.kde.unwrap();
        assert_eq!(kde.desktop_file, ["code", "com.visualstudio.code"]);
        assert_eq!(kde.resource_class, ["Code"]);
        assert_eq!(sheet.colors.highlight, Some(Color([0xff, 0xd2, 0x3f])));
        assert_eq!(sheet.colors.normal, None);
        let shortcuts = &sheet.sections[0].shortcuts;
        assert_eq!(shortcuts[0].keys, Keys::Same(text("Ctrl+Shift+P")));
        assert!(shortcuts[0].highlight);
        assert_eq!(
            shortcuts[0].description.as_deref(),
            Some("Run any command by name.")
        );
        assert_eq!(shortcuts[1].keys.on(System::Kde), Some("Ctrl+Shift+I"));
        assert_eq!(shortcuts[1].keys.on(System::Windows), Some("Shift+Alt+F"));
        assert!(!shortcuts[1].highlight);
    }

    #[test]
    fn a_system_cheat_sheet_parses() {
        let sheet = parse(
            "format: 1\nname: KDE Plasma\nsystem: kde\nsections:\n  - name: Windows\n    shortcuts:\n      - {keys: Meta+Up, title: Maximize}\n",
        )
        .expect("valid");
        assert_eq!(sheet.target, Target::System(System::Kde));
    }

    #[test]
    fn per_system_keys_may_leave_a_system_out() {
        let sheet = parse(
            "format: 1\nname: A\nmatch: {kde: {desktop_file: [a]}}\nsections:\n  - name: S\n    shortcuts:\n      - keys: {windows: Win+E}\n        title: Explorer\n",
        )
        .expect("valid");
        let keys = &sheet.sections[0].shortcuts[0].keys;
        assert_eq!(keys.on(System::Windows), Some("Win+E"));
        assert_eq!(keys.on(System::Kde), None);
    }

    #[test]
    fn an_unknown_field_is_an_error_at_its_line_and_column() {
        let e = error(
            "format: 1\nname: A\nsections:\n  - name: S\n    colour: red\n    shortcuts: []\n",
        );
        assert_eq!(e.location, Some((5, 5)));
        assert!(
            e.message.contains("unknown field `colour`"),
            "{}",
            e.message
        );
    }

    #[test]
    fn an_unknown_field_inside_per_system_keys_is_an_error() {
        let e = error(
            "format: 1\nname: A\nsections:\n  - name: S\n    shortcuts:\n      - keys: {linux: Ctrl+A}\n        title: T\n",
        );
        assert!(e.message.contains("unknown field `linux`"), "{}", e.message);
    }

    #[test]
    fn per_system_keys_need_at_least_one_system() {
        let e = error(
            "format: 1\nname: A\nsections:\n  - name: S\n    shortcuts:\n      - keys: {}\n        title: T\n",
        );
        assert!(e.message.contains("no key combination"), "{}", e.message);
    }

    #[test]
    fn another_format_is_an_error() {
        let e = error("format: 2\nname: A\nsections: []\n");
        assert_eq!(e.location, Some((1, 9)));
        assert!(e.message.contains("unsupported format 2"), "{}", e.message);
    }

    #[test]
    fn a_missing_field_is_an_error() {
        let e = error("format: 1\nname: A\n");
        assert!(
            e.message.contains("missing field `sections`"),
            "{}",
            e.message
        );
    }

    #[test]
    fn empty_keys_are_an_error() {
        let e = error(
            "format: 1\nname: A\nsections:\n  - name: S\n    shortcuts:\n      - keys: \"\"\n        title: T\n",
        );
        assert_eq!(e.location.map(|(line, _)| line), Some(6));
        assert!(e.message.contains("empty key combination"), "{}", e.message);
    }

    #[test]
    fn a_colour_must_be_rrggbb() {
        let e = error("format: 1\nname: A\ncolors:\n  outline: \"#fff\"\nsections: []\n");
        assert_eq!(e.location.map(|(line, _)| line), Some(4));
        assert!(e.message.contains("expected #rrggbb"), "{}", e.message);
    }

    #[test]
    fn the_committed_schema_is_up_to_date() {
        crate::schema_files::assert_up_to_date::<CheatSheet>(
            "cheat-sheet.schema.json",
            "Hotkey Overlay cheat sheet",
        );
    }

    #[test]
    fn every_example_in_the_format_document_parses() {
        for example in crate::schema_files::yaml_examples("cheat-sheet-format.md") {
            if let Err(e) = parse(&example) {
                panic!(
                    "{}
{example}",
                    e.detail
                );
            }
        }
    }

    const SECTIONS: &str =
        "sections:\n  - name: S\n    shortcuts:\n      - {keys: Ctrl+A, title: All}\n";

    #[test]
    fn match_and_system_together_are_an_error() {
        let e = error(&format!(
            "format: 1\nname: A\nsystem: kde\nmatch:\n  kde:\n    desktop_file: [a]\n{SECTIONS}"
        ));
        assert!(
            e.message.contains("both `match` and `system`"),
            "{}",
            e.message
        );
    }

    #[test]
    fn neither_match_nor_system_is_an_error() {
        let e = error(&format!("format: 1\nname: A\n{SECTIONS}"));
        assert!(e.message.contains("`match` or `system`"), "{}", e.message);
    }

    #[test]
    fn a_system_cheat_sheet_cannot_have_keys_per_system() {
        let e = error(
            "format: 1\nname: A\nsystem: kde\nsections:\n  - name: S\n    shortcuts:\n      - keys: {kde: Meta+Up}\n        title: Maximize\n",
        );
        assert!(e.message.contains("plain string"), "{}", e.message);
    }

    #[test]
    fn title_without_a_key_of_the_same_system_is_an_error() {
        let e = error(&format!(
            "format: 1\nname: A\nmatch:\n  windows:\n    exe: [a.exe]\n  kde:\n    title: [Gmail]\n{SECTIONS}"
        ));
        assert!(
            e.message
                .contains("`title` needs `desktop_file` or `resource_class`"),
            "{}",
            e.message
        );
        let e = error(&format!(
            "format: 1\nname: A\nmatch:\n  windows:\n    exe: []\n    title: [Gmail]\n{SECTIONS}"
        ));
        assert!(
            e.message.contains("`title` needs `exe` or `aumid`"),
            "{}",
            e.message
        );
    }

    #[test]
    fn an_empty_part_of_the_title_is_an_error() {
        let e = error(&format!(
            "format: 1\nname: A\nmatch:\n  kde:\n    desktop_file: [a]\n    title: [\"\"]\n{SECTIONS}"
        ));
        assert!(e.message.contains("empty text"), "{}", e.message);
    }

    #[test]
    fn broken_yaml_is_an_error() {
        let e = error("format: 1\nname: [A\n");
        assert!(e.location.is_some());
    }
}
