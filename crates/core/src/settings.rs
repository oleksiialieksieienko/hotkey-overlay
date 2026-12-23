//! The Settings file: one person's own preferences, `settings.yaml` in the
//! configuration folder. The file is optional and so is each field in it.
//!
//! The doc comments of the types below become the descriptions in
//! `schema/settings.schema.json`, so they are written for the person, or the
//! AI, who writes the file.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use serde::Deserialize;
use serde::de::{self, Deserializer};

#[cfg(test)]
use crate::cheat_sheet::Color;
use crate::cheat_sheet::{Colors, Format, ParseError, parse_yaml};
use crate::library::{LoadError, read_text};

/// Checked Settings, with the defaults filled in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "SettingsFile")]
pub struct Settings {
    /// Whether a short tap of a Peek key keeps the Overlay shown until the next tap.
    pub allow_toggle: bool,
    /// The narrowest free strip beside the active window, in percent of the
    /// screen width, that the Overlay goes into; otherwise it covers the screen.
    pub min_side_percent: u32,
    /// The base font size in logical pixels.
    pub font_size: u32,
    /// Colours of the Overlay; a Cheat sheet can replace each one for its App.
    pub colors: Colors,
    /// The Peek key and the System peek key on Windows.
    pub windows: WindowsKeys,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            allow_toggle: false,
            min_side_percent: 33,
            font_size: 17,
            colors: Colors::default(),
            windows: WindowsKeys::default(),
        }
    }
}

/// Settings of Hotkey Overlay, shared by Windows and KDE Plasma. Every field
/// except `format` is optional: a field left out keeps its default.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    /// Version of this file format. Always 1.
    format: Format,
    /// `true` lets a short tap of the Peek key or the System peek key keep the
    /// Overlay shown until the next tap. Default `false`.
    allow_toggle: Option<bool>,
    /// The narrowest free strip beside the active window, in percent of the
    /// screen width, that the Overlay goes into on a single monitor; with a
    /// narrower strip it covers the whole screen. `0` puts it beside the window
    /// whenever there is any room, `100` always covers the screen. Default `33`.
    min_side_percent: Option<Percent>,
    /// The base font size in logical pixels, from 10 to 48; the other sizes
    /// follow from it. Default `17`.
    font_size: Option<FontSize>,
    /// Colours of the Overlay, each optional. `colors` in a Cheat sheet
    /// replaces them while its App is active.
    #[serde(default)]
    colors: Colors,
    /// The Peek key and the System peek key on Windows. On KDE Plasma the keys
    /// are set in System Settings → Shortcuts instead.
    #[serde(default)]
    windows: WindowsKeys,
}

impl From<SettingsFile> for Settings {
    fn from(file: SettingsFile) -> Self {
        let SettingsFile {
            format: Format,
            allow_toggle,
            min_side_percent,
            font_size,
            colors,
            windows,
        } = file;
        let default = Settings::default();
        Settings {
            allow_toggle: allow_toggle.unwrap_or(default.allow_toggle),
            min_side_percent: min_side_percent.map_or(default.min_side_percent, |p| p.0),
            font_size: font_size.map_or(default.font_size, |s| s.0),
            colors,
            windows,
        }
    }
}

/// A whole number from 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Percent(u32);

/// A font size: a whole number of logical pixels from 10 to 48.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FontSize(u32);

/// The Peek key and the System peek key on Windows, checked to differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "WindowsKeysFile")]
pub struct WindowsKeys {
    pub peek_key: KeyCombination,
    pub system_peek_key: KeyCombination,
}

impl Default for WindowsKeys {
    fn default() -> Self {
        let scroll_lock = KeyCombination {
            modifiers: Modifiers::default(),
            key: Key::ScrollLock,
        };
        Self {
            peek_key: scroll_lock,
            system_peek_key: KeyCombination {
                modifiers: Modifiers {
                    shift: true,
                    ..Modifiers::default()
                },
                ..scroll_lock
            },
        }
    }
}

