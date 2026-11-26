//! macOS implementation. Written alongside Windows but not built or tested
//! until milestone 9 (a real Mac).

mod overlay;

use super::native_hotkey::NativeHotkey;
use super::{Features, ModifierLabels, Os, Platform};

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
        },
        paste_key: "⌘V",
        app_picker_label: "Applications",
        // ⌃⌥Space is taken by input-source switching.
        default_hotkey: "Super+Shift+Space",
        overlay: Box::new(overlay::MacOverlay),
        hotkey: Box::new(NativeHotkey::default()),
    }
}
