//! Helpers on top of Tauri's cross-platform window API, shared by the
//! implementations that can read the cursor and position windows
//! (Windows, macOS, Linux X11). No OS checks in here.

use tauri::{AppHandle, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::core::geometry::{MonitorArea, Point};

/// The cursor (physical pixels) and the monitor under it.
pub fn cursor_and_monitor(app: &AppHandle) -> (Option<Point>, Option<MonitorArea>) {
    let cursor = match app.cursor_position() {
        Ok(p) => p,
        Err(e) => {
            log::warn!("Couldn't read the cursor position: {e}");
            return (None, primary_area(app));
        }
    };
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)
        .ok()
        .flatten()
        .map(|m| area(&m))
        .or_else(|| primary_area(app));
    (Some(Point { x: cursor.x, y: cursor.y }), monitor)
}

/// Cover `monitor` with the window, then show and focus it.
pub fn show_covering(window: &WebviewWindow, monitor: Option<MonitorArea>) -> anyhow::Result<()> {
    if let Some(m) = monitor {
        // Position first so the window takes the target monitor's scale
        // before it's resized.
        window.set_position(PhysicalPosition::new(m.x, m.y))?;
        window.set_size(PhysicalSize::new(m.width, m.height))?;
    }
    window.show()?;
    window.set_focus()?;
    Ok(())
}

fn primary_area(app: &AppHandle) -> Option<MonitorArea> {
    app.primary_monitor().ok().flatten().map(|m| area(&m))
}

fn area(monitor: &Monitor) -> MonitorArea {
    let position = monitor.position();
    let size = monitor.size();
    MonitorArea {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
        scale: monitor.scale_factor(),
    }
}
