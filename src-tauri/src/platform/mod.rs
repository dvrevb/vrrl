//! The platform layer.
//!
//! Every OS-specific line of vrrl lives under this module. The rest of the
//! app talks to the OS only through the traits below, via the `Platform`
//! value that `detect()` builds once at startup:
//!
//! - `windows/`: Windows
//! - `macos/`: macOS
//! - `linux/x11/`, `linux/wayland/`: Linux, chosen at runtime by session type
//!
//! `common` and `native_hotkey` hold helpers built on Tauri's own
//! cross-platform API that several implementations share. They contain no OS
//! checks.

use serde::Serialize;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, WebviewWindow};

use crate::core::geometry::{MonitorArea, Point};

mod common;
mod native_hotkey;

#[cfg(test)]
pub mod fake;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

// Each OS build constructs only its own variants of `Os`, `Session` and
// `HotkeyMode`, so the others look unused there.
#[allow(dead_code, reason = "variants are constructed by other OS modules")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Windows,
    Macos,
    Linux,
}

#[allow(dead_code, reason = "variants are constructed by other OS modules")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Session {
    X11,
    Wayland,
}

/// How the wheel's shortcut is bound.
#[allow(dead_code, reason = "variants are constructed by other OS modules")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HotkeyMode {
    /// vrrl registers the shortcut itself.
    Native,
    /// The desktop's GlobalShortcuts portal owns the binding.
    Portal,
    /// No shortcut API: the user binds `vrrl --open` in their desktop.
    External,
}

/// What this platform can do. The frontend hides what isn't supported.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    pub cursor_position: bool,
    pub focus_restore: bool,
    pub mouse_hold: bool,
    pub paste: bool,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct ModifierLabels {
    pub ctrl: &'static str,
    pub alt: &'static str,
    pub shift: &'static str,
    pub meta: &'static str,
}

/// Sent to the frontend by `get_platform_info`. Mirrors `src/shared/types.ts`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: Os,
    pub session: Option<Session>,
    pub hotkey_mode: HotkeyMode,
    pub hotkey: Option<String>,
    pub features: Features,
    pub modifier_labels: ModifierLabels,
    pub paste_key: &'static str,
    pub app_picker_label: &'static str,
}

/// Opaque handle to whatever had focus before the wheel opened
/// (a window handle, a process id, …, depending on the platform).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusToken(pub u64);

/// What the platform knew when the wheel was asked to open.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OverlayContext {
    /// Global cursor position in physical pixels, when the platform can read it.
    pub cursor: Option<Point>,
    /// The monitor under the cursor, when known.
    pub monitor: Option<MonitorArea>,
    pub prev_focus: Option<FocusToken>,
}

/// The wheel window, focus handling and the app's presence on screen.
pub trait Overlay: Send + Sync {
    /// Runs once during startup, before any window is created.
    fn setup(&self, _app: &AppHandle) -> anyhow::Result<()> {
        Ok(())
    }

    /// Read the cursor, its monitor and the focused window. Called before
    /// the wheel takes focus.
    fn capture(&self, app: &AppHandle) -> OverlayContext;

    /// Apply window flags the cross-platform builder can't express. Runs once,
    /// right after the hidden wheel window is created.
    fn prepare_wheel(&self, window: &WebviewWindow) -> anyhow::Result<()>;

    /// Place, show and focus the wheel window.
    fn show_wheel(&self, window: &WebviewWindow, ctx: &OverlayContext) -> anyhow::Result<()>;

    /// Called after the wheel window was hidden.
    fn wheel_hidden(&self, _window: &WebviewWindow) {}

    /// Give focus back to what had it before the wheel opened.
    fn restore_focus(&self, token: FocusToken);

    /// The Settings window is about to open.
    fn settings_opened(&self, _app: &AppHandle) {}

    /// The Settings window was closed.
    fn settings_closed(&self, _app: &AppHandle) {}
}

pub type TriggerFn = Box<dyn Fn() + Send + Sync + 'static>;

/// The global shortcut that opens the wheel.
pub trait Hotkey: Send + Sync {
    fn mode(&self) -> HotkeyMode;

    /// Bind `accelerator` (Tauri syntax, e.g. `Ctrl+Alt+Space`) to `on_trigger`.
    /// Implementations that bind asynchronously return `Ok` once binding has
    /// started and report failures through `mode()` and the log.
    fn register(&self, app: &AppHandle, accelerator: &str, on_trigger: TriggerFn) -> anyhow::Result<()>;

    /// The shortcut as currently bound, when known.
    fn bound(&self) -> Option<String>;
}

/// Everything the rest of the app needs from the OS.
pub struct Platform {
    pub os: Os,
    pub session: Option<Session>,
    pub features: Features,
    pub modifier_labels: ModifierLabels,
    pub paste_key: &'static str,
    pub app_picker_label: &'static str,
    /// Shortcut used until the user picks one in Settings.
    pub default_hotkey: &'static str,
    pub overlay: Box<dyn Overlay>,
    pub hotkey: Box<dyn Hotkey>,
}

impl Platform {
    pub fn info(&self) -> PlatformInfo {
        PlatformInfo {
            os: self.os,
            session: self.session,
            hotkey_mode: self.hotkey.mode(),
            hotkey: self.hotkey.bound(),
            features: self.features,
            modifier_labels: self.modifier_labels,
            paste_key: self.paste_key,
            app_picker_label: self.app_picker_label,
        }
    }
}

/// Build the platform for the OS (compile time) and, on Linux, the session
/// type (runtime).
pub fn detect() -> Platform {
    #[cfg(windows)]
    use self::windows as os;
    #[cfg(target_os = "macos")]
    use self::macos as os;
    #[cfg(target_os = "linux")]
    use self::linux as os;

    os::platform()
}

impl Platform {
    /// One line for the startup log, e.g. `Linux (Wayland)`.
    pub fn describe(&self) -> String {
        match self.session {
            Some(session) => format!("{:?} ({session:?})", self.os),
            None => format!("{:?}", self.os),
        }
    }
}

/// Lock a mutex, recovering the data if a previous holder panicked.
/// Platform state is simple enough that a poisoned lock is still usable.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_reports_the_hotkey_implementation() {
        let platform = fake::platform();
        let info = platform.info();
        assert_eq!(info.hotkey_mode, HotkeyMode::Native);
        assert_eq!(info.hotkey.as_deref(), Some("Ctrl+Alt+Space"));
    }

    #[test]
    fn info_serializes_in_camel_case() {
        let json = serde_json::to_value(fake::platform().info()).expect("serializes");
        assert_eq!(json["os"], "windows");
        assert_eq!(json["hotkeyMode"], "native");
        assert_eq!(json["features"]["cursorPosition"], true);
        assert_eq!(json["modifierLabels"]["meta"], "Win");
        assert!(json["session"].is_null());
    }
}
