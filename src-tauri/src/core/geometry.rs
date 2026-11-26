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
}
