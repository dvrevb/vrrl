//! Linux X11 session.

mod input;
mod mouse_hook;
mod overlay;

use super::clipboard::{LinuxClipboard, LinuxNotifier};
use super::launch::LinuxLauncher;
use super::session::LogindSessionWatcher;
use super::{APP_PICKER_LABEL, DEFAULT_HOTKEY, MODIFIER_LABELS, PASTE_KEY, SHELLS};
use crate::core::model::SystemAction;
use crate::platform::file_storage::FileStorage;
use crate::platform::native_hotkey::NativeHotkey;
use crate::platform::unix::CurlWeb;
use crate::platform::{Features, Os, Platform, Session};

pub fn platform() -> Platform {
    Platform {
        os: Os::Linux,
        session: Some(Session::X11),
        features: Features {
            cursor_position: true,
            focus_restore: true,
            mouse_hold: true,
            paste: true,
        },
        modifier_labels: MODIFIER_LABELS,
        paste_key: PASTE_KEY,
        app_picker_label: APP_PICKER_LABEL,
        default_hotkey: DEFAULT_HOTKEY,
        shells: SHELLS,
        system_actions: &SystemAction::ALL,
        overlay: Box::new(overlay::X11Overlay::default()),
        hotkey: Box::new(NativeHotkey::default()),
        storage: Box::new(FileStorage),
        launcher: Box::new(LinuxLauncher),
        system: Box::new(input::X11System),
        clipboard: Box::new(LinuxClipboard::default()),
        input: Box::new(input::X11Input),
        notifier: Box::new(LinuxNotifier),
        web: Box::new(CurlWeb),
        session_watcher: Box::new(LogindSessionWatcher),
        mouse_hook: Some(Box::new(mouse_hook::X11MouseHook::default())),
    }
}