/// The keys that show the Overlay on Windows, written as `Ctrl+Shift+F12`:
/// zero or more modifiers from `Ctrl`, `Alt`, `Shift` and `Win`, in that
/// order, then exactly one key, joined by `+`. The two keys must differ.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct WindowsKeysFile {
    /// Shows the Cheat sheet of the active App. Default `ScrollLock`.
    peek_key: Option<KeyCombination>,
    /// Shows the System cheat sheet. Default `Shift+ScrollLock`.
    system_peek_key: Option<KeyCombination>,
}

impl TryFrom<WindowsKeysFile> for WindowsKeys {
    type Error = String;

    fn try_from(file: WindowsKeysFile) -> Result<Self, String> {
        let default = WindowsKeys::default();
        let keys = WindowsKeys {
            peek_key: file.peek_key.unwrap_or(default.peek_key),
            system_peek_key: file.system_peek_key.unwrap_or(default.system_peek_key),
        };
        if keys.peek_key == keys.system_peek_key {
            return Err(format!(
                "`peek_key` and `system_peek_key` are both {}: give them different keys",
                keys.peek_key
            ));
        }
        Ok(keys)
    }
}

/// Modifiers held together with the key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

/// The modifier names, in the order they are written.
const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Win"];

impl Modifiers {
    fn flag(&mut self, name: &str) -> Option<&mut bool> {
        match name {
            "Ctrl" => Some(&mut self.ctrl),
            "Alt" => Some(&mut self.alt),
            "Shift" => Some(&mut self.shift),
            "Win" => Some(&mut self.win),
            _ => None,
        }
    }
}

/// A key that can be the Peek key or the System peek key on Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// `A` to `Z`.
    Letter(char),
    /// `0` to `9` above the letters.
    Digit(u8),
    /// `F1` to `F24`.
    F(u8),
    Esc,
    Tab,
    Space,
    Enter,
    Backspace,
    Insert,
    Delete,
    Home,
    End,
    PgUp,
    PgDn,
    Up,
    Down,
    Left,
    Right,
    PrintScreen,
    ScrollLock,
    Pause,
    CapsLock,
    NumLock,
}

/// The keys with a name of their own, as they are written.
const NAMED_KEYS: [(&str, Key); 20] = [
    ("Esc", Key::Esc),
    ("Tab", Key::Tab),
    ("Space", Key::Space),
    ("Enter", Key::Enter),
    ("Backspace", Key::Backspace),
    ("Insert", Key::Insert),
    ("Delete", Key::Delete),
    ("Home", Key::Home),
    ("End", Key::End),
    ("PgUp", Key::PgUp),
    ("PgDn", Key::PgDn),
    ("Up", Key::Up),
    ("Down", Key::Down),
    ("Left", Key::Left),
    ("Right", Key::Right),
    ("PrintScreen", Key::PrintScreen),
    ("ScrollLock", Key::ScrollLock),
    ("Pause", Key::Pause),
    ("CapsLock", Key::CapsLock),
    ("NumLock", Key::NumLock),
];

impl FromStr for Key {
    type Err = ();

    fn from_str(name: &str) -> Result<Self, ()> {
        if let Some((_, key)) = NAMED_KEYS.iter().find(|(n, _)| *n == name) {
            return Ok(*key);
        }
        let mut chars = name.chars();
        match (chars.next(), chars.next()) {
            (Some(c @ 'A'..='Z'), None) => return Ok(Key::Letter(c)),
            (Some(c @ '0'..='9'), None) => return Ok(Key::Digit(c as u8 - b'0')),
            _ => {}
        }
        // `F` and a number from 1 to 24, without a leading zero.
        let number = name.strip_prefix('F').ok_or(())?;
        match number.parse::<u8>() {
            Ok(n @ 1..=24) if !number.starts_with('0') => Ok(Key::F(n)),
            _ => Err(()),
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Letter(c) => write!(f, "{c}"),
            Key::Digit(d) => write!(f, "{d}"),
            Key::F(n) => write!(f, "F{n}"),
            named => {
                let (name, _) = NAMED_KEYS
                    .iter()
                    .find(|(_, key)| key == named)
                    .expect("every other key has a name");
                f.write_str(name)
            }
        }
    }
}

/// A key combination on Windows: zero or more modifiers in the order
/// `Ctrl+Alt+Shift+Win`, then exactly one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyCombination {
    pub modifiers: Modifiers,
    pub key: Key,
}

