//! Windows implementation.

mod overlay;

use super::native_hotkey::NativeHotkey;
use super::{Features, ModifierLabels, Os, Platform};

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
        },
        paste_key: "Ctrl+V",
        app_picker_label: "Start menu apps",
        default_hotkey: "Ctrl+Alt+Space",
        overlay: Box::new(overlay::WindowsOverlay),
        hotkey: Box::new(NativeHotkey::default()),
    }
}
