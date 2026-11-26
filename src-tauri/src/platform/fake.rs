//! A test double for the platform layer. It records calls instead of
//! touching the OS, so core logic can be tested on any machine.

use std::sync::Mutex;

use tauri::{AppHandle, WebviewWindow};

use super::{
    FocusToken, Features, Hotkey, HotkeyMode, ModifierLabels, Os, Overlay, OverlayContext,
    Platform, TriggerFn, lock,
};

#[derive(Default)]
pub struct FakeOverlay {
    pub context: OverlayContext,
    pub calls: Mutex<Vec<String>>,
}

impl FakeOverlay {
    fn record(&self, call: impl Into<String>) {
        lock(&self.calls).push(call.into());
    }
}

impl Overlay for FakeOverlay {
    fn capture(&self, _app: &AppHandle) -> OverlayContext {
        self.record("capture");
        self.context
    }

    fn prepare_wheel(&self, _window: &WebviewWindow) -> anyhow::Result<()> {
        self.record("prepare_wheel");
        Ok(())
    }

    fn show_wheel(&self, _window: &WebviewWindow, _ctx: &OverlayContext) -> anyhow::Result<()> {
        self.record("show_wheel");
        Ok(())
    }

    fn restore_focus(&self, token: FocusToken) {
        self.record(format!("restore_focus({})", token.0));
    }
}

pub struct FakeHotkey {
    pub mode: HotkeyMode,
    pub bound: Mutex<Option<String>>,
}

impl Hotkey for FakeHotkey {
    fn mode(&self) -> HotkeyMode {
        self.mode
    }

    fn register(&self, _app: &AppHandle, accelerator: &str, _on_trigger: TriggerFn) -> anyhow::Result<()> {
        *lock(&self.bound) = Some(accelerator.to_owned());
        Ok(())
    }

    fn bound(&self) -> Option<String> {
        lock(&self.bound).clone()
    }
}

/// A Windows-like platform with a bound `Ctrl+Alt+Space` hotkey.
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
        overlay: Box::new(FakeOverlay::default()),
        hotkey: Box::new(FakeHotkey {
            mode: HotkeyMode::Native,
            bound: Mutex::new(Some("Ctrl+Alt+Space".to_owned())),
        }),
    }
}
