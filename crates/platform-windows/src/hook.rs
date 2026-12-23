//! The low-level keyboard hook, on a thread of its own: Windows silently
//! removes a hook that is slow to answer, so it must not wait for rendering.

use std::cell::RefCell;
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use hotkey_overlay_core::{Modifiers, WindowsKeys};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::keys::{PeekEvent, PeekKeys, Reaction, Stroke};
use crate::{Error, last_error};

/// A Peek key event and when the hook got it.
pub type TimedEvent = (PeekEvent, Instant);

/// What the hook procedure works with; it runs on the hook thread only.
struct Hook {
    keys: PeekKeys,
    events: Sender<TimedEvent>,
    window: HWND,
    message: u32,
}

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

/// Starts listening to the keyboard, until the program exits. After each event
/// it puts in the channel it posts `message` to `window`.
pub fn start(keys: WindowsKeys, window: HWND, message: u32) -> Result<Receiver<TimedEvent>, Error> {
    let (events, receiver) = mpsc::channel();
    let (ready, installed) = mpsc::channel();
    // A window handle is just a number, valid on every thread.
    let window = window as usize;
    std::thread::Builder::new()
        .name("keyboard-hook".to_owned())
        .spawn(move || {
            HOOK.set(Some(Hook {
                keys: PeekKeys::new(keys),
                events,
                window: window as HWND,
                message,
            }));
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
                Ok(())
            };
            let failed = result.is_err();
            let _ = ready.send(result);
            if failed {
                return;
            }
            // Windows calls the hook while this thread waits for a message;
            // none is ever posted to it.
            let mut message = MSG::default();
            while unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) } > 0 {}
        })?;
    installed.recv()??;
    Ok(receiver)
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
        match hook.keys.react(stroke, held_modifiers) {
            Reaction::Pass => false,
            Reaction::Swallow(event) => {
                if let Some(event) = event {
                    // Fails only while the program is exiting.
                    let _ = hook.events.send((event, Instant::now()));
                    unsafe { PostMessageW(hook.window, hook.message, 0, 0) };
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
