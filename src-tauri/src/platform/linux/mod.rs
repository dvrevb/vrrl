//! Linux implementations. The session type picks X11 or Wayland at runtime.
//!
//! The session decides, not the GDK backend: under Wayland, X11 grabs made
//! through XWayland aren't global, so XWayland doesn't count as X11 here.

mod clipboard;
mod desktop_entry;
mod icons;
mod launch;
mod session;
mod system;
mod wayland;
mod x11;
mod xdg;

use super::{ModifierLabels, Platform, Session};
use crate::core::model::Shell;

const MODIFIER_LABELS: ModifierLabels = ModifierLabels {
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
    meta: "Super",
    joiner: "+",
};
const PASTE_KEY: &str = "Ctrl+V";
const APP_PICKER_LABEL: &str = "Installed apps";
const DEFAULT_HOTKEY: &str = "Ctrl+Alt+Space";
const SHELLS: &[Shell] = &[Shell::Bash, Shell::Sh, Shell::Zsh, Shell::Pwsh];

pub fn platform() -> Platform {
    let session = session_from_env(
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
    );
    match session {
        Session::Wayland => wayland::platform(),
        Session::X11 => x11::platform(),
    }
}

fn session_from_env(session_type: Option<&str>, wayland_display: bool) -> Session {
    match session_type.map(str::to_ascii_lowercase).as_deref() {
        Some("wayland") => Session::Wayland,
        Some("x11") => Session::X11,
        _ if wayland_display => Session::Wayland,
        _ => Session::X11,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_type_decides() {
        assert_eq!(session_from_env(Some("wayland"), false), Session::Wayland);
        assert_eq!(session_from_env(Some("x11"), true), Session::X11);
        assert_eq!(session_from_env(Some("Wayland"), false), Session::Wayland);
    }

    #[test]
    fn falls_back_to_wayland_display() {
        assert_eq!(session_from_env(None, true), Session::Wayland);
        assert_eq!(session_from_env(Some("tty"), true), Session::Wayland);
        assert_eq!(session_from_env(None, false), Session::X11);
    }
}
