//! Platform-independent core of Hotkey Overlay.
//!
//! The core is a state machine. A platform backend feeds it [`Event`]s (Peek key
//! pressed or released, the screen locked, the list of monitors, the active
//! App, the Cheat sheets and the Settings read from files) and carries out the
//! [`Command`] it returns: show a ready RGBA buffer on monitor M in rectangle
//! R, or hide it.
//! The core has no system dependencies, so all of its logic is tested without
//! windows.

mod cheat_sheet;
mod config;
mod layout;
mod library;
mod render;
#[cfg(test)]
mod schema_files;
mod settings;

use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub use cheat_sheet::{CheatSheet, Fit, Keys, ParseError, System, Target, parse};
pub use config::ConfigFolder;
pub use layout::{Content, Palette, Rgb, SectionView, ShortcutView};
pub use library::{Found, Library, LoadError, error_line};
pub use render::{Image, Renderer};
pub use settings::{
    Key, KeyCombination, LoadedSettings, Modifiers, Settings, WindowsKeys, load_settings,
    parse_settings,
};

/// The System cheat sheets that come with the program, by file name, embedded
/// so that `install` can copy them into a new configuration folder (not yet done).
pub const SYSTEM_CHEAT_SHEETS: [(&str, &str); 2] = [
    (
        "system-kde.yaml",
        include_str!("../../../cheat-sheets/system-kde.yaml"),
    ),
    (
        "system-windows.yaml",
        include_str!("../../../cheat-sheets/system-windows.yaml"),
    ),
];

/// Stands for an empty field in the App id.
const EMPTY_FIELD: &str = "—";

/// Identifies a monitor for the platform. On KDE it is the `wl_output` global name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MonitorId(pub u32);

/// A monitor as the platform reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub id: MonitorId,
    /// Logical width in pixels.
    pub width: u32,
    /// Logical height in pixels.
    pub height: u32,
    /// Integer scale: physical pixels per logical pixel.
    pub scale: u32,
}

/// A rectangle in logical pixels, relative to the top-left corner of its monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// What identifies an App on one operating system; Cheat sheets match these keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppKeys {
    /// KDE Plasma: KWin's `desktopFileName` and `resourceClass` of the window.
    Kde {
        desktop_file: String,
        resource_class: String,
    },
}

/// Where the active window is, in logical pixels of the global desktop space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowGeometry {
    /// The monitor the window is on, if the platform knows it.
    pub monitor: Option<MonitorId>,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The active window as the platform reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindow {
    pub keys: AppKeys,
    pub title: String,
    pub geometry: WindowGeometry,
}

impl AppKeys {
    /// The operating system these keys come from.
    pub fn system(&self) -> System {
        match self {
            AppKeys::Kde { .. } => System::Kde,
        }
    }
}

impl ActiveWindow {
    /// Whether the window belongs to the shell of the operating system: the
    /// state "no App", in which the Overlay shows the System cheat sheet.
    /// On KDE this is `plasmashell`, the desktop and the panels.
    pub fn is_shell(&self) -> bool {
        match &self.keys {
            AppKeys::Kde {
                desktop_file,
                resource_class,
            } => {
                desktop_file.eq_ignore_ascii_case("org.kde.plasmashell")
                    || resource_class.eq_ignore_ascii_case("plasmashell")
            }
        }
    }

    /// The App id as the Overlay shows it: `desktop_file · resource_class · title` on KDE.
    pub fn app_id(&self) -> String {
        let field = |s: &str| {
            if s.is_empty() {
                EMPTY_FIELD.to_owned()
            } else {
                s.to_owned()
            }
        };
        let fields = match &self.keys {
            AppKeys::Kde {
                desktop_file,
                resource_class,
            } => [
                field(desktop_file),
                field(resource_class),
                field(&self.title),
            ],
        };
        fields.join(" · ")
    }
}

/// Input from the platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    PeekPressed,
    PeekReleased,
    SystemPeekPressed,
    SystemPeekReleased,
    /// The full current list of monitors, replacing the previous one.
    MonitorsChanged(Vec<Monitor>),
    /// The active window or its title changed; `None` when no window is active.
    AppChanged(Option<ActiveWindow>),
    /// The Cheat sheets were read again, replacing the previous ones.
    CheatSheetsLoaded(Library),
    /// The Settings were read again, replacing the previous ones.
    SettingsLoaded(LoadedSettings),
    /// The screen got locked: the Overlay hides, and the keys held or toggled on are forgotten.
    ScreenLocked,
}

/// What the core wants on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub monitor: MonitorId,
    /// Where the buffer goes, in logical pixels.
    pub rect: Rect,
    /// Physical pixels per logical pixel; `image` is `rect` × `scale` in size.
    pub scale: u32,
    pub image: Rc<Image>,
}

/// Output to the platform.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Show(Frame),
    Hide,
}

/// The two keys that show the Overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PeekKey {
    /// Shows the Cheat sheet of the active App.
    App,
    /// Shows the System cheat sheet.
    System,
}

/// How short a press has to be to count as a tap, which, when toggling is
/// allowed, keeps the Overlay shown after the key goes up.
const LONGEST_TAP: Duration = Duration::from_millis(300);

/// A Peek key held down.
#[derive(Debug, Clone, Copy)]
struct Press {
    key: PeekKey,
    at: Instant,
    /// Whether a tap toggles the Overlay on: not when this press toggles it off.
    toggles_on: bool,
}

/// The content laid out and rendered for one monitor.
struct Rendered {
    /// Width, height and scale of the monitor it was laid out for.
    monitor: (u32, u32, u32),
    rect: Rect,
    image: Rc<Image>,
}

