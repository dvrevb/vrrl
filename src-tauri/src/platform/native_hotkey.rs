//! Hotkey through Tauri's global-shortcut plugin. Used where vrrl can grab
//! a key combination itself: Windows, macOS and Linux X11.

use std::sync::Mutex;

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use super::{Hotkey, HotkeyMode, TriggerFn, lock};

#[derive(Default)]
pub struct NativeHotkey {
    /// The bound accelerator and what it triggers, kept to restore it if a
    /// replacement can't be bound.
    bound: Mutex<Option<(String, TriggerFn)>>,
}

impl Hotkey for NativeHotkey {
    fn mode(&self) -> HotkeyMode {
        HotkeyMode::Native
    }

    fn register(&self, app: &AppHandle, accelerator: &str, on_trigger: TriggerFn) -> anyhow::Result<()> {
        let mut bound = lock(&self.bound);
        let previous = bound.take();
        if let Some((old, _)) = &previous
            && let Err(e) = app.global_shortcut().unregister(old.as_str())
        {
            log::warn!("Couldn't release the wheel shortcut {old}: {e}");
        }
        match bind(app, accelerator, on_trigger.clone()) {
            Ok(()) => {
                *bound = Some((accelerator.to_owned(), on_trigger));
                Ok(())
            }
            Err(e) => {
                if let Some((old, trigger)) = previous {
                    match bind(app, &old, trigger.clone()) {
                        Ok(()) => *bound = Some((old, trigger)),
                        Err(again) => log::error!("Couldn't restore the wheel shortcut {old}: {again:#}"),
                    }
                }
                Err(e)
            }
        }
    }

    fn bound(&self) -> Option<String> {
        lock(&self.bound).as_ref().map(|(accelerator, _)| accelerator.clone())
    }
}

fn bind(app: &AppHandle, accelerator: &str, on_trigger: TriggerFn) -> anyhow::Result<()> {
    app.global_shortcut()
        .on_shortcut(accelerator, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                on_trigger();
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use tauri_plugin_global_shortcut::Shortcut;

    /// Settings records shortcuts as modifiers plus a W3C `KeyboardEvent.code`
    /// (shortened for letters and digits; see `src/settings/hotkey.ts`). The
    /// plugin must accept every key it can record.
    #[test]
    fn accepts_the_accelerators_settings_records() {
        let keys = [
            "A", "K", "Z", "0", "1", "9", "F1", "F5", "F12", "F24", "Numpad0", "Numpad5", "Numpad9",
            "Space", "Enter", "Tab", "Backspace", "Delete", "Insert", "Home", "End", "PageUp",
            "PageDown", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Backquote", "Minus",
            "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Comma",
            "Period", "Slash",
        ];
        for key in keys {
            for modifiers in ["Ctrl+Alt", "Super+Shift", "Ctrl+Alt+Shift+Super"] {
                let accelerator = format!("{modifiers}+{key}");
                assert!(accelerator.parse::<Shortcut>().is_ok(), "{accelerator} should parse");
            }
        }
    }

    #[test]
    fn rejects_an_unknown_key() {
        assert!("Ctrl+Alt+Rocket".parse::<Shortcut>().is_err());
    }
}
