//! The low-level keyboard hook, on a thread of its own: Windows silently
//! removes a hook that is slow to answer, so it must not wait for rendering.

use std::cell::RefCell;
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender, TryIter};
use std::time::Instant;

use hotkey_overlay_core::{Modifiers, WindowsKeys};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::keys::{PeekEvent, PeekKeys, Reaction, Stroke};
use crate::{Error, last_error};

/// A Peek key event and when the hook got it.
pub type TimedEvent = (PeekEvent, Instant);

/// Posted to the hook thread when there is a request in its channel.
const REQUEST: u32 = WM_APP;

/// How long, in milliseconds, a held Peek key that was repeating may stay
/// silent. The slowest repeat rate, set in FilterKeys, is one in 2 seconds.
const LONGEST_SILENCE: u32 = 2500;

/// What the main thread asks of the hook thread.
enum Request {
    ForgetHeld,
    SetKeys(WindowsKeys),
}

/// The hook, as the main thread sees it.
pub struct KeyboardHook {
    thread: u32,
    requests: Sender<Request>,
    events: Receiver<TimedEvent>,
}

impl KeyboardHook {
    /// The events that came since the last call.
    pub fn events(&self) -> TryIter<'_, TimedEvent> {
        self.events.try_iter()
    }

    /// Forgets the keys held, whose release the hook may not see;
    /// [`PeekEvent::Lost`] follows.
    pub fn forget_held(&self) {
        self.request(Request::ForgetHeld);
    }

    /// Listens to `keys` from now on.
    pub fn set_keys(&self, keys: WindowsKeys) {
        self.request(Request::SetKeys(keys));
    }

    fn request(&self, request: Request) {
        // Both fail only if the hook thread is gone.
        let sent = self.requests.send(request).is_ok()
            && unsafe { PostThreadMessageW(self.thread, REQUEST, 0, 0) } != 0;
        if !sent {
            log::error!("The keyboard hook does not answer");
        }
    }
}

/// What the hook procedure works with; it runs on the hook thread only.
struct Hook {
    keys: PeekKeys,
    /// The timer that runs while a repeat of a Peek key is expected.
    silence: Option<usize>,
    events: Sender<TimedEvent>,
    window: HWND,
    message: u32,
}

impl Hook {
    fn send(&self, event: PeekEvent) {
        // Fails only while the program is exiting.
        let _ = self.events.send((event, Instant::now()));
        unsafe { PostMessageW(self.window, self.message, 0, 0) };
    }

    fn forget_held(&mut self) {
        self.keys.forget_held();
        self.watch_silence();
        self.send(PeekEvent::Lost);
    }

    /// Starts the timer over while a repeat is expected, else stops it. The
    /// state of the key cannot be asked for: Windows does not record a press
    /// that the hook hides from the App.
    fn watch_silence(&mut self) {
        if self.keys.expects_repeat() {
            let timer = self.silence.unwrap_or(0);
            let timer = unsafe { SetTimer(ptr::null_mut(), timer, LONGEST_SILENCE, None) };
            self.silence = (timer != 0).then_some(timer);
        } else if let Some(timer) = self.silence.take() {
            unsafe { KillTimer(ptr::null_mut(), timer) };
        }
    }
}

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

/// Starts listening to the keyboard, until the program exits. After each event
/// it puts in the channel it posts `message` to `window`.
pub fn start(keys: WindowsKeys, window: HWND, message: u32) -> Result<KeyboardHook, Error> {
    let (events, received_events) = mpsc::channel();
    let (requests, received_requests) = mpsc::channel();
    let (ready, installed) = mpsc::channel();
    // A window handle is just a number, valid on every thread.
    let window = window as usize;
    std::thread::Builder::new()
        .name("keyboard-hook".to_owned())
        .spawn(move || {
            HOOK.set(Some(Hook {
                keys: PeekKeys::new(keys),
                silence: None,
                events,
                window: window as HWND,
                message,
            }));
            // Makes the message queue of the thread, so that requests get in.
            let mut received = MSG::default();
            unsafe { PeekMessageW(&mut received, ptr::null_mut(), 0, 0, PM_NOREMOVE) };
            let hook = unsafe {
                SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(on_key),
                    GetModuleHandleW(ptr::null()),
                    0,
                )
            };
            let result = if hook.is_null() {
                Err(last_error("Cannot install the keyboard hook").to_string())
            } else {
                Ok(unsafe { GetCurrentThreadId() })
            };
            let failed = result.is_err();
            let _ = ready.send(result);
            if failed {
                return;
            }
            // Windows calls the hook while this thread waits for a message.
            while unsafe { GetMessageW(&mut received, ptr::null_mut(), 0, 0) } > 0 {
                match received.message {
                    REQUEST => received_requests.try_iter().for_each(carry_out),
                    WM_TIMER => {
                        log::debug!("The Peek key fell silent: its release was missed");
                        carry_out(Request::ForgetHeld);
                    }
                    _ => {}
                }
            }
        })?;
    let thread = installed.recv()??;
    Ok(KeyboardHook {
        thread,
        requests,
        events: received_events,
    })
}

fn carry_out(request: Request) {
    HOOK.with_borrow_mut(|hook| {
        let Some(hook) = hook else {
            return;
        };
        match request {
            Request::ForgetHeld => hook.forget_held(),
            Request::SetKeys(keys) => hook.keys.set_keys(keys),
        }
    });
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // For HC_ACTION Windows passes a pointer to this struct.
        let key = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let stroke = Stroke {
            vk: key.vkCode as VIRTUAL_KEY,
            scan_code: key.scanCode,
            extended: key.flags & LLKHF_EXTENDED != 0,
            down: key.flags & LLKHF_UP == 0,
        };
        if swallows(stroke) {
            return 1;
        }
    }
    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

/// Passes on the event `stroke` is, if any; returns whether to hide it from the App.
fn swallows(stroke: Stroke) -> bool {
    HOOK.with_borrow_mut(|hook| {
        let Some(hook) = hook else {
            return false;
        };
        let reaction = hook.keys.react(stroke, Instant::now(), held_modifiers);
        hook.watch_silence();
        match reaction {
            Reaction::Pass => false,
            Reaction::Swallow(event) => {
                if let Some(event) = event {
                    hook.send(event);
                }
                true
            }
        }
    })
}

/// The modifiers held now. Asked from Windows rather than followed in the hook,
/// which misses keys released on the lock screen or over an elevated window.
fn held_modifiers() -> Modifiers {
    // The highest bit, the sign, says that the key is down.
    let held = |vk: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
    Modifiers {
        ctrl: held(VK_CONTROL),
        alt: held(VK_MENU),
        shift: held(VK_SHIFT),
        win: held(VK_LWIN) || held(VK_RWIN),
    }
}