/// The state machine.
pub struct Core {
    renderer: Renderer,
    /// The operating system the program runs on.
    system: System,
    window: Option<ActiveWindow>,
    library: Library,
    settings: LoadedSettings,
    /// The keys held down, in the order they were pressed: the last one decides
    /// what the Overlay shows.
    held: Vec<Press>,
    /// The key whose tap toggled the Overlay on, when toggling is allowed.
    toggled: Option<PeekKey>,
    /// What the Overlay shows for the last held key, else the one toggled on, `window` and `library`;
    /// with no key held, what the Peek key would show.
    content: Content,
    /// The conflicts between Cheat sheets already logged for the current
    /// library, so that each is logged once.
    logged_conflicts: HashSet<String>,
    monitors: Vec<Monitor>,
    visible: bool,
    /// The content as last rendered.
    rendered: Option<Rendered>,
}

impl Core {
    /// A core for the operating system `system`, whose System cheat sheet it shows.
    pub fn new(system: System) -> Self {
        let mut core = Self {
            renderer: Renderer::new(),
            system,
            window: None,
            library: Library::default(),
            settings: LoadedSettings::default(),
            held: Vec::new(),
            toggled: None,
            content: Content::default(),
            logged_conflicts: HashSet::new(),
            monitors: Vec::new(),
            visible: false,
            rendered: None,
        };
        core.recompute_content();
        core
    }

    /// Feeds one event in, as it happens now; returns what the platform has to
    /// do, if anything.
    pub fn handle(&mut self, event: Event) -> Option<Command> {
        self.handle_at(event, Instant::now())
    }

    /// Feeds in one event that happened at `now`: the time tells a tap of a
    /// Peek key from holding it.
    pub fn handle_at(&mut self, event: Event, now: Instant) -> Option<Command> {
        match event {
            Event::PeekPressed => self.press(PeekKey::App, now),
            Event::PeekReleased => self.release(PeekKey::App, now),
            Event::SystemPeekPressed => self.press(PeekKey::System, now),
            Event::SystemPeekReleased => self.release(PeekKey::System, now),
            Event::ScreenLocked => self.forget_keys_and_hide(),
            Event::MonitorsChanged(monitors) => {
                log::debug!("Monitors: {monitors:?}");
                self.monitors = monitors;
                // Render ahead, so that the Peek key only has to attach a buffer.
                let frame = self.frame();
                self.redraw(frame)
            }
            Event::AppChanged(window) => {
                log::debug!("Active window: {window:?}");
                self.window = window;
                self.refresh()
            }
            Event::CheatSheetsLoaded(library) => {
                self.library = library;
                self.logged_conflicts.clear();
                self.refresh()
            }
            Event::SettingsLoaded(settings) => {
                let resized = settings.settings.font_size != self.settings.settings.font_size;
                self.settings = settings;
                if !self.settings.settings.allow_toggle && self.toggled.take().is_some() {
                    // Without toggling only holding shows the Overlay.
                    self.rendered = None;
                    if self.held.is_empty() {
                        return self.hide();
                    }
                }
                let changed = self.recompute_content();
                if !changed && !resized {
                    return None;
                }
                // The font size is not part of the content: lay it out again.
                self.rendered = None;
                let frame = if self.visible { self.frame() } else { None };
                self.redraw(frame)
            }
        }
    }

    /// Shows what `key` shows; of two held keys, the one pressed later wins.
    fn press(&mut self, key: PeekKey, now: Instant) -> Option<Command> {
        if self.held.iter().any(|p| p.key == key) {
            // Key repeat or a lost release: already held.
            return None;
        }
        // Pressing the key toggled on again hides the Overlay when it goes up.
        let toggles_off = self.toggled.take_if(|k| *k == key).is_some();
        self.held.push(Press {
            key,
            at: now,
            toggles_on: !toggles_off,
        });
        let changed = self.recompute_content();
        if self.visible && !changed {
            return None;
        }
        let Some(frame) = self.frame() else {
            log::warn!("Peek key pressed, but no monitor is known yet");
            return None;
        };
        self.visible = true;
        Some(Command::Show(frame))
    }

    /// Hides the Overlay when no key is held or toggled on any more, otherwise
    /// shows what the key still held, or else the key toggled on, shows. With
    /// toggling allowed, a tap of a key not toggled on before toggles it on.
    fn release(&mut self, key: PeekKey, now: Instant) -> Option<Command> {
        let press = self.held.iter().find(|p| p.key == key).copied()?;
        self.held.retain(|p| p.key != key);
        let tap = now.saturating_duration_since(press.at) < LONGEST_TAP;
        // Only what got on screen stays: without a monitor nothing did.
        if press.toggles_on && tap && self.visible && self.settings.settings.allow_toggle {
            self.toggled = Some(key);
        }
        if self.held.is_empty() && self.toggled.is_none() {
            return self.hide();
        }
        self.refresh()
    }

    /// Forgets the keys held or toggled on and hides the Overlay.
    fn forget_keys_and_hide(&mut self) -> Option<Command> {
        self.held.clear();
        self.toggled = None;
        self.hide()
    }

    /// Hides the Overlay, if shown, once no key is held or toggled on, and
    /// prepares the content of the next press.
    fn hide(&mut self) -> Option<Command> {
        // Prepare the content of the Peek key; it is rendered on the next press.
        self.recompute_content();
        if !self.visible {
            return None;
        }
        self.visible = false;
        Some(Command::Hide)
    }

    /// Recomputes the content; while shown, redraws it at once, otherwise on the next press.
    fn refresh(&mut self) -> Option<Command> {
        if !self.recompute_content() {
            return None;
        }
        // Titles can change often; while hidden, render on the next press.
        let frame = if self.visible { self.frame() } else { None };
        self.redraw(frame)
    }

    /// The key whose content the Overlay shows: the last held, else the one toggled on.
    fn shown_key(&self) -> Option<PeekKey> {
        self.held.last().map(|p| p.key).or(self.toggled)
    }

    /// Recomputes the content for the shown key; returns whether it changed.
    fn recompute_content(&mut self) -> bool {
        let key = self.shown_key().unwrap_or(PeekKey::App);
        let (content, conflicts) = self.content_for(key);
        for conflict in conflicts {
            if !self.logged_conflicts.contains(&conflict) {
                log::warn!("{conflict}");
                self.logged_conflicts.insert(conflict);
            }
        }
        if content == self.content {
            return false;
        }
        self.content = content;
        self.rendered = None;
        true
    }

