//! A monitor in the physical pixels of Windows and in the logical pixels of the
//! core. Only arithmetic, so it is tested on any system.

use hotkey_overlay_core::{Monitor, MonitorId, Scale, WindowGeometry};
use windows_sys::Win32::Foundation::{POINT, RECT};

/// A monitor and its edges in physical pixels.
#[derive(Clone, Copy)]
pub struct Screen {
    pub monitor: Monitor,
    pub edges: RECT,
}

impl PartialEq for Screen {
    fn eq(&self, other: &Self) -> bool {
        let corners = |r: &RECT| (r.left, r.top, r.right, r.bottom);
        self.monitor == other.monitor && corners(&self.edges) == corners(&other.edges)
    }
}

impl Screen {
    /// The monitor `id` with these `edges` at this `scale`.
    pub fn new(id: MonitorId, edges: RECT, scale: Scale) -> Self {
        let length = |from: i32, to: i32| scale.logical_floor((to - from).max(0)) as u32;
        Self {
            monitor: Monitor {
                id,
                x: scale.logical_floor(edges.left),
                y: scale.logical_floor(edges.top),
                width: length(edges.left, edges.right),
                height: length(edges.top, edges.bottom),
                scale,
            },
            edges,
        }
    }

    /// The physical position of a point given in logical pixels of this monitor.
    pub fn physical(&self, x: u32, y: u32) -> POINT {
        let scale = self.monitor.scale;
        POINT {
            x: self.edges.left + scale.physical_position(x) as i32,
            y: self.edges.top + scale.physical_position(y) as i32,
        }
    }

    /// Where the window with the edges `rect`, in physical pixels, is: the
    /// smallest logical rectangle that covers it.
    pub fn window_geometry(&self, rect: RECT, zoomed: bool) -> WindowGeometry {
        let Monitor {
            id, x, y, scale, ..
        } = self.monitor;
        let full_screen = rect.left <= self.edges.left
            && rect.top <= self.edges.top
            && rect.right >= self.edges.right
            && rect.bottom >= self.edges.bottom;
        let left = scale.logical_floor(rect.left - self.edges.left);
        let top = scale.logical_floor(rect.top - self.edges.top);
        let right = scale.logical_ceil(rect.right - self.edges.left);
        let bottom = scale.logical_ceil(rect.bottom - self.edges.top);
        WindowGeometry {
            monitor: Some(id),
            x: x + left,
            y: y + top,
            width: (right - left).max(0) as u32,
            height: (bottom - top).max(0) as u32,
            maximized: zoomed || full_screen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    /// A 2560×1440 monitor at 150 %, right of a 1920-wide one.
    fn right_screen() -> Screen {
        Screen::new(
            MonitorId(2),
            rect(1920, 0, 4480, 1440),
            Scale::from_dpi(144),
        )
    }

    #[test]
    fn the_monitor_is_measured_in_its_own_logical_pixels() {
        let monitor = right_screen().monitor;
        assert_eq!((monitor.x, monitor.y), (1280, 0));
        assert_eq!((monitor.width, monitor.height), (1706, 960));
    }

    #[test]
    fn logical_points_go_back_to_the_physical_ones_of_the_monitor() {
        let point = right_screen().physical(100, 11);
        assert_eq!((point.x, point.y), (1920 + 150, 16));
    }

    #[test]
    fn a_window_is_placed_relative_to_its_monitor_and_covered_whole() {
        let geometry = right_screen().window_geometry(rect(2020, 100, 3021, 700), false);
        assert_eq!(geometry.monitor, Some(MonitorId(2)));
        // 100 / 1.5 = 66.7 and 1101 / 1.5 = 734.
        assert_eq!((geometry.x, geometry.width), (1280 + 66, 734 - 66));
        assert_eq!((geometry.y, geometry.height), (66, 467 - 66));
        assert!(!geometry.maximized);
    }

    #[test]
    fn a_window_over_the_whole_monitor_counts_as_maximized() {
        let screen = right_screen();
        let maximized = |edges| screen.window_geometry(edges, false).maximized;
        assert!(maximized(rect(1920, 0, 4480, 1440)));
        assert!(!maximized(rect(1920, 0, 4479, 1440)), "a pixel is free");
        assert!(!maximized(rect(1921, 0, 4480, 1440)));
        assert!(
            screen
                .window_geometry(rect(1930, 0, 4000, 1400), true)
                .maximized
        );
    }
}