impl FromStr for KeyCombination {
    type Err = String;

    /// Reads `Ctrl+Shift+F12`: modifiers from `Ctrl`, `Alt`, `Shift` and `Win`,
    /// each at most once and in that order, then one key, all joined by `+`.
    /// Names are case-sensitive.
    fn from_str(text: &str) -> Result<Self, String> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let last = parts.pop().expect("split gives at least one part");
        let mut modifiers = Modifiers::default();
        // Where in `MODIFIERS` the next modifier may start.
        let mut next = 0;
        for part in parts {
            let index = MODIFIERS.iter().position(|m| *m == part).ok_or_else(|| {
                format!("`{part}` is not a modifier: before the key write Ctrl, Alt, Shift or Win")
            })?;
            if index < next {
                return Err(format!(
                    "`{part}` twice or out of order in {text:?}: write modifiers in the order Ctrl+Alt+Shift+Win"
                ));
            }
            next = index + 1;
            *modifiers.flag(part).expect("a modifier") = true;
        }
        if last.is_empty() || Modifiers::default().flag(last).is_some() {
            return Err(format!(
                "{text:?} needs one key after the modifiers, for example ScrollLock"
            ));
        }
        let key = last.parse().map_err(|()| format!("unknown key `{last}`"))?;
        Ok(KeyCombination { modifiers, key })
    }
}

impl fmt::Display for KeyCombination {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Modifiers {
            ctrl,
            alt,
            shift,
            win,
        } = self.modifiers;
        for (held, name) in [ctrl, alt, shift, win].into_iter().zip(MODIFIERS) {
            if held {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.key)
    }
}

impl<'de> Deserialize<'de> for KeyCombination {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(de::Error::custom)
    }
}

/// Reads a whole number from `min` to `max`, explaining any other number.
fn whole_number<'de, D: Deserializer<'de>>(
    deserializer: D,
    field: &str,
    min: u32,
    max: u32,
) -> Result<u32, D::Error> {
    let number = f64::deserialize(deserializer)?;
    if number.fract() == 0.0 && (f64::from(min)..=f64::from(max)).contains(&number) {
        return Ok(number as u32);
    }
    Err(de::Error::custom(format!(
        "{field} {number} is out of range, expected a whole number from {min} to {max}"
    )))
}

impl<'de> Deserialize<'de> for Percent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        whole_number(deserializer, "min_side_percent", 0, 100).map(Percent)
    }
}

impl<'de> Deserialize<'de> for FontSize {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        whole_number(deserializer, "font_size", 10, 48).map(FontSize)
    }
}

/// Reads the text of a Settings file. An empty file gives the defaults.
pub fn parse_settings(yaml: &str) -> Result<Settings, ParseError> {
    Ok(parse_yaml::<Option<Settings>>(yaml)?.unwrap_or_default())
}

/// The Settings file inside the configuration folder.
pub(crate) const SETTINGS: &str = "settings.yaml";

/// The Settings to use, and why the file could not be used, if it could not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedSettings {
    pub settings: Settings,
    pub error: Option<LoadError>,
}

/// Reads `settings.yaml` in `config_dir`. A missing or empty file gives the
/// defaults; so does an invalid one, together with its first problem, which is logged.
pub fn load_settings(config_dir: &Path) -> LoadedSettings {
    load_settings_remembering(config_dir, &mut None)
}

/// Like [`load_settings`], but an invalid file gives `last_valid`, if there is
/// one, instead of the defaults; `last_valid` is then updated: it keeps the
/// file read now if it is valid, and is forgotten if the file is gone.
pub(crate) fn load_settings_remembering(
    config_dir: &Path,
    last_valid: &mut Option<Settings>,
) -> LoadedSettings {
    let parsed = read_text(&config_dir.join(SETTINGS), SETTINGS).and_then(|text| {
        let Some(text) = text else {
            return Ok(None);
        };
        parse_settings(&text).map(Some).map_err(|e| {
            log::warn!("{SETTINGS}: {}", e.detail);
            LoadError {
                path: SETTINGS.to_owned(),
                location: e.location,
                message: e.message,
            }
        })
    });
    match parsed {
        Ok(settings) => {
            log::debug!("Settings: {settings:?}");
            last_valid.clone_from(&settings);
            LoadedSettings {
                settings: settings.unwrap_or_default(),
                error: None,
            }
        }
        Err(error) => {
            log::warn!("{error}");
            match last_valid {
                Some(_) => log::warn!("Using the last valid version of {SETTINGS}"),
                None => log::warn!("Using the default settings"),
            }
            LoadedSettings {
                settings: last_valid.clone().unwrap_or_default(),
                error: Some(error),
            }
        }
    }
}

