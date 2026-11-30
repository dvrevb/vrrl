//! Linux Wayland session (best-effort: see the plan's "Known limits").

mod overlay;
mod portal_hotkey;

use super::clipboard::{CopyOnlyInput, LinuxClipboard, LinuxNotifier};
use super::launch::LinuxLauncher;
use super::session::LogindSessionWatcher;
use super::system::LinuxSystem;
use super::{APP_PICKER_LABEL, DEFAULT_HOTKEY, MODIFIER_LABELS, PASTE_KEY, SHELLS};
use crate::core::model::SystemAction;
use crate::platform::file_storage::FileStorage;
use crate::platform::unix::CurlWeb;
use crate::platform::{Features, Os, Platform, Session};

/// Wayland has no protocol for showing the desktop.
const SYSTEM_ACTIONS: &[SystemAction] = &[
    SystemAction::Lock,
    SystemAction::Sleep,
    SystemAction::Restart,
    SystemAction::Shutdown,
    SystemAction::PlayPause,
    SystemAction::NextTrack,
    SystemAction::PreviousTrack,
    SystemAction::Mute,
    SystemAction::VolumeUp,
    SystemAction::VolumeDown,
    SystemAction::Screenshot,
    SystemAction::TaskManager,
    SystemAction::EmptyTrash,
    SystemAction::ToggleDarkMode,
];

pub fn platform() -> Platform {
    Platform {
        os: Os::Linux,
        session: Some(Session::Wayland),
        features: Features {
            cursor_position: false,
            focus_restore: false,
            mouse_hold: false,
            paste: false,
        },
        modifier_labels: MODIFIER_LABELS,
        paste_key: PASTE_KEY,
        app_picker_label: APP_PICKER_LABEL,
        default_hotkey: DEFAULT_HOTKEY,
        shells: SHELLS,
        system_actions: SYSTEM_ACTIONS,
        overlay: Box::new(overlay::WaylandOverlay),
        hotkey: Box::new(portal_hotkey::PortalHotkey::default()),
        storage: Box::new(FileStorage),
        launcher: Box::new(LinuxLauncher),
        system: Box::new(LinuxSystem),
        clipboard: Box::new(LinuxClipboard::default()),
        input: Box::new(CopyOnlyInput),
        notifier: Box::new(LinuxNotifier),
        web: Box::new(CurlWeb),
        session_watcher: Box::new(LogindSessionWatcher),
        // Wayland doesn't let apps see or hold back other apps' mouse buttons.
        mouse_hook: None,
    }
}
