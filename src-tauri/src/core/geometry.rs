//! Screen geometry shared by every platform.

use serde::Serialize;

/// A point. Units depend on context: physical pixels on the Rust side,
/// CSS pixels once converted for the webview.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A monitor's area in physical pixels, plus its scale factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonitorArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

/// A size in logical (CSS) pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// A window's size and its smallest size for a screen whose usable area
/// (without the taskbar) is `room`, all in logical pixels: `preferred`
/// where it fits in 90% of the room, else that 90%, which also caps the
/// smallest size. A 1080p screen at 150% has about 1280×672 to offer.
pub fn fit_window(preferred: Size, minimum: Size, room: Size) -> (Size, Size) {
    let width = (room.width * 0.9).floor();
    let height = (room.height * 0.9).floor();
    (
        Size {
            width: preferred.width.min(width),
            height: preferred.height.min(height),
        },
        Size {
            width: minimum.width.min(width),
            height: minimum.height.min(height),
        },
    )
}

/// Convert a global cursor position (physical pixels) into CSS pixels inside
/// a window that exactly covers `monitor`.
pub fn cursor_in_window(cursor: Point, monitor: &MonitorArea) -> Point {
    let scale = if monitor.scale > 0.0 { monitor.scale } else { 1.0 };
    Point {
        x: (cursor.x - f64::from(monitor.x)) / scale,
        y: (cursor.y - f64::from(monitor.y)) / scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(x: i32, y: i32, scale: f64) -> MonitorArea {
        MonitorArea {
            x,
            y,
            width: 2560,
            height: 1440,
            scale,
        }
    }

    #[test]
    fn primary_monitor_at_100_percent() {
        let p = cursor_in_window(Point { x: 300.0, y: 200.0 }, &monitor(0, 0, 1.0));
        assert_eq!(p, Point { x: 300.0, y: 200.0 });
    }

    #[test]
    fn offset_monitor_at_150_percent() {
        let p = cursor_in_window(Point { x: 2860.0, y: 450.0 }, &monitor(2560, 0, 1.5));
        assert_eq!(p, Point { x: 200.0, y: 300.0 });
    }

    #[test]
    fn monitor_left_of_primary_has_negative_origin() {
        let p = cursor_in_window(Point { x: -1000.0, y: 100.0 }, &monitor(-1920, 0, 1.0));
        assert_eq!(p, Point { x: 920.0, y: 100.0 });
    }

    #[test]
    fn zero_scale_is_treated_as_one() {
        let p = cursor_in_window(Point { x: 10.0, y: 10.0 }, &monitor(0, 0, 0.0));
        assert_eq!(p, Point { x: 10.0, y: 10.0 });
    }

    const PREFERRED: Size = Size {
        width: 1120.0,
        height: 720.0,
    };
    const MINIMUM: Size = Size {
        width: 720.0,
        height: 520.0,
    };

    fn size(width: f64, height: f64) -> Size {
        Size { width, height }
    }

    #[test]
    fn a_roomy_screen_gets_the_preferred_size() {
        assert_eq!(fit_window(PREFERRED, MINIMUM, size(2560.0, 1392.0)), (PREFERRED, MINIMUM));
    }

    #[test]
    fn a_1080p_screen_at_150_percent_gets_a_shorter_window() {
        let (window, smallest) = fit_window(PREFERRED, MINIMUM, size(1280.0, 672.0));
        assert_eq!(window, size(1120.0, 604.0));
        assert_eq!(smallest, MINIMUM);
    }

    #[test]
    fn a_1080p_screen_at_200_percent_caps_the_smallest_size_too() {
        let (window, smallest) = fit_window(PREFERRED, MINIMUM, size(960.0, 516.0));
        assert_eq!(window, size(864.0, 464.0));
        assert_eq!(smallest, size(720.0, 464.0));
    }
}