    /// What `key` shows: the error line, if any; for an App without a Cheat
    /// sheet, its App id; then its Cheat sheet or the System cheat sheet.
    /// Also returns the conflicts between Cheat sheets for the App.
    fn content_for(&self, key: PeekKey) -> (Content, Vec<String>) {
        let mut errors: Vec<String> = self
            .library
            .errors()
            .iter()
            .chain(&self.settings.error)
            .map(|e| e.to_string())
            .collect();
        let mut conflicts = Vec::new();
        let mut content = Content {
            palette: with_colors(Palette::default(), &self.settings.settings.colors),
            ..Content::default()
        };
        let mut sheet = None;
        let app = match (key, &self.window) {
            (PeekKey::App, Some(window)) if !window.is_shell() => Some(window),
            _ => None,
        };
        if let Some(window) = app {
            let found = self.library.find(window);
            conflicts = found.conflicts.iter().map(|e| e.to_string()).collect();
            errors.extend(conflicts.iter().cloned());
            sheet = found.sheet;
            if sheet.is_none() {
                content.notice = Some(format!("No cheat sheet for {}", window.app_id()));
            }
        }
        if sheet.is_none() {
            sheet = self.library.system(self.system);
            if sheet.is_none() {
                // First, so that the count of other problems cannot hide it.
                errors.insert(0, format!("No system cheat sheet for {}", self.system));
            }
        }
        if let Some(sheet) = sheet {
            fill_from_sheet(&mut content, sheet, self.system);
        }
        content.error = error_line(errors);
        (content, conflicts)
    }

    /// While the Overlay is shown, replaces it with `frame`, or hides it when there is none.
    fn redraw(&mut self, frame: Option<Frame>) -> Option<Command> {
        if !self.visible {
            return None;
        }
        match frame {
            Some(frame) => Some(Command::Show(frame)),
            None => {
                // Nowhere to show it: a later monitor must not bring it back.
                self.toggled = None;
                self.visible = false;
                Some(Command::Hide)
            }
        }
    }

    /// The frame for the current monitors, laying the content out and
    /// rendering it again when the monitor changed.
    fn frame(&mut self) -> Option<Frame> {
        // Placement comes later; until then the area is the whole first monitor.
        let monitor = *self.monitors.first()?;
        let scale = monitor.scale.max(1);
        let key = (monitor.width, monitor.height, scale);
        let (rect, image) = match &self.rendered {
            Some(r) if r.monitor == key => (r.rect, r.image.clone()),
            _ => {
                let layout = layout::layout(
                    &self.content,
                    monitor.width,
                    monitor.height,
                    self.settings.settings.font_size as f32,
                    &mut self.renderer,
                );
                let image = Rc::new(self.renderer.render(&layout, self.content.palette, scale));
                self.rendered = Some(Rendered {
                    monitor: key,
                    rect: layout.rect,
                    image: image.clone(),
                });
                (layout.rect, image)
            }
        };
        Some(Frame {
            monitor: monitor.id,
            rect,
            scale,
            image,
        })
    }

    /// What the Overlay shows now, or would show on the next press.
    #[cfg(test)]
    fn content(&self) -> &Content {
        &self.content
    }
}

/// `palette` with each colour given in `colors` replaced.
fn with_colors(palette: Palette, colors: &cheat_sheet::Colors) -> Palette {
    let rgb = |c: Option<cheat_sheet::Color>, d: Rgb| c.map_or(d, |c| Rgb(c.0));
    Palette {
        normal: rgb(colors.normal, palette.normal),
        highlight: rgb(colors.highlight, palette.highlight),
        outline: rgb(colors.outline, palette.outline),
    }
}

