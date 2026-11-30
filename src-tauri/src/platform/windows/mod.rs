//! Windows implementation.

mod apps;
mod clipboard;
mod com;
mod icons;
mod keys;
mod launch;
mod mouse_hook;
mod notify;
mod overlay;
mod session;
mod shell;
mod system;
mod web;

use super::file_storage::FileStorage;
use super::native_hotkey::NativeHotkey;
use super::{Features, ModifierLabels, Os, Platform};
use crate::core::model::{Shell, SystemAction};

pub fn platform() -> Platform {
    Platform {
        os: Os::Windows,
        session: None,
        features: Features {
            cursor_position: true,
            focus_restore: true,
            mouse_hold: true,
            paste: true,
        },
        modifier_labels: ModifierLabels {
            ctrl: "Ctrl",
            alt: "Alt",
            shift: "Shift",
            meta: "Win",
            joiner: "+",
        },
        paste_key: "Ctrl+V",
        app_picker_label: "Start menu apps",
        default_hotkey: "Ctrl+Alt+Space",
        shells: &[Shell::Powershell, Shell::Pwsh, Shell::Cmd],
        system_actions: &SystemAction::ALL,
        overlay: Box::new(overlay::WindowsOverlay),
        hotkey: Box::new(NativeHotkey::default()),
        storage: Box::new(FileStorage),
        launcher: Box::new(launch::WindowsLauncher),
        system: Box::new(system::WindowsSystem),
        clipboard: Box::new(clipboard::WindowsClipboard),
        input: Box::new(clipboard::WindowsInput),
        notifier: Box::new(notify::WindowsNotifier),
        web: Box::new(web::WindowsWeb),
        session_watcher: Box::new(session::WindowsSessionWatcher),
        mouse_hook: Some(Box::new(mouse_hook::WindowsMouseHook::default())),
    }
}
