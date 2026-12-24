//! Which key presses are the Peek key and the System peek key. Knows nothing
//! about the hook that reports them, so it is tested on any system.

use std::time::{Duration, Instant};

use hotkey_overlay_core::{Event, Key, KeyCombination, Modifiers, WindowsKeys};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

/// One key going down or up, as the keyboard hook reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stroke {
    pub vk: VIRTUAL_KEY,
    pub scan_code: u32,
    /// Whether the key is one of the extended ones, such as Insert apart from
    /// the numeric keypad.
    pub extended: bool,
    pub down: bool,
}

/// After a key was lost, how long after its last stroke another one is still
/// its repeat: in the keyboard settings the first repeat comes after a second
/// at most. A later one is a new press, as the release may have gone unseen.
/// FilterKeys can repeat slower; then a lost key still held shows the Overlay
/// again.
const LONGEST_REPEAT: Duration = Duration::from_millis(1100);

/// The scan code ScrollLock and Pause share while Ctrl is held; Pause is then
/// the extended one.
const BREAK_SCAN_CODE: u32 = 0x46;

impl Stroke {
    /// The key itself: with Ctrl held Windows reports ScrollLock and Pause as
    /// `VK_CANCEL`, so a key pressed before Ctrl would never seem released.
    fn key(&self) -> VIRTUAL_KEY {
        match (self.vk, self.scan_code, self.extended) {
            (VK_CANCEL, BREAK_SCAN_CODE, false) => VK_SCROLL,
            (VK_CANCEL, BREAK_SCAN_CODE, true) => VK_PAUSE,
            (vk, _, _) => vk,
        }
    }

    /// Whether both strokes are of one key of the keyboard. NumLock, Shift and
    /// Ctrl can change its code while it is held, but not its place. A program
    /// that sends keys may leave the scan code out.
    fn same_key(&self, other: &Stroke) -> bool {
        let place = |stroke: &Stroke| (stroke.scan_code, stroke.extended);
        self.key() == other.key() || (self.scan_code != 0 && place(self) == place(other))
    }
}

/// A Peek key or the System peek key going down or up, or both being lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeekEvent {
    PeekPressed,
    PeekReleased,
    SystemPeekPressed,
    SystemPeekReleased,
    /// The keys held are forgotten: their release may never be seen.
    Lost,
}

impl From<PeekEvent> for Event {
    fn from(event: PeekEvent) -> Self {
        match event {
            PeekEvent::PeekPressed => Event::PeekPressed,
            PeekEvent::PeekReleased => Event::PeekReleased,
            PeekEvent::SystemPeekPressed => Event::SystemPeekPressed,
            PeekEvent::SystemPeekReleased => Event::SystemPeekReleased,
            PeekEvent::Lost => Event::PeekKeysLost,
        }
    }
}

/// What to do with a key press or release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    /// It is not ours: the App gets it.
    Pass,
    /// It is ours: the App does not see it. `None` for a key repeat.
    Swallow(Option<PeekEvent>),
}

/// Tells the Peek key and the System peek key from all other keys.
pub struct PeekKeys {
    keys: WindowsKeys,
    /// The main keys of the two combinations that are held down.
    held: Vec<Held>,
    /// Whether the last stroke was a repeat of a Peek key.
    repeating: bool,
}

/// A main key held down.
struct Held {
    stroke: Stroke,
    /// Which key the press was, or `None` when it went to the App.
    key: Option<PeekKey>,
    /// When it last went down, repeats included.
    seen: Instant,
    /// Whether it was forgotten, so that its release is not an event any more.
    lost: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PeekKey {
    App,
    System,
}

impl PeekKey {
    fn pressed(self) -> PeekEvent {
        match self {
            Self::App => PeekEvent::PeekPressed,
            Self::System => PeekEvent::SystemPeekPressed,
        }
    }

    fn released(self) -> PeekEvent {
        match self {
            Self::App => PeekEvent::PeekReleased,
            Self::System => PeekEvent::SystemPeekReleased,
        }
    }
}

impl PeekKeys {
    pub fn new(keys: WindowsKeys) -> Self {
        Self {
            keys,
            held: Vec::new(),
            repeating: false,
        }
    }

    /// Listens to `keys` from now on. A key held down is still released as what
    /// it was pressed as.
    pub fn set_keys(&mut self, keys: WindowsKeys) {
        self.keys = keys;
    }

    /// Forgets the keys held down, whose release may go unseen. While they do
    /// stay down, their repeats are not new presses.
    pub fn forget_held(&mut self) {
        for held in &mut self.held {
            held.lost = true;
        }
        self.repeating = false;
    }

