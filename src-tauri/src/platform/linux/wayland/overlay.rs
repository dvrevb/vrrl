//! Wheel window on Wayland.
//!
//! Clients can't read the global cursor, position their windows or stay on
//! top. The wheel window goes fullscreen on whichever output the compositor
//! picks, and the frontend places the wheel at the first pointer event.
//! Focus returns to the previous window at the compositor's discretion.

use tauri::{AppHandle, WebviewWindow};

use crate::platform::{FocusToken, Overlay, OverlayContext};

pub struct WaylandOverlay;

impl Overlay for WaylandOverlay {
    fn capture(&self, _app: &AppHandle) -> OverlayContext {
        OverlayContext::default()
    }

    fn prepare_wheel(&self, _window: &WebviewWindow) -> anyhow::Result<()> {
        Ok(())
    }

    fn show_wheel(&self, window: &WebviewWindow, _ctx: &OverlayContext) -> anyhow::Result<()> {
        window.set_fullscreen(true)?;
        window.show()?;
        window.set_focus()?;
        Ok(())
    }

    fn restore_focus(&self, _token: FocusToken) {}
}
