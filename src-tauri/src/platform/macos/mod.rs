//! macOS implementation. Written alongside Windows but not built or tested
//! until milestone 9 (a real Mac).

mod launch;
mod mouse_hook;
mod overlay;
mod session;
mod system;

use super::file_storage::FileStorage;
use super::native_hotkey::NativeHotkey;
use super::unix::CurlWeb;
use super::{Features, ModifierLabels, Os, Platform};
use crate::core::model::{Shell, SystemAction};

pub fn platform() -> Platform {
    Platform {
        os: Os::Macos,
        session: None,
        features: Features {
            cursor_position: true,
            focus_restore: true,
            mouse_hold: true,
            paste: true,
        },
        modifier_labels: ModifierLabels {
            ctrl: "⌃",
            alt: "⌥",
            shift: "⇧",
            meta: "⌘",
            joiner: "",
        },
        paste_key: "⌘V",
        app_picker_label: "Applications",
        // ⌃⌥Space is taken by input-source switching.
        default_hotkey: "Super+Shift+Space",
        // zsh has been the login shell since macOS 10.15.
        shells: &[Shell::Zsh, Shell::Bash, Shell::Sh, Shell::Pwsh],
        system_actions: &SystemAction::ALL,
        overlay: Box::new(overlay::MacOverlay),
        hotkey: Box::new(NativeHotkey::default()),
        storage: Box::new(FileStorage),
        launcher: Box::new(launch::MacLauncher),
        system: Box::new(system::MacSystem),
        clipboard: Box::new(system::MacClipboard),
        input: Box::new(system::MacInput),
        notifier: Box::new(system::MacNotifier),
        web: Box::new(CurlWeb),
        session_watcher: Box::new(session::MacSessionWatcher),
        mouse_hook: Some(Box::new(mouse_hook::MacMouseHook::default())),
    }
}