    /// Whether a Peek key is held and was repeating at the last stroke. Then
    /// repeats that stop without a release mean that the release was missed.
    /// Any other key stops the repeats too, so after one this is `false`; so it
    /// is with a keyboard that does not repeat.
    pub fn expects_repeat(&self) -> bool {
        self.repeating
    }

    /// Takes in one key going down or up `at` that time. `modifiers` gives the modifiers held
    /// at this moment; it is asked only when they matter.
    pub fn react(
        &mut self,
        stroke: Stroke,
        at: Instant,
        modifiers: impl FnOnce() -> Modifiers,
    ) -> Reaction {
        self.repeating = false;
        if stroke.down {
            self.held.retain(|held| {
                let released_unseen = held.lost
                    && held.stroke.same_key(&stroke)
                    && at.saturating_duration_since(held.seen) > LONGEST_REPEAT;
                !released_unseen
            });
        }
        let vk = stroke.key();
        let held = self
            .held
            .iter()
            .position(|held| held.stroke.same_key(&stroke));
        let event = match (held, stroke.down) {
            // A key repeat goes where the press went.
            (Some(index), true) => {
                let held = &mut self.held[index];
                held.seen = at;
                if held.key.is_none() {
                    return Reaction::Pass;
                }
                self.repeating = !held.lost;
                return Reaction::Swallow(None);
            }
            (Some(index), false) => {
                let held = self.held.remove(index);
                if held.lost && held.key.is_some() {
                    return Reaction::Swallow(None);
                }
                held.key.map(PeekKey::released)
            }
            (None, true) if self.is_main_key(vk) => {
                let key = self.matching(vk, modifiers());
                self.held.push(Held {
                    stroke,
                    key,
                    seen: at,
                    lost: false,
                });
                key.map(PeekKey::pressed)
            }
            (None, _) => None,
        };
        event.map_or(Reaction::Pass, |event| Reaction::Swallow(Some(event)))
    }

    /// The two combinations and what they are.
    fn combinations(&self) -> [(KeyCombination, PeekKey); 2] {
        [
            (self.keys.peek_key, PeekKey::App),
            (self.keys.system_peek_key, PeekKey::System),
        ]
    }

    /// Whether `vk` is the key of either combination, whatever the modifiers.
    fn is_main_key(&self, vk: VIRTUAL_KEY) -> bool {
        self.combinations()
            .iter()
            .any(|(c, _)| virtual_key(c.key) == vk)
    }

