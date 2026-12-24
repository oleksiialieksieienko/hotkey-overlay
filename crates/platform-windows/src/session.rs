//! Moments when the hook stops seeing the keyboard: the screen gets locked, or
//! another desktop takes over, as for a UAC prompt or Ctrl+Alt+Del.

use std::cell::Cell;
use std::ptr;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::last_error;

thread_local! {
    /// The window to report a change of desktop to, and the message for it.
    static TARGET: Cell<Option<(HWND, u32)>> = const { Cell::new(None) };
}

/// Has Windows send `WM_WTSSESSION_CHANGE` to `window` when the screen gets
/// locked, and posts `desktop_switched` to it when another desktop comes up,
/// until the program exits. `window` belongs to this thread. Without either the
/// program works on; that is logged.
pub fn watch(window: HWND, desktop_switched: u32) {
    if unsafe { WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) } == 0 {
        let error = last_error("Locking the screen will not hide the Overlay");
        log::warn!("{error}");
    }
    TARGET.set(Some((window, desktop_switched)));
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_DESKTOPSWITCH,
            EVENT_SYSTEM_DESKTOPSWITCH,
            ptr::null_mut(),
            Some(on_switch),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if hook.is_null() {
        let error = last_error("Cannot watch for UAC prompts");
        log::warn!("{error}");
    }
}

unsafe extern "system" fn on_switch(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if let Some((window, message)) = TARGET.get() {
        unsafe { PostMessageW(window, message, 0, 0) };
    }
}
