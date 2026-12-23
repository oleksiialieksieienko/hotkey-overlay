//! The monitors, in physical pixels as Windows has them and in logical pixels
//! as the core wants them.

use std::ptr;

use hotkey_overlay_core::{Monitor, MonitorId};
use windows_sys::Win32::Foundation::{LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{MONITORINFOF_PRIMARY, USER_DEFAULT_SCREEN_DPI};
use windows_sys::core::BOOL;

/// A monitor and where its top-left corner is, in physical pixels.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    pub monitor: Monitor,
    pub origin: (i32, i32),
}

impl Screen {
    /// The physical position of a point given in logical pixels of this monitor.
    pub fn physical(&self, x: u32, y: u32) -> POINT {
        POINT {
            x: self.origin.0 + (x * self.monitor.scale) as i32,
            y: self.origin.1 + (y * self.monitor.scale) as i32,
        }
    }
}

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
    let scale = scale(dpi.0);
    let RECT {
        left,
        top,
        right,
        bottom,
    } = info.rcMonitor;
    let monitor = Monitor {
        // Windows keeps handles within 32 bits.
        id: MonitorId(handle as usize as u32),
        x: left / scale as i32,
        y: top / scale as i32,
        width: (right - left).max(0) as u32 / scale,
        height: (bottom - top).max(0) as u32 / scale,
        scale,
    };
    let screen = Screen {
        monitor,
        origin: (left, top),
    };
    Some((info.dwFlags & MONITORINFOF_PRIMARY != 0, screen))
}

/// The whole scale nearest to `dpi`: the core has no fractional ones, so 125 %
/// counts as 100 % and 150 % as 200 %.
fn scale(dpi: u32) -> u32 {
    ((dpi + USER_DEFAULT_SCREEN_DPI / 2) / USER_DEFAULT_SCREEN_DPI).max(1)
}