    /// What pressing `vk` with exactly these `modifiers` held is.
    fn matching(&self, vk: VIRTUAL_KEY, modifiers: Modifiers) -> Option<PeekKey> {
        self.combinations()
            .into_iter()
            .find(|(c, _)| virtual_key(c.key) == vk && c.modifiers == modifiers)
            .map(|(_, key)| key)
    }
}

/// The virtual-key code of `key`.
fn virtual_key(key: Key) -> VIRTUAL_KEY {
    match key {
        // The codes of letters and digits are their ASCII codes.
        Key::Letter(c) => c as VIRTUAL_KEY,
        Key::Digit(d) => VK_0 + VIRTUAL_KEY::from(d),
        Key::F(n) => VK_F1 + VIRTUAL_KEY::from(n) - 1,
        Key::Esc => VK_ESCAPE,
        Key::Tab => VK_TAB,
        Key::Space => VK_SPACE,
        Key::Enter => VK_RETURN,
        Key::Backspace => VK_BACK,
        Key::Insert => VK_INSERT,
        Key::Delete => VK_DELETE,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::PgUp => VK_PRIOR,
        Key::PgDn => VK_NEXT,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::PrintScreen => VK_SNAPSHOT,
        Key::ScrollLock => VK_SCROLL,
        Key::Pause => VK_PAUSE,
        Key::CapsLock => VK_CAPITAL,
        Key::NumLock => VK_NUMLOCK,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PeekEvent::*;
    use Reaction::{Pass, Swallow};

    /// The keyboard, as the hook sees it: modifiers are written as in Settings.
    struct Keyboard(PeekKeys, Instant);

    impl Keyboard {
        fn new(peek_key: &str, system_peek_key: &str) -> Self {
            Self(
                PeekKeys::new(windows_keys(peek_key, system_peek_key)),
                Instant::now(),
            )
        }

        /// Lets `ms` milliseconds pass.
        fn wait(&mut self, ms: u64) {
            self.1 += Duration::from_millis(ms);
        }

        fn stroke(&mut self, held: &str, vk: VIRTUAL_KEY, down: bool) -> Reaction {
            let stroke = Stroke {
                vk,
                scan_code: 0,
                extended: false,
                down,
            };
            self.0.react(stroke, self.1, || modifiers(held))
        }

        fn down(&mut self, held: &str, vk: VIRTUAL_KEY) -> Reaction {
            self.stroke(held, vk, true)
        }

        fn up(&mut self, held: &str, vk: VIRTUAL_KEY) -> Reaction {
            self.stroke(held, vk, false)
        }
    }

    fn windows_keys(peek_key: &str, system_peek_key: &str) -> WindowsKeys {
        WindowsKeys {
            peek_key: peek_key.parse().unwrap(),
            system_peek_key: system_peek_key.parse().unwrap(),
        }
    }

    /// `"Ctrl+Shift"` as the modifiers held; `""` for none.
    fn modifiers(held: &str) -> Modifiers {
        if held.is_empty() {
            return Modifiers::default();
        }
        let combination: KeyCombination = format!("{held}+A").parse().unwrap();
        combination.modifiers
    }

    #[test]
    fn holding_the_peek_key_is_a_press_and_a_release_the_app_does_not_see() {
        let mut keyboard = Keyboard::new("ScrollLock", "Shift+ScrollLock");
        assert_eq!(keyboard.down("", VK_SCROLL), Swallow(Some(PeekPressed)));
        assert_eq!(keyboard.down("", VK_SCROLL), Swallow(None), "key repeat");
        assert_eq!(keyboard.up("", VK_SCROLL), Swallow(Some(PeekReleased)));
        assert_eq!(keyboard.down("", VK_A), Pass);
        assert_eq!(keyboard.up("", VK_A), Pass);
    }

    #[test]
    fn the_modifiers_held_have_to_match_exactly() {
        let mut keyboard = Keyboard::new("ScrollLock", "Shift+ScrollLock");
        assert_eq!(
            keyboard.down("Shift", VK_SCROLL),
            Swallow(Some(SystemPeekPressed))
        );
        assert_eq!(
            keyboard.up("Shift", VK_SCROLL),
            Swallow(Some(SystemPeekReleased))
        );
        for held in ["Ctrl", "Alt", "Win", "Ctrl+Shift"] {
            assert_eq!(keyboard.down(held, VK_SCROLL), Pass, "{held}");
            assert_eq!(keyboard.up(held, VK_SCROLL), Pass, "{held}");
        }
    }

    #[test]
    fn modifiers_do_not_matter_once_the_key_is_down() {
        let mut keyboard = Keyboard::new("ScrollLock", "Shift+ScrollLock");
        keyboard.down("Shift", VK_SCROLL);
        assert_eq!(keyboard.down("", VK_SCROLL), Swallow(None), "key repeat");
        assert_eq!(
            keyboard.up("", VK_SCROLL),
            Swallow(Some(SystemPeekReleased))
        );
    }

    #[test]
    fn a_press_the_app_got_stays_with_the_app_until_the_key_goes_up() {
        let mut keyboard = Keyboard::new("ScrollLock", "Shift+ScrollLock");
        assert_eq!(keyboard.down("Alt", VK_SCROLL), Pass);
        assert_eq!(keyboard.down("", VK_SCROLL), Pass, "key repeat without Alt");
        assert_eq!(keyboard.up("", VK_SCROLL), Pass);
        assert_eq!(keyboard.down("", VK_SCROLL), Swallow(Some(PeekPressed)));
    }

    /// With Ctrl held Windows reports both ScrollLock and Pause as Break.
    #[test]
    fn scroll_lock_and_pause_are_recognised_with_ctrl_held() {
        let ctrl_break = |extended, down| Stroke {
            vk: VK_CANCEL,
            scan_code: 0x46,
            extended,
            down,
        };
        let ctrl = || modifiers("Ctrl");

        // Ctrl goes down while ScrollLock is held: its release still counts.
        let mut keyboard = Keyboard::new("ScrollLock", "Ctrl+Pause");
        keyboard.down("", VK_SCROLL);
        assert_eq!(
            keyboard.0.react(ctrl_break(false, false), keyboard.1, ctrl),
            Swallow(Some(PeekReleased))
        );
        assert_eq!(
            keyboard.0.react(ctrl_break(false, true), keyboard.1, ctrl),
            Pass
        );
        assert_eq!(
            keyboard.0.react(ctrl_break(true, true), keyboard.1, ctrl),
            Swallow(Some(SystemPeekPressed))
        );
    }

    #[test]
    fn two_different_keys_can_be_held_together() {
        let mut keyboard = Keyboard::new("F9", "Shift+7");
        assert_eq!(keyboard.down("", VK_F9), Swallow(Some(PeekPressed)));
        assert_eq!(
            keyboard.down("Shift", VK_7),
            Swallow(Some(SystemPeekPressed))
        );
        assert_eq!(keyboard.up("", VK_F9), Swallow(Some(PeekReleased)));
        assert_eq!(keyboard.up("", VK_7), Swallow(Some(SystemPeekReleased)));
    }

    /// Insert on the numeric keypad is reported as 0 once NumLock is on.
    #[test]
    fn a_key_whose_code_changes_while_held_is_still_released() {
        let numpad = |vk, down| Stroke {
            vk,
            scan_code: 0x52,
            extended: false,
            down,
        };
        let mut keyboard = Keyboard::new("Insert", "Shift+Insert");
        assert_eq!(
            keyboard
                .0
                .react(numpad(VK_INSERT, true), keyboard.1, Modifiers::default),
            Swallow(Some(PeekPressed))
        );
        assert_eq!(
            keyboard
                .0
                .react(numpad(VK_NUMPAD0, false), keyboard.1, Modifiers::default),
            Swallow(Some(PeekReleased))
        );
    }

    /// The release came while the screen was locked, or went to an elevated window.
    #[test]
    fn after_the_keys_are_forgotten_a_later_press_is_a_new_one() {
        let mut keyboard = Keyboard::new("F9", "Shift+F9");
        keyboard.down("", VK_F9);
        keyboard.0.forget_held();
        keyboard.wait(1200);
        assert_eq!(keyboard.down("", VK_F9), Swallow(Some(PeekPressed)));
        assert_eq!(keyboard.up("", VK_F9), Swallow(Some(PeekReleased)));
    }

    #[test]
    fn repeats_of_a_forgotten_key_do_not_press_it_again() {
        let mut keyboard = Keyboard::new("F9", "Shift+F9");
        keyboard.down("", VK_F9);
        keyboard.0.forget_held();
        for _ in 0..3 {
            keyboard.wait(1000);
            assert_eq!(keyboard.down("", VK_F9), Swallow(None));
        }
        assert_eq!(keyboard.up("", VK_F9), Swallow(None), "already forgotten");
        assert_eq!(keyboard.down("", VK_F9), Swallow(Some(PeekPressed)));
    }

    #[test]
    fn a_forgotten_press_the_app_got_does_not_hide_a_later_one() {
        let mut keyboard = Keyboard::new("F9", "Shift+F9");
        assert_eq!(keyboard.down("Alt", VK_F9), Pass);
        keyboard.0.forget_held();
        keyboard.wait(1200);
        assert_eq!(keyboard.down("", VK_F9), Swallow(Some(PeekPressed)));
    }

    #[test]
    fn a_repeat_is_expected_only_right_after_another_repeat() {
        let mut keyboard = Keyboard::new("F9", "Shift+F9");
        keyboard.down("", VK_F9);
        assert!(!keyboard.0.expects_repeat(), "the keyboard may not repeat");
        keyboard.down("", VK_F9);
        assert!(keyboard.0.expects_repeat());
        keyboard.down("", VK_A);
        assert!(!keyboard.0.expects_repeat(), "now A repeats");
        keyboard.down("", VK_F9);
        keyboard.up("", VK_F9);
        assert!(!keyboard.0.expects_repeat());
    }

    #[test]
    fn a_repeat_of_a_key_the_app_got_or_a_forgotten_one_is_not_expected() {
        let mut keyboard = Keyboard::new("F9", "Shift+F9");
        keyboard.down("Alt", VK_F9);
        keyboard.down("Alt", VK_F9);
        assert!(!keyboard.0.expects_repeat());
        keyboard.up("", VK_F9);

        keyboard.down("", VK_F9);
        keyboard.down("", VK_F9);
        keyboard.0.forget_held();
        assert!(!keyboard.0.expects_repeat());
        keyboard.down("", VK_F9);
        assert!(!keyboard.0.expects_repeat());
    }

    #[test]
    fn new_keys_apply_at_once_and_the_old_one_held_is_still_released() {
        let mut keyboard = Keyboard::new("F9", "Shift+F9");
        keyboard.down("", VK_F9);
        keyboard.0.set_keys(windows_keys("F10", "Shift+F10"));
        assert_eq!(keyboard.up("", VK_F9), Swallow(Some(PeekReleased)));
        assert_eq!(keyboard.down("", VK_F9), Pass);
        assert_eq!(keyboard.down("", VK_F10), Swallow(Some(PeekPressed)));
    }
}