/// The regular expression of a key combination for the schema: modifiers,
/// then exactly one key from the fixed list of names.
#[cfg(test)]
fn key_combination_pattern() -> String {
    let letters = ('A'..='Z').map(String::from);
    let digits = (0..=9).map(|d| d.to_string());
    let f_keys = (1..=24).map(|n| format!("F{n}"));
    let named = NAMED_KEYS.iter().map(|(name, _)| name.to_string());
    let keys: Vec<String> = letters.chain(digits).chain(f_keys).chain(named).collect();
    let modifiers: String = MODIFIERS.iter().map(|m| format!("({m}\\+)?")).collect();
    format!("^{modifiers}({})$", keys.join("|"))
}

/// Hand-written schemas of the types whose YAML form differs from their Rust form.
#[cfg(test)]
mod schema {
    use std::borrow::Cow;

    use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

    use super::*;

    /// Settings are checked after reading, so their schema is that of the file.
    impl JsonSchema for Settings {
        fn schema_name() -> Cow<'static, str> {
            SettingsFile::schema_name()
        }
        fn json_schema(generator: &mut SchemaGenerator) -> Schema {
            SettingsFile::json_schema(generator)
        }
    }

    impl JsonSchema for WindowsKeys {
        fn schema_name() -> Cow<'static, str> {
            WindowsKeysFile::schema_name()
        }
        fn json_schema(generator: &mut SchemaGenerator) -> Schema {
            WindowsKeysFile::json_schema(generator)
        }
    }

    impl JsonSchema for KeyCombination {
        fn schema_name() -> Cow<'static, str> {
            "KeyCombination".into()
        }
        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "type": "string", "pattern": key_combination_pattern() })
        }
    }

    impl JsonSchema for Percent {
        fn inline_schema() -> bool {
            true
        }
        fn schema_name() -> Cow<'static, str> {
            "Percent".into()
        }
        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "type": "integer", "minimum": 0, "maximum": 100 })
        }
    }

    impl JsonSchema for FontSize {
        fn inline_schema() -> bool {
            true
        }
        fn schema_name() -> Cow<'static, str> {
            "FontSize".into()
        }
        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "type": "integer", "minimum": 10, "maximum": 48 })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r##"
format: 1
allow_toggle: true
min_side_percent: 25
font_size: 20
colors:
  normal: "#eeeeee"
  outline: "#101010"
windows:
  peek_key: F12
  system_peek_key: Ctrl+F12
