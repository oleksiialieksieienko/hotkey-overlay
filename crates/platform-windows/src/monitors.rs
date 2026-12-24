//! The list of monitors, as Windows gives it.

use std::ptr;

use hotkey_overlay_core::{MonitorId, Scale};
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{MONITORINFOF_PRIMARY, USER_DEFAULT_SCREEN_DPI};
use windows_sys::core::BOOL;

use crate::screen::Screen;

/// All monitors, the primary one first.
pub fn screens() -> Vec<Screen> {
    let mut handles: Vec<HMONITOR> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(collect),
            &raw mut handles as LPARAM,
        )
    };
    let mut screens: Vec<(bool, Screen)> = handles.into_iter().filter_map(screen).collect();
    screens.sort_by_key(|(primary, _)| !primary);
    screens.into_iter().map(|(_, screen)| screen).collect()
}

unsafe extern "system" fn collect(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    handles: LPARAM,
) -> BOOL {
    // The pointer `screens` passed; it outlives the enumeration.
    unsafe { &mut *(handles as *mut Vec<HMONITOR>) }.push(monitor);
    1
}

/// How the core knows the monitor `handle`. Windows keeps handles within 32 bits.
pub fn id(handle: HMONITOR) -> MonitorId {
    MonitorId(handle as usize as u32)
}

/// The monitor `handle` and whether it is the primary one; `None` if it is gone.
fn screen(handle: HMONITOR) -> Option<(bool, Screen)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(handle, &mut info) } == 0 {
        return None;
    }
    let mut dpi = (USER_DEFAULT_SCREEN_DPI, USER_DEFAULT_SCREEN_DPI);
    // On failure the DPI stays the default one.
    unsafe { GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi.0, &mut dpi.1) };
    let screen = Screen::new(id(handle), info.rcMonitor, Scale::from_dpi(dpi.0));
    Some((info.dwFlags & MONITORINFOF_PRIMARY != 0, screen))
}
