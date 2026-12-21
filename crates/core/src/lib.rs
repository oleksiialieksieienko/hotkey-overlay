//! Platform-independent core of Hotkey Overlay.
//!
//! The core is a state machine. A platform backend feeds it [`Event`]s (Peek key
//! pressed or released, the list of monitors, the active App) and carries out the [`Command`] it
//! returns: show a ready RGBA buffer on monitor M in rectangle R, or hide it.
//! The core has no system dependencies, so all of its logic is tested without
//! windows.

mod render;

use std::rc::Rc;

pub use render::{Image, Renderer};

/// Text shown when no window is active.
pub const NO_APP_TEXT: &str = "No active app";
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

impl ActiveWindow {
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
    /// The full current list of monitors, replacing the previous one.
    MonitorsChanged(Vec<Monitor>),
    /// The active window or its title changed; `None` when no window is active.
    AppChanged(Option<ActiveWindow>),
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

/// The state machine.
pub struct Core {
    renderer: Renderer,
    text: String,
    monitors: Vec<Monitor>,
    visible: bool,
    /// The rendered text and the scale it was rendered at.
    rendered: Option<(u32, Rc<Image>)>,
}

impl Core {
    pub fn new() -> Self {
        Self {
            renderer: Renderer::new(),
            text: NO_APP_TEXT.to_owned(),
            monitors: Vec::new(),
            visible: false,
            rendered: None,
        }
    }

    /// Feeds one event in; returns what the platform has to do, if anything.
    pub fn handle(&mut self, event: Event) -> Option<Command> {
        match event {
            Event::PeekPressed => {
                if self.visible {
                    // Key repeat or a lost release: already on screen.
                    return None;
                }
                let Some(frame) = self.frame() else {
                    log::warn!("Peek key pressed, but no monitor is known yet");
                    return None;
                };
                self.visible = true;
                Some(Command::Show(frame))
            }
            Event::PeekReleased => {
                if !self.visible {
                    return None;
                }
                self.visible = false;
                Some(Command::Hide)
            }
            Event::MonitorsChanged(monitors) => {
                log::debug!("Monitors: {monitors:?}");
                self.monitors = monitors;
                // Render ahead, so that the Peek key only has to attach a buffer.
                let frame = self.frame();
                self.redraw(frame)
            }
            Event::AppChanged(window) => {
                log::debug!("Active window: {window:?}");
                self.text = window.map_or_else(|| NO_APP_TEXT.to_owned(), |w| w.app_id());
                self.rendered = None;
                // Titles can change often; while hidden, render on the next press.
                let frame = if self.visible { self.frame() } else { None };
                self.redraw(frame)
            }
        }
    }

    /// While the Overlay is shown, replaces it with `frame`, or hides it when there is none.
    fn redraw(&mut self, frame: Option<Frame>) -> Option<Command> {
        if !self.visible {
            return None;
        }
        match frame {
            Some(frame) => Some(Command::Show(frame)),
            None => {
                self.visible = false;
                Some(Command::Hide)
            }
        }
    }

    /// The frame for the current monitors, rendering the text if its scale changed.
    fn frame(&mut self) -> Option<Frame> {
        // Placement comes later; until then the first monitor is used.
        let monitor = *self.monitors.first()?;
        let scale = monitor.scale.max(1);
        let image = match &self.rendered {
            Some((rendered_scale, image)) if *rendered_scale == scale => image.clone(),
            _ => {
                let image = Rc::new(self.renderer.render(&self.text, scale));
                self.rendered = Some((scale, image.clone()));
                image
            }
        };
        let width = image.width / scale;
        let height = image.height / scale;
        let rect = Rect {
            x: monitor.width.saturating_sub(width) / 2,
            y: monitor.height.saturating_sub(height) / 2,
            width,
            height,
        };
        Some(Frame {
            monitor: monitor.id,
            rect,
            scale,
            image,
        })
    }
}

impl Default for Core {
    fn default() -> Self {
        Self::new()
    }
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
        let mut core = Core::new();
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
        let mut core = Core::new();
        assert_eq!(core.handle(Event::PeekPressed), None);
        assert_eq!(core.handle(Event::PeekReleased), None);
    }

    #[test]
    fn frame_is_centred_and_buffer_matches_rect() {
        let mut core = core_with_monitor();
        let frame = shown(core.handle(Event::PeekPressed));
        let Rect {
            x,
            y,
            width,
            height,
        } = frame.rect;
        assert!(width > 0 && height > 0);
        assert_eq!(x, (1920 - width) / 2);
        assert_eq!(y, (1080 - height) / 2);
        assert_eq!(frame.scale, 1);
        assert_eq!((frame.image.width, frame.image.height), (width, height));
    }

    #[test]
    fn scaled_monitor_gets_buffer_in_physical_pixels() {
        let mut core = Core::new();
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

    fn rendered(text: &str) -> Image {
        Renderer::new().render(text, 1)
    }

    #[test]
    fn press_shows_the_app_id_of_the_active_window() {
        let mut core = core_with_monitor();
        assert_eq!(
            core.handle(Event::AppChanged(Some(konsole("~ : bash")))),
            None
        );
        let frame = shown(core.handle(Event::PeekPressed));
        assert_eq!(
            *frame.image,
            rendered("org.kde.konsole · org.kde.konsole · ~ : bash")
        );
    }

    #[test]
    fn title_change_while_shown_updates_the_overlay() {
        let mut core = core_with_monitor();
        core.handle(Event::AppChanged(Some(konsole("~ : bash"))));
        shown(core.handle(Event::PeekPressed));
        let frame = shown(core.handle(Event::AppChanged(Some(konsole("~ : vim")))));
        assert_eq!(
            *frame.image,
            rendered("org.kde.konsole · org.kde.konsole · ~ : vim")
        );
        assert_eq!(core.handle(Event::PeekReleased), Some(Command::Hide));
    }

    #[test]
    fn no_active_window_shows_no_app() {
        let mut core = core_with_monitor();
        core.handle(Event::AppChanged(Some(konsole("~ : bash"))));
        core.handle(Event::AppChanged(None));
        let frame = shown(core.handle(Event::PeekPressed));
        assert_eq!(*frame.image, rendered("No active app"));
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
        let frame = shown(core.handle(Event::PeekPressed));
        assert_eq!(*frame.image, rendered("— · steam · —"));
    }
}