/// Puts the name, the colours and the Sections of `sheet` into `content`.
/// Shortcuts without keys for `system` are left out, and so are Sections left empty.
fn fill_from_sheet(content: &mut Content, sheet: &CheatSheet, system: System) {
    content.title = Some(sheet.name.0.clone());
    content.palette = with_colors(content.palette, &sheet.colors);
    content.sections = sheet
        .sections
        .iter()
        .filter_map(|section| {
            let shortcuts: Vec<ShortcutView> = section
                .shortcuts
                .iter()
                .filter_map(|shortcut| {
                    Some(ShortcutView {
                        keys: shortcut.keys.on(system)?.to_owned(),
                        title: shortcut.title.0.clone(),
                        description: shortcut.description.clone(),
                        highlight: shortcut.highlight,
                    })
                })
                .collect();
            (!shortcuts.is_empty()).then(|| SectionView {
                name: section.name.0.clone(),
                shortcuts,
            })
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: u32, width: u32, height: u32, scale: u32) -> Monitor {
        Monitor {
            id: MonitorId(id),
            width,
            height,
            scale,
        }
    }

    fn core_with_monitor() -> Core {
        let mut core = Core::new(System::Kde);
        assert_eq!(
            core.handle(Event::MonitorsChanged(vec![monitor(7, 1920, 1080, 1)])),
            None
        );
        core
    }

    fn shown(command: Option<Command>) -> Frame {
        match command {
            Some(Command::Show(frame)) => frame,
            other => panic!("expected Show, got {other:?}"),
        }
    }

    #[test]
    fn press_shows_and_release_hides() {
        let mut core = core_with_monitor();
        let frame = shown(core.handle(Event::PeekPressed));
        assert_eq!(frame.monitor, MonitorId(7));
        assert_eq!(core.handle(Event::PeekReleased), Some(Command::Hide));
    }

    #[test]
    fn repeated_press_while_shown_does_nothing() {
        let mut core = core_with_monitor();
        shown(core.handle(Event::PeekPressed));
        assert_eq!(core.handle(Event::PeekPressed), None);
        assert_eq!(core.handle(Event::PeekReleased), Some(Command::Hide));
    }

    #[test]
    fn release_while_hidden_does_nothing() {
        let mut core = core_with_monitor();
        assert_eq!(core.handle(Event::PeekReleased), None);
        shown(core.handle(Event::PeekPressed));
        core.handle(Event::PeekReleased);
        assert_eq!(core.handle(Event::PeekReleased), None);
    }

    #[test]
    fn press_without_monitors_shows_nothing() {
        let mut core = Core::new(System::Kde);
        assert_eq!(core.handle(Event::PeekPressed), None);
        assert_eq!(core.handle(Event::PeekReleased), None);
    }

    #[test]
    fn frame_is_the_content_inside_the_monitor_and_buffer_matches_rect() {
        let mut core = core_with_monitor();
        let frame = shown(core.handle(Event::PeekPressed));
        let Rect {
            x,
            y,
            width,
            height,
        } = frame.rect;
        assert!(width > 0 && height > 0);
        assert!(x + width <= 1920 && y + height <= 1080);
        assert!(
            width < 1920 && height < 540,
            "one line, not the whole monitor"
        );
        assert!(x.abs_diff((1920 - width) / 2) <= 1, "centred across");
        assert_eq!(frame.scale, 1);
        assert_eq!((frame.image.width, frame.image.height), (width, height));
    }

    #[test]
    fn scaled_monitor_gets_buffer_in_physical_pixels() {
        let mut core = Core::new(System::Kde);
        core.handle(Event::MonitorsChanged(vec![monitor(1, 1920, 1080, 2)]));
        let frame = shown(core.handle(Event::PeekPressed));
        assert_eq!(frame.scale, 2);
        assert_eq!(frame.image.width, frame.rect.width * 2);
        assert_eq!(frame.image.height, frame.rect.height * 2);
    }

    #[test]
    fn same_scale_reuses_the_rendered_buffer() {
        let mut core = core_with_monitor();
        let first = shown(core.handle(Event::PeekPressed));
        core.handle(Event::PeekReleased);
        let second = shown(core.handle(Event::PeekPressed));
        assert!(Rc::ptr_eq(&first.image, &second.image));
    }

    #[test]
    fn monitor_change_while_shown_moves_the_overlay() {
        let mut core = core_with_monitor();
        shown(core.handle(Event::PeekPressed));
        let frame = shown(core.handle(Event::MonitorsChanged(vec![monitor(9, 2560, 1440, 1)])));
        assert_eq!(frame.monitor, MonitorId(9));
        assert_eq!(core.handle(Event::PeekReleased), Some(Command::Hide));
    }

    #[test]
    fn last_monitor_gone_while_shown_hides() {
        let mut core = core_with_monitor();
        shown(core.handle(Event::PeekPressed));
        assert_eq!(
            core.handle(Event::MonitorsChanged(vec![])),
            Some(Command::Hide)
        );
        assert_eq!(core.handle(Event::PeekReleased), None);
    }

    fn konsole(title: &str) -> ActiveWindow {
        ActiveWindow {
            keys: AppKeys::Kde {
                desktop_file: "org.kde.konsole".into(),
                resource_class: "org.kde.konsole".into(),
            },
            title: title.into(),
            geometry: WindowGeometry {
                monitor: Some(MonitorId(7)),
                x: 0,
                y: 0,
                width: 800,
                height: 600,
            },
        }
    }

    /// The content as text: the error line, the notice, the title, then each
    /// Section's name and its Shortcuts as `keys — title`, with `*` before a Highlight.
    fn summary(content: &Content) -> String {
        let sections = content.sections.iter().map(|section| {
            let lines: Vec<String> = section
                .shortcuts
                .iter()
                .map(|s| {
                    let mark = if s.highlight { "*" } else { " " };
                    format!(" {mark}{} — {}", s.keys, s.title)
                })
                .collect();
            format!("{}\n{}", section.name, lines.join("\n"))
        });
        let title = [
            content.title.clone(),
            Some(sections.collect::<Vec<_>>().join("\n\n")),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
        [content.error.clone(), content.notice.clone(), Some(title)]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// Feeds `event` in, expects the Overlay to be shown, and returns what it shows.
    fn showing(core: &mut Core, event: Event) -> String {
        shown(core.handle(event));
        summary(core.content())
    }

    /// The Overlay for an App without a Cheat sheet when there is no System cheat sheet either.
    fn no_sheet(app_id: &str) -> String {
        format!("No system cheat sheet for KDE\n\nNo cheat sheet for {app_id}")
    }

    #[test]
    fn press_shows_the_app_id_of_the_active_window() {
        let mut core = core_with_monitor();
        assert_eq!(
            core.handle(Event::AppChanged(Some(konsole("~ : bash")))),
            None
        );
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            no_sheet("org.kde.konsole · org.kde.konsole · ~ : bash")
        );
    }

    #[test]
    fn title_change_while_shown_updates_the_overlay() {
        let mut core = core_with_monitor();
        core.handle(Event::AppChanged(Some(konsole("~ : bash"))));
        shown(core.handle(Event::PeekPressed));
        assert_eq!(
            showing(&mut core, Event::AppChanged(Some(konsole("~ : vim")))),
            no_sheet("org.kde.konsole · org.kde.konsole · ~ : vim")
        );
        assert_eq!(core.handle(Event::PeekReleased), Some(Command::Hide));
    }

    fn window(desktop_file: &str, resource_class: &str, title: &str) -> ActiveWindow {
        let mut window = konsole(title);
        window.keys = AppKeys::Kde {
            desktop_file: desktop_file.into(),
            resource_class: resource_class.into(),
        };
        window
    }

    const VS_CODE: &str = "format: 1
name: Visual Studio Code
match:
  windows:
    exe: [Code.exe]
  kde:
    desktop_file: [com.visualstudio.code]
    resource_class: [Code]
sections:
  - name: General
    shortcuts:
      - keys: Ctrl+Shift+P
        title: Command palette
      - keys: {windows: Win+Alt+X}
        title: Windows only
  - name: Editing
    shortcuts:
      - keys: {windows: Shift+Alt+F, kde: Ctrl+Shift+I}
        title: Format document
";

    const VS_CODE_TEXT: &str = "Visual Studio Code\n\nGeneral\n  Ctrl+Shift+P — Command palette\n\nEditing\n  Ctrl+Shift+I — Format document";

    fn library(files: &[(&str, &str)]) -> Library {
        Library::parse(
            files
                .iter()
                .map(|(path, text)| (format!("cheat-sheets/{path}"), text.to_string())),
        )
    }

    fn core_with(files: &[(&str, &str)], window: ActiveWindow) -> Core {
        let mut core = core_with_monitor();
        assert_eq!(core.handle(Event::CheatSheetsLoaded(library(files))), None);
        core.handle(Event::AppChanged(Some(window)));
        core
    }

    #[test]
    fn press_shows_the_cheat_sheet_whose_desktop_file_matches() {
        let mut core = core_with(
            &[("code.yaml", VS_CODE)],
            window("com.visualstudio.code", "", ""),
        );
        assert_eq!(showing(&mut core, Event::PeekPressed), VS_CODE_TEXT);
    }

    #[test]
    fn the_resource_class_matches_ignoring_case() {
        let mut core = core_with(&[("code.yaml", VS_CODE)], window("code-oss", "code", "x"));
        assert_eq!(showing(&mut core, Event::PeekPressed), VS_CODE_TEXT);
    }

    #[test]
    fn keys_of_another_system_do_not_match() {
        let mut core = core_with(&[("code.yaml", VS_CODE)], window("Code.exe", "", "t"));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            no_sheet("Code.exe · — · t")
        );
    }

    #[test]
    fn without_a_cheat_sheet_the_app_id_is_shown() {
        let mut core = core_with(&[("code.yaml", VS_CODE)], konsole("~ : bash"));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            no_sheet("org.kde.konsole · org.kde.konsole · ~ : bash")
        );
    }

    #[test]
    fn a_cheat_sheet_with_title_needs_a_part_of_the_title() {
        let gmail = "format: 1
name: Gmail
match:
  kde:
    desktop_file: [firefox]
    title: [\" - gmail\"]
sections:
  - name: Mail
    shortcuts:
      - {keys: C, title: Compose}
";
        let mut core = core_with(
            &[("gmail.yaml", gmail)],
            window("firefox", "", "Inbox - Gmail"),
        );
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            "Gmail\n\nMail\n  C — Compose"
        );
        core.handle(Event::PeekReleased);
        core.handle(Event::AppChanged(Some(window("firefox", "", "News"))));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            no_sheet("firefox · — · News")
        );
    }

    #[test]
    fn a_load_error_is_shown_above_the_cheat_sheet() {
        let mut core = core_with(
            &[("code.yaml", VS_CODE), ("bad.yaml", "format: 1\n")],
            window("com.visualstudio.code", "", ""),
        );
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            format!("cheat-sheets/bad.yaml:1:1 — missing field `name`\n\n{VS_CODE_TEXT}")
        );
    }

    #[test]
    fn a_load_error_is_shown_above_the_app_id() {
        let mut core = core_with(&[("bad.yaml", "format: 1\n")], window("x", "y", "z"));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            "No system cheat sheet for KDE (+1 more error)\n\nNo cheat sheet for x · y · z"
        );
    }

    #[test]
    fn cheat_sheets_loaded_while_shown_update_the_overlay() {
        let mut core = core_with(&[], window("com.visualstudio.code", "", ""));
        shown(core.handle(Event::PeekPressed));
        assert_eq!(
            showing(
                &mut core,
                Event::CheatSheetsLoaded(library(&[("code.yaml", VS_CODE)]))
            ),
            VS_CODE_TEXT
        );
    }

    #[test]
    fn empty_fields_of_the_app_id_show_as_a_dash() {
        let mut core = core_with_monitor();
        let mut window = konsole("");
        window.keys = AppKeys::Kde {
            desktop_file: String::new(),
            resource_class: "steam".into(),
        };
        core.handle(Event::AppChanged(Some(window)));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            no_sheet("— · steam · —")
        );
    }

    const KDE_SYSTEM: &str = "format: 1
