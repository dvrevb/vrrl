//! Hotkey through Tauri's global-shortcut plugin. Used where vrrl can grab
//! a key combination itself: Windows, macOS and Linux X11.

use std::sync::Mutex;

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use super::{Hotkey, HotkeyMode, TriggerFn, lock};

#[derive(Default)]
pub struct NativeHotkey {
    bound: Mutex<Option<String>>,
}

impl Hotkey for NativeHotkey {
    fn mode(&self) -> HotkeyMode {
        HotkeyMode::Native
    }

    fn register(&self, app: &AppHandle, accelerator: &str, on_trigger: TriggerFn) -> anyhow::Result<()> {
        app.global_shortcut()
            .on_shortcut(accelerator, move |_app, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    on_trigger();
                }
            })?;
        *lock(&self.bound) = Some(accelerator.to_owned());
        Ok(())
    }

    fn bound(&self) -> Option<String> {
        lock(&self.bound).clone()
    }
}
