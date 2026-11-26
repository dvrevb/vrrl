//! Wheel window, focus and Dock presence on macOS.
//!
//! vrrl runs as an accessory app (no Dock icon, no menu bar). While Settings
//! is open it switches to a regular app so the Dock icon and the Edit menu
//! appear and ⌘C/⌘V work in text fields.

use objc2_app_kit::{
    NSApplicationActivationOptions, NSRunningApplication, NSStatusWindowLevel, NSWindow,
    NSWindowCollectionBehavior, NSWorkspace,
};
use tauri::{ActivationPolicy, AppHandle, WebviewWindow};

use crate::platform::common;
use crate::platform::{FocusToken, Overlay, OverlayContext};

pub struct MacOverlay;

impl Overlay for MacOverlay {
    fn setup(&self, app: &AppHandle) -> anyhow::Result<()> {
        app.set_activation_policy(ActivationPolicy::Accessory)?;
        Ok(())
    }

    fn capture(&self, app: &AppHandle) -> OverlayContext {
        let (cursor, monitor) = common::cursor_and_monitor(app);
        let own_pid = std::process::id() as i32;
        let pid = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|a| a.processIdentifier())
            .filter(|&pid| pid > 0 && pid != own_pid);
        OverlayContext {
            cursor,
            monitor,
            prev_focus: pid.map(|pid| FocusToken(pid as u64)),
        }
    }

    fn prepare_wheel(&self, window: &WebviewWindow) -> anyhow::Result<()> {
        let ns_window = window.ns_window()?.cast::<NSWindow>();
        // SAFETY: Tauri returns the wheel's live NSWindow, and setup runs on
        // the main thread as AppKit requires.
        unsafe {
            let ns_window = &*ns_window;
            // Above fullscreen apps, on every Space.
            ns_window.setLevel(NSStatusWindowLevel);
            ns_window.setCollectionBehavior(
                ns_window.collectionBehavior()
                    | NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary,
            );
        }
        Ok(())
    }

    fn show_wheel(&self, window: &WebviewWindow, ctx: &OverlayContext) -> anyhow::Result<()> {
        common::show_covering(window, ctx.monitor)
    }

    fn restore_focus(&self, token: FocusToken) {
        let Ok(pid) = i32::try_from(token.0) else {
            return;
        };
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
            app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }

    fn settings_opened(&self, app: &AppHandle) {
        if let Err(e) = app.set_activation_policy(ActivationPolicy::Regular) {
            log::warn!("Couldn't switch to the regular activation policy: {e}");
        }
    }

    fn settings_closed(&self, app: &AppHandle) {
        if let Err(e) = app.set_activation_policy(ActivationPolicy::Accessory) {
            log::warn!("Couldn't switch back to the accessory activation policy: {e}");
        }
    }
}