name: KDE Plasma
system: kde
sections:
  - name: Windows
    shortcuts:
      - {keys: Meta+Up, title: Maximize}
";

    const KDE_SYSTEM_TEXT: &str = "KDE Plasma\n\nWindows\n  Meta+Up — Maximize";

    #[test]
    fn without_a_cheat_sheet_the_app_id_is_shown_above_the_system_cheat_sheet() {
        let mut core = core_with(
            &[("code.yaml", VS_CODE), ("kde.yaml", KDE_SYSTEM)],
            konsole("~ : bash"),
        );
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            format!(
                "No cheat sheet for org.kde.konsole · org.kde.konsole · ~ : bash\n\n{KDE_SYSTEM_TEXT}"
            )
        );
    }

    #[test]
    fn without_an_active_window_the_system_cheat_sheet_is_shown() {
        let mut core = core_with(&[("kde.yaml", KDE_SYSTEM)], konsole("~ : bash"));
        core.handle(Event::AppChanged(None));
        assert_eq!(showing(&mut core, Event::PeekPressed), KDE_SYSTEM_TEXT);
    }

    #[test]
    fn on_the_desktop_and_the_panel_the_system_cheat_sheet_is_shown_without_the_app_id() {
        let mut core = core_with(
            &[("kde.yaml", KDE_SYSTEM)],
            window("org.kde.plasmashell", "plasmashell", "Desktop — Plasma"),
        );
        assert_eq!(showing(&mut core, Event::PeekPressed), KDE_SYSTEM_TEXT);
    }

    #[test]
    fn a_cheat_sheet_for_plasmashell_is_not_used() {
        let shell = "format: 1\nname: Shell\nmatch: {kde: {resource_class: [plasmashell]}}\nsections:\n  - name: S\n    shortcuts:\n      - {keys: A, title: B}\n";
        let mut core = core_with(
            &[("kde.yaml", KDE_SYSTEM), ("shell.yaml", shell)],
            window("", "plasmashell", ""),
        );
        assert_eq!(showing(&mut core, Event::PeekPressed), KDE_SYSTEM_TEXT);
    }

    #[test]
    fn without_a_system_cheat_sheet_an_error_line_is_shown() {
        let windows = "format: 1\nname: Windows\nsystem: windows\nsections: []\n";
        let mut core = core_with(&[("windows.yaml", windows)], konsole(""));
        core.handle(Event::AppChanged(None));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            "No system cheat sheet for KDE"
        );
    }

    #[test]
    fn the_system_peek_key_shows_the_system_cheat_sheet() {
        let mut core = core_with(
            &[("code.yaml", VS_CODE), ("kde.yaml", KDE_SYSTEM)],
            window("com.visualstudio.code", "", ""),
        );
        assert_eq!(
            showing(&mut core, Event::SystemPeekPressed),
            KDE_SYSTEM_TEXT
        );
        assert_eq!(core.handle(Event::SystemPeekReleased), Some(Command::Hide));
        assert_eq!(showing(&mut core, Event::PeekPressed), VS_CODE_TEXT);
    }

    #[test]
    fn with_both_keys_held_the_one_pressed_later_is_shown() {
        let mut core = core_with(
            &[("code.yaml", VS_CODE), ("kde.yaml", KDE_SYSTEM)],
            window("com.visualstudio.code", "", ""),
        );
        shown(core.handle(Event::PeekPressed));
        assert_eq!(
            showing(&mut core, Event::SystemPeekPressed),
            KDE_SYSTEM_TEXT
        );
        // Releasing the later key brings back the one still held.
        assert_eq!(showing(&mut core, Event::SystemPeekReleased), VS_CODE_TEXT);
        assert_eq!(
            showing(&mut core, Event::SystemPeekPressed),
            KDE_SYSTEM_TEXT
        );
        // Releasing the earlier key keeps the later one.
        assert_eq!(core.handle(Event::PeekReleased), None);
        assert_eq!(core.handle(Event::SystemPeekReleased), Some(Command::Hide));
    }

    #[test]
    fn a_cheat_sheet_with_title_wins_over_an_earlier_one_without() {
        let firefox = "format: 1\nname: Firefox\nmatch: {kde: {desktop_file: [firefox]}}\nsections:\n  - name: Tabs\n    shortcuts:\n      - {keys: Ctrl+T, title: New tab}\n";
        let gmail = "format: 1\nname: Gmail\nmatch: {kde: {desktop_file: [firefox], title: [\" - Gmail\"]}}\nsections:\n  - name: Mail\n    shortcuts:\n      - {keys: C, title: Compose}\n";
        let mut core = core_with(
            &[("a-firefox.yaml", firefox), ("z-gmail.yaml", gmail)],
            window("firefox", "", "Inbox - Gmail"),
        );
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            "Gmail\n\nMail\n  C — Compose"
        );
        assert_eq!(
            showing(
                &mut core,
                Event::AppChanged(Some(window("firefox", "", "News")))
            ),
            "Firefox\n\nTabs\n  Ctrl+T — New tab"
        );
    }

    #[test]
    fn a_conflict_is_an_error_line_counted_with_the_load_errors() {
        let mut core = core_with(
            &[
                ("a.yaml", VS_CODE),
                ("b.yaml", VS_CODE),
                ("bad.yaml", "format: 1\n"),
                ("kde.yaml", KDE_SYSTEM),
            ],
            window("com.visualstudio.code", "", ""),
        );
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            format!(
                "cheat-sheets/bad.yaml:1:1 — missing field `name` (+1 more error)\n\n{VS_CODE_TEXT}"
            )
        );
        core.handle(Event::PeekReleased);
        core.handle(Event::CheatSheetsLoaded(library(&[
            ("a.yaml", VS_CODE),
            ("b.yaml", VS_CODE),
        ])));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            format!(
                "cheat-sheets/b.yaml — ignored: cheat-sheets/a.yaml is for the same app\n\n{VS_CODE_TEXT}"
            )
        );
    }

    #[test]
    fn the_system_cheat_sheets_that_come_with_the_program_are_valid() {
        let library = Library::parse(
            SYSTEM_CHEAT_SHEETS
                .map(|(name, text)| (format!("cheat-sheets/{name}"), text.to_owned())),
        );
        assert_eq!(library.errors(), []);
        for system in [System::Kde, System::Windows] {
            let sheet = library.system(system).expect("a System cheat sheet");
            assert!(
                sheet
                    .sections
                    .iter()
                    .map(|s| s.shortcuts.len())
                    .sum::<usize>()
                    > 1
            );
        }
    }

    #[test]
    fn the_overlay_takes_the_colours_of_the_cheat_sheet_one_by_one() {
        let mut core = core_with(
            &[("code.yaml", VS_CODE)],
            window("com.visualstudio.code", "", ""),
        );
        shown(core.handle(Event::PeekPressed));
        assert_eq!(core.content().palette, Palette::default());
        assert_eq!(
            Palette::default(),
            Palette {
                normal: Rgb([0xff, 0xff, 0xff]),
                highlight: Rgb([0xff, 0xd2, 0x3f]),
                outline: Rgb([0, 0, 0]),
            }
        );
        core.handle(Event::PeekReleased);
        let coloured = VS_CODE.replace("sections:", "colors: {highlight: \"#00ff00\"}\nsections:");
        core.handle(Event::CheatSheetsLoaded(library(&[(
            "code.yaml",
            &coloured,
        )])));
        shown(core.handle(Event::PeekPressed));
        assert_eq!(
            core.content().palette,
            Palette {
                highlight: Rgb([0, 0xff, 0]),
                ..Palette::default()
            }
        );
    }

    fn settings(yaml: &str) -> Event {
        Event::SettingsLoaded(LoadedSettings {
            settings: parse_settings(yaml).expect("valid settings"),
            error: None,
        })
    }

    #[test]
    fn colours_come_from_the_code_then_settings_then_the_cheat_sheet() {
        let coloured = VS_CODE.replace("sections:", "colors: {highlight: \"#00ff00\"}\nsections:");
        let mut core = core_with(
            &[("code.yaml", &coloured), ("kde.yaml", KDE_SYSTEM)],
            window("com.visualstudio.code", "", ""),
        );
        core.handle(settings(
            "format: 1\ncolors: {normal: \"#111111\", highlight: \"#222222\"}\n",
        ));
        shown(core.handle(Event::PeekPressed));
        assert_eq!(
            core.content().palette,
            Palette {
                normal: Rgb([0x11, 0x11, 0x11]),
                highlight: Rgb([0, 0xff, 0]),
                outline: Rgb([0, 0, 0]),
            }
        );
        // The System cheat sheet has no colours of its own.
        shown(core.handle(Event::SystemPeekPressed));
        assert_eq!(
            core.content().palette,
            Palette {
                normal: Rgb([0x11, 0x11, 0x11]),
                highlight: Rgb([0x22, 0x22, 0x22]),
                outline: Rgb([0, 0, 0]),
            }
        );
    }

    #[test]
    fn settings_colours_apply_without_any_cheat_sheet() {
        let mut core = core_with_monitor();
        core.handle(settings("format: 1\ncolors: {highlight: \"#222222\"}\n"));
        shown(core.handle(Event::PeekPressed));
        assert_eq!(core.content().palette.highlight, Rgb([0x22, 0x22, 0x22]));
    }

    #[test]
    fn settings_loaded_while_shown_lay_the_overlay_out_at_the_new_font_size() {
        let mut core = core_with(&[("kde.yaml", KDE_SYSTEM)], konsole(""));
        core.handle(Event::AppChanged(None));
        let small = shown(core.handle(Event::PeekPressed));
        let large = shown(core.handle(settings("format: 1\nfont_size: 34\n")));
        assert!(
            large.rect.height > small.rect.height * 3 / 2,
            "{:?} {:?}",
            small.rect,
            large.rect
        );
        core.handle(Event::PeekReleased);
        let again = shown(core.handle(Event::PeekPressed));
        assert_eq!(again.rect, large.rect);
    }

    #[test]
    fn an_invalid_settings_file_is_an_error_line_counted_with_the_others() {
        let mut core = core_with(
            &[("bad.yaml", "format: 1\n"), ("kde.yaml", KDE_SYSTEM)],
            konsole(""),
        );
        core.handle(Event::AppChanged(None));
        core.handle(Event::SettingsLoaded(LoadedSettings {
            settings: Settings::default(),
            error: Some(LoadError {
                path: "settings.yaml".into(),
                location: Some((2, 1)),
                message: "unknown field `colour`".into(),
            }),
        }));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            format!(
                "cheat-sheets/bad.yaml:1:1 — missing field `name` (+1 more error)\n\n{KDE_SYSTEM_TEXT}"
            )
        );
        core.handle(Event::PeekReleased);
        core.handle(Event::CheatSheetsLoaded(library(&[(
            "kde.yaml", KDE_SYSTEM,
        )])));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            format!("settings.yaml:2:1 — unknown field `colour`\n\n{KDE_SYSTEM_TEXT}")
        );
    }

    #[test]
    fn highlights_and_long_descriptions_reach_the_overlay() {
        let sheet = "format: 1\nname: Blender\nmatch: {kde: {desktop_file: [blender]}}\nsections:\n  - name: Modeling\n    shortcuts:\n      - {keys: Ctrl+R, title: Loop cut, description: Adds an edge loop., highlight: true}\n      - {keys: G, title: Grab}\n";
        let mut core = core_with(&[("blender.yaml", sheet)], window("blender", "", ""));
        assert_eq!(
            showing(&mut core, Event::PeekPressed),
            "Blender\n\nModeling\n *Ctrl+R — Loop cut\n  G — Grab"
        );
        let shortcut = &core.content().sections[0].shortcuts[0];
        assert_eq!(shortcut.description.as_deref(), Some("Adds an edge loop."));
    }

    #[test]
    fn a_change_of_monitor_size_lays_the_overlay_out_again() {
        let mut core = core_with_monitor();
        let small = shown(core.handle(Event::PeekPressed));
        let large = shown(core.handle(Event::MonitorsChanged(vec![monitor(7, 3840, 2160, 1)])));
        assert!(
            large.rect.x > small.rect.x,
            "{:?} {:?}",
            small.rect,
            large.rect
        );
    }

    /// A core with a monitor and `allow_toggle: true`, and the time of its start.
    fn toggling_core() -> (Core, Instant) {
        let mut core = core_with_monitor();
        core.handle(settings("format: 1\nallow_toggle: true\n"));
        (core, Instant::now())
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn with_toggling_a_short_tap_keeps_the_overlay_shown() {
        let (mut core, t) = toggling_core();
        shown(core.handle_at(Event::PeekPressed, t));
        assert_eq!(core.handle_at(Event::PeekReleased, t + ms(100)), None);
    }

    #[test]
    fn with_toggling_holding_longer_than_a_tap_hides_on_release() {
        let (mut core, t) = toggling_core();
        shown(core.handle_at(Event::PeekPressed, t));
        assert_eq!(
            core.handle_at(Event::PeekReleased, t + ms(400)),
            Some(Command::Hide)
        );
    }

    #[test]
    fn without_toggling_a_short_tap_hides_on_release() {
        let mut core = core_with_monitor();
        let t = Instant::now();
        shown(core.handle_at(Event::PeekPressed, t));
        assert_eq!(
            core.handle_at(Event::PeekReleased, t + ms(50)),
            Some(Command::Hide)
        );
    }

    #[test]
    fn a_second_tap_of_the_same_key_hides() {
        let (mut core, t) = toggling_core();
        shown(core.handle_at(Event::SystemPeekPressed, t));
        core.handle_at(Event::SystemPeekReleased, t + ms(100));
        assert_eq!(core.handle_at(Event::SystemPeekPressed, t + ms(1000)), None);
        assert_eq!(
            core.handle_at(Event::SystemPeekReleased, t + ms(1100)),
            Some(Command::Hide)
        );
        // Hidden for good: the next tap toggles it on again.
        shown(core.handle_at(Event::SystemPeekPressed, t + ms(2000)));
    }

    #[test]
    fn holding_the_key_toggled_on_hides_on_release() {
        let (mut core, t) = toggling_core();
        shown(core.handle_at(Event::PeekPressed, t));
        core.handle_at(Event::PeekReleased, t + ms(100));
        core.handle_at(Event::PeekPressed, t + ms(1000));
        assert_eq!(
            core.handle_at(Event::PeekReleased, t + ms(2000)),
            Some(Command::Hide)
        );
    }

    /// VS Code active, `allow_toggle: true`, and the time of the start.
    fn toggling_core_with_vs_code() -> (Core, Instant) {
        let mut core = core_with(
            &[("code.yaml", VS_CODE), ("kde.yaml", KDE_SYSTEM)],
            window("com.visualstudio.code", "", ""),
        );
        core.handle(settings("format: 1\nallow_toggle: true\n"));
        (core, Instant::now())
    }

    #[test]
    fn while_toggled_on_a_tap_of_the_other_key_switches_the_content() {
        let (mut core, t) = toggling_core_with_vs_code();
        shown(core.handle_at(Event::PeekPressed, t));
        core.handle_at(Event::PeekReleased, t + ms(100));
        shown(core.handle_at(Event::SystemPeekPressed, t + ms(1000)));
        assert_eq!(summary(core.content()), KDE_SYSTEM_TEXT);
        assert_eq!(
            core.handle_at(Event::SystemPeekReleased, t + ms(1100)),
            None
        );
        assert_eq!(summary(core.content()), KDE_SYSTEM_TEXT);
        // And back.
        shown(core.handle_at(Event::PeekPressed, t + ms(2000)));
        assert_eq!(core.handle_at(Event::PeekReleased, t + ms(2100)), None);
        assert_eq!(summary(core.content()), VS_CODE_TEXT);
        // The Peek key is now the one toggled on: its tap hides.
        core.handle_at(Event::PeekPressed, t + ms(3000));
        assert_eq!(
            core.handle_at(Event::PeekReleased, t + ms(3100)),
            Some(Command::Hide)
        );
    }

    #[test]
    fn while_toggled_on_holding_the_other_key_shows_it_until_released() {
        let (mut core, t) = toggling_core_with_vs_code();
        shown(core.handle_at(Event::PeekPressed, t));
        core.handle_at(Event::PeekReleased, t + ms(100));
        shown(core.handle_at(Event::SystemPeekPressed, t + ms(1000)));
        assert_eq!(summary(core.content()), KDE_SYSTEM_TEXT);
        shown(core.handle_at(Event::SystemPeekReleased, t + ms(2000)));
        assert_eq!(summary(core.content()), VS_CODE_TEXT);
    }

    #[test]
    fn while_toggled_on_a_change_of_app_updates_the_overlay() {
        let (mut core, t) = toggling_core_with_vs_code();
        shown(core.handle_at(Event::PeekPressed, t));
        core.handle_at(Event::PeekReleased, t + ms(100));
        assert_eq!(
            showing(&mut core, Event::AppChanged(Some(konsole("~")))),
            format!(
                "No cheat sheet for org.kde.konsole · org.kde.konsole · ~\n\n{KDE_SYSTEM_TEXT}"
            )
        );
    }

    #[test]
    fn locking_the_screen_hides_the_overlay_toggled_on() {
        let (mut core, t) = toggling_core();
        shown(core.handle_at(Event::PeekPressed, t));
        core.handle_at(Event::PeekReleased, t + ms(100));
        assert_eq!(core.handle(Event::ScreenLocked), Some(Command::Hide));
        // Toggled off: the next tap toggles it on again rather than hiding.
        shown(core.handle_at(Event::PeekPressed, t + ms(5000)));
        assert_eq!(core.handle_at(Event::PeekReleased, t + ms(5100)), None);
    }

    #[test]
    fn locking_the_screen_hides_a_held_overlay_and_forgets_the_key() {
        let mut core = core_with_monitor();
        shown(core.handle(Event::PeekPressed));
        assert_eq!(core.handle(Event::ScreenLocked), Some(Command::Hide));
        assert_eq!(core.handle(Event::PeekReleased), None);
    }

    #[test]
    fn locking_the_screen_while_hidden_does_nothing() {
        let mut core = core_with_monitor();
        assert_eq!(core.handle(Event::ScreenLocked), None);
    }

    #[test]
    fn toggling_turned_off_while_toggled_on_hides() {
        let (mut core, t) = toggling_core();
        shown(core.handle_at(Event::PeekPressed, t));
        core.handle_at(Event::PeekReleased, t + ms(100));
        assert_eq!(
            core.handle(settings("format: 1\nallow_toggle: false\n")),
            Some(Command::Hide)
        );
    }

    #[test]
    fn the_overlay_hidden_for_lack_of_a_monitor_is_no_longer_toggled_on() {
        let (mut core, t) = toggling_core();
        shown(core.handle_at(Event::PeekPressed, t));
        core.handle_at(Event::PeekReleased, t + ms(100));
        assert_eq!(
            core.handle(Event::MonitorsChanged(vec![])),
            Some(Command::Hide)
        );
        core.handle(Event::MonitorsChanged(vec![monitor(7, 1920, 1080, 1)]));
        // The next tap toggles it on, rather than flashing it off.
        shown(core.handle_at(Event::PeekPressed, t + ms(5000)));
        assert_eq!(core.handle_at(Event::PeekReleased, t + ms(5100)), None);
    }

    #[test]
    fn a_repeated_press_of_the_earlier_of_two_held_keys_changes_nothing() {
        let (mut core, t) = toggling_core_with_vs_code();
        shown(core.handle_at(Event::PeekPressed, t));
        shown(core.handle_at(Event::SystemPeekPressed, t + ms(100)));
        assert_eq!(core.handle_at(Event::PeekPressed, t + ms(900)), None);
        assert_eq!(summary(core.content()), KDE_SYSTEM_TEXT);
        // Held for a second: not a tap.
        core.handle_at(Event::SystemPeekReleased, t + ms(950));
        assert_eq!(
            core.handle_at(Event::PeekReleased, t + ms(1000)),
            Some(Command::Hide)
        );
    }
}
