//! Where the Overlay goes: which monitor, and which area of it the "half /
//! half" layout fills.

use crate::{ActiveWindow, Monitor, MonitorId, Rect};

/// The monitor, as it was when placed, and the area of it, in logical pixels
/// relative to its top-left corner, that the Overlay's layout fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub monitor: Monitor,
    pub area: Rect,
}

/// Places the Overlay for the active `window` among `monitors`; `previous`
/// is where it went last. `None` only when there is no monitor.
///
/// - No App (no active window, or the shell): where it was; the whole of that
///   monitor if it changed since, the whole primary monitor if it is gone.
/// - Two monitors: the whole monitor without the window. More than two: the
///   primary one, or the first other if the window is on the primary one.
/// - One monitor: the wider free strip left or right of the window, the full
///   height of the monitor; the whole monitor when the window is maximized or
///   the strip is narrower than `min_side_percent` of the monitor width.
///
/// The primary monitor is the first in `monitors`.
pub fn place(
    monitors: &[Monitor],
    window: Option<&ActiveWindow>,
    min_side_percent: u32,
    previous: Option<Placement>,
) -> Option<Placement> {
    let primary = monitors.first()?;
    let stay = || match previous {
        Some(p) if monitors.contains(&p.monitor) => p,
        Some(p) => monitors
            .iter()
            .find(|m| m.id == p.monitor.id)
            .map_or_else(|| whole(primary), whole),
        None => whole(primary),
    };
    let Some(window) = window.filter(|w| !w.is_shell()) else {
        return Some(stay());
    };
    if let [monitor] = monitors {
        let area = strip(monitor, window, min_side_percent).unwrap_or(whole(monitor).area);
        return Some(Placement {
            area,
            ..whole(monitor)
        });
    }
    let Some(window_monitor) = monitor_of(monitors, window) else {
        return Some(stay());
    };
    let target = if monitors.len() == 2 || window_monitor == primary.id {
        monitors.iter().find(|m| m.id != window_monitor)
    } else {
        Some(primary)
    };
    Some(target.map_or_else(stay, whole))
}

/// The monitor `window` is on: the one the platform says, else the one with
/// the window's centre.
fn monitor_of(monitors: &[Monitor], window: &ActiveWindow) -> Option<MonitorId> {
    let geometry = &window.geometry;
    if let Some(id) = geometry
        .monitor
        .filter(|id| monitors.iter().any(|m| m.id == *id))
    {
        return Some(id);
    }
    let x = i64::from(geometry.x) + i64::from(geometry.width) / 2;
    let y = i64::from(geometry.y) + i64::from(geometry.height) / 2;
    monitors
        .iter()
        .find(|m| {
            let (left, top) = (i64::from(m.x), i64::from(m.y));
            (left..left + i64::from(m.width)).contains(&x)
                && (top..top + i64::from(m.height)).contains(&y)
        })
        .map(|m| m.id)
}

/// The whole of `monitor`.
fn whole(monitor: &Monitor) -> Placement {
    Placement {
        monitor: *monitor,
        area: Rect {
            x: 0,
            y: 0,
            width: monitor.width,
            height: monitor.height,
        },
    }
}

/// The wider free strip of `monitor` beside `window`, if wide enough.
fn strip(monitor: &Monitor, window: &ActiveWindow, min_side_percent: u32) -> Option<Rect> {
    let geometry = &window.geometry;
    if geometry.maximized {
        return None;
    }
    let width = i64::from(monitor.width);
    // The window's left and right edges, relative to the monitor and inside it.
    let x = i64::from(geometry.x) - i64::from(monitor.x);
    let left = x.clamp(0, width);
    let right = (x + i64::from(geometry.width)).clamp(0, width);
    let (x, strip_width) = if width - right > left {
        (right, width - right)
    } else {
        (0, left)
    };
    let narrowest = width * i64::from(min_side_percent) / 100;
    if strip_width == 0 || strip_width < narrowest {
        return None;
    }
    Some(Rect {
        x: x as u32,
        y: 0,
        width: strip_width as u32,
        height: monitor.height,
    })
}