"##;

    fn error(yaml: &str) -> ParseError {
        parse_settings(yaml).expect_err("the file is invalid")
    }

    #[test]
    fn every_field_is_read() {
        let settings = parse_settings(EXAMPLE).expect("valid");
        assert_eq!(
            settings,
            Settings {
                allow_toggle: true,
                min_side_percent: 25,
                font_size: 20,
                colors: Colors {
                    normal: Some(Color([0xee, 0xee, 0xee])),
                    highlight: None,
                    outline: Some(Color([0x10, 0x10, 0x10])),
                },
                windows: WindowsKeys {
                    peek_key: "F12".parse().unwrap(),
                    system_peek_key: "Ctrl+F12".parse().unwrap(),
                },
            }
        );
    }

    #[test]
    fn the_defaults_are_those_of_the_settings_decision() {
        assert_eq!(
            Settings::default(),
            Settings {
                allow_toggle: false,
                min_side_percent: 33,
                font_size: 17,
                colors: Colors::default(),
                windows: WindowsKeys {
                    peek_key: KeyCombination {
                        modifiers: Modifiers::default(),
                        key: Key::ScrollLock,
                    },
                    system_peek_key: KeyCombination {
                        modifiers: Modifiers {
                            shift: true,
                            ..Modifiers::default()
                        },
                        key: Key::ScrollLock,
                    },
                },
            }
        );
    }

    #[test]
    fn a_field_left_out_keeps_its_default() {
        let settings = parse_settings("format: 1\nwindows:\n  peek_key: F9\n").expect("valid");
        assert_eq!(
            settings,
            Settings {
                windows: WindowsKeys {
                    peek_key: "F9".parse().unwrap(),
                    ..Settings::default().windows
                },
                ..Settings::default()
            }
        );
    }

    #[test]
    fn a_bad_key_combination_is_an_error_at_its_line() {
        let e = error("format: 1\nwindows:\n  system_peek_key: Ctrl+Shift\n");
        assert_eq!(e.location.map(|(line, _)| line), Some(3));
        assert!(e.message.contains("needs one key"), "{}", e.message);
    }

    #[test]
    fn the_same_key_for_both_peek_keys_is_an_error() {
        let e = error("format: 1\nwindows:\n  peek_key: Shift+ScrollLock\n");
        assert!(
            e.message
                .contains("`peek_key` and `system_peek_key` are both Shift+ScrollLock"),
            "{}",
            e.message
        );
    }

    #[test]
    fn font_size_and_min_side_percent_are_whole_numbers_in_range() {
        for (text, message) in [
            ("font_size: 9", "font_size 9 is out of range"),
            ("font_size: 49", "font_size 49 is out of range"),
            ("font_size: 17.5", "font_size 17.5 is out of range"),
            (
                "min_side_percent: 101",
                "min_side_percent 101 is out of range",
            ),
            (
                "min_side_percent: -1",
                "min_side_percent -1 is out of range",
            ),
        ] {
            let e = error(&format!("format: 1\n{text}\n"));
            assert_eq!(e.location.map(|(line, _)| line), Some(2), "{text}");
            assert!(e.message.contains(message), "{text}: {}", e.message);
        }
        for text in [
            "font_size: 10",
            "font_size: 48",
            "min_side_percent: 0",
            "min_side_percent: 100",
        ] {
            parse_settings(&format!("format: 1\n{text}\n")).expect(text);
        }
    }

    #[test]
    fn a_file_with_fields_needs_format_1() {
        let e = error("font_size: 20\n");
        assert!(
            e.message.contains("missing field `format`"),
            "{}",
            e.message
        );
        let e = error("format: 2\n");
        assert!(e.message.contains("unsupported format 2"), "{}", e.message);
    }

    #[test]
    fn a_kde_block_is_an_error() {
        let e = error("format: 1\nkde:\n  peek_key: Pause\n");
        assert_eq!(e.location.map(|(line, _)| line), Some(2));
        assert!(e.message.contains("unknown field `kde`"), "{}", e.message);
    }

    fn loaded(text: Option<&[u8]>) -> LoadedSettings {
        let dir = tempfile::tempdir().unwrap();
        if let Some(text) = text {
            std::fs::write(dir.path().join("settings.yaml"), text).unwrap();
        }
        load_settings(dir.path())
    }

    #[test]
    fn a_missing_or_empty_file_gives_the_defaults_without_an_error() {
        for text in [None, Some(&b""[..])] {
            assert_eq!(
                loaded(text),
                LoadedSettings {
                    settings: Settings::default(),
                    error: None,
                }
            );
        }
    }

    #[test]
    fn a_valid_file_is_loaded() {
        let loaded = loaded(Some(b"format: 1\nfont_size: 24\n"));
        assert_eq!(loaded.settings.font_size, 24);
        assert_eq!(loaded.error, None);
    }

    #[test]
    fn an_invalid_file_gives_the_defaults_and_its_first_error() {
        let loaded = loaded(Some(b"format: 1\nfont_size: 20\ncolour: red\n"));
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(
            loaded.error.map(|e| e.to_string()).as_deref(),
            Some(
                "settings.yaml:3:1 — unknown field `colour`, expected one of `format`, `allow_toggle`, `min_side_percent`, `font_size`, `colors`, `windows`"
            )
        );
    }

    #[test]
    fn a_file_that_is_not_utf8_gives_the_defaults_and_an_error() {
        let loaded = loaded(Some(&[0xff, 0xfe]));
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(
            loaded.error.map(|e| e.to_string()).as_deref(),
            Some("settings.yaml — not UTF-8 text")
        );
    }

    #[test]
    fn the_committed_schema_is_up_to_date() {
        crate::schema_files::assert_up_to_date::<Settings>(
            "settings.schema.json",
            "Hotkey Overlay settings",
        );
    }

    #[test]
    fn every_example_in_the_format_document_parses() {
        for example in crate::schema_files::yaml_examples("settings-format.md") {
            if let Err(e) = parse_settings(&example) {
                panic!(
                    "{}
{example}",
                    e.detail
                );
            }
        }
    }

    /// The pattern of a key combination in the schema accepts what the program accepts.
    #[test]
    fn the_schema_pattern_of_a_key_combination_agrees_with_the_parser() {
        let pattern = key_combination_pattern();
        for text in [
            "ScrollLock",
            "Shift+ScrollLock",
            "Ctrl+Alt+Shift+Win+F24",
            "Win+Q",
            "Alt+7",
            "F1",
            "PgDn",
        ] {
            assert!(text.parse::<KeyCombination>().is_ok(), "{text}");
            assert!(matches(&pattern, text), "{pattern} rejects {text}");
        }
        for text in [
            "Ctrl+Shift",
            "F25",
            "F0",
            "F01",
            "Ctrl+Ctrl+A",
            "Shift+Ctrl+A",
            "ctrl+A",
            "A+B",
            "Scrolllock",
            "Ctrl + A",
            "",
        ] {
            assert!(text.parse::<KeyCombination>().is_err(), "{text}");
            assert!(!matches(&pattern, text), "{pattern} accepts {text}");
        }
    }

    fn matches(pattern: &str, text: &str) -> bool {
        regex::Regex::new(pattern).unwrap().is_match(text)
    }

    #[test]
    fn a_key_combination_is_modifiers_then_one_key() {
        let combo: KeyCombination = "Ctrl+Shift+F12".parse().expect("valid");
        assert_eq!(
            combo,
            KeyCombination {
                modifiers: Modifiers {
                    ctrl: true,
                    shift: true,
                    ..Modifiers::default()
                },
                key: Key::F(12),
            }
        );
        assert_eq!(combo.to_string(), "Ctrl+Shift+F12");
        let combo: KeyCombination = "ScrollLock".parse().expect("valid");
        assert_eq!(
            (combo.modifiers, combo.key),
            (Modifiers::default(), Key::ScrollLock)
        );
        assert_eq!(
            "Alt+Win+Q".parse::<KeyCombination>().unwrap().to_string(),
            "Alt+Win+Q"
        );
        assert_eq!("Pause".parse::<KeyCombination>().unwrap().key, Key::Pause);
        assert_eq!(
            "Shift+7".parse::<KeyCombination>().unwrap().key,
            Key::Digit(7)
        );
    }

    #[test]
    fn a_key_combination_without_a_key_is_an_error() {
        for text in ["Ctrl+Shift", "Win", "", "Ctrl+"] {
            let e = text.parse::<KeyCombination>().expect_err(text);
            assert!(e.contains("needs one key"), "{text:?}: {e}");
        }
    }

    #[test]
    fn an_unknown_key_or_a_second_key_is_an_error() {
        for (text, message) in [
            ("Ctrl+Scrolllock", "unknown key `Scrolllock`"),
            ("F25", "unknown key `F25`"),
            ("ctrl+A", "`ctrl` is not a modifier"),
            ("A+B", "`A` is not a modifier"),
            ("Ctrl+Ctrl+A", "`Ctrl` twice or out of order"),
            ("Win+Alt+Q", "`Alt` twice or out of order"),
            ("Ctrl + A", "`Ctrl ` is not a modifier"),
        ] {
            let e = text.parse::<KeyCombination>().expect_err(text);
            assert!(e.contains(message), "{text:?}: {e}");
        }
    }

    #[test]
    fn an_empty_file_gives_the_defaults() {
        for text in ["", "\n", "# only a comment\n"] {
            let settings = parse_settings(text).expect("valid");
            assert_eq!(settings.font_size, 17, "{text:?}");
        }
    }
}
