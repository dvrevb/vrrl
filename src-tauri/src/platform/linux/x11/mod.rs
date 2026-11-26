//! Linux X11 session.

mod overlay;

use super::{APP_PICKER_LABEL, DEFAULT_HOTKEY, MODIFIER_LABELS, PASTE_KEY};
use crate::platform::native_hotkey::NativeHotkey;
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
        overlay: Box::new(overlay::X11Overlay::default()),
        hotkey: Box::new(NativeHotkey::default()),
    }
}
