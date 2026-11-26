//! Hotkey through the XDG GlobalShortcuts portal (KDE Plasma 5.27+,
//! GNOME 48+, Hyprland). The desktop shows its own dialog to confirm or
//! change the binding. Without the portal, vrrl falls back to "external"
//! mode: the user binds `vrrl --open` in their desktop's shortcut settings.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use ashpd::desktop::CreateSessionOptions;
use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use tauri::AppHandle;

use crate::platform::{Hotkey, HotkeyMode, TriggerFn, lock};

const SHORTCUT_ID: &str = "open-wheel";
const SHORTCUT_DESCRIPTION: &str = "Open the vrrl wheel";

const MODE_PORTAL: u8 = 0;
const MODE_EXTERNAL: u8 = 1;

#[derive(Default)]
pub struct PortalHotkey {
    mode: Arc<AtomicU8>,
    bound: Arc<Mutex<Option<String>>>,
}

impl Hotkey for PortalHotkey {
    fn mode(&self) -> HotkeyMode {
        match self.mode.load(Ordering::Relaxed) {
            MODE_PORTAL => HotkeyMode::Portal,
            _ => HotkeyMode::External,
        }
    }

    fn register(&self, _app: &AppHandle, accelerator: &str, on_trigger: TriggerFn) -> anyhow::Result<()> {
        let preferred = portal_trigger(accelerator);
        let mode = Arc::clone(&self.mode);
        let bound = Arc::clone(&self.bound);
        tauri::async_runtime::spawn(async move {
            if let Err(e) = bind_and_listen(&preferred, &bound, on_trigger).await {
                log::warn!(
                    "GlobalShortcuts portal unavailable ({e:#}). Bind `vrrl --open` in your desktop's shortcut settings instead."
                );
                mode.store(MODE_EXTERNAL, Ordering::Relaxed);
            }
        });
        Ok(())
    }

    fn bound(&self) -> Option<String> {
        lock(&self.bound).clone()
    }
}

async fn bind_and_listen(
    preferred: &str,
    bound: &Mutex<Option<String>>,
    on_trigger: TriggerFn,
) -> anyhow::Result<()> {
    let portal = GlobalShortcuts::new().await?;
    // The session must stay alive for as long as the shortcut should work.
    let session = portal.create_session(CreateSessionOptions::default()).await?;
    let shortcut = NewShortcut::new(SHORTCUT_ID, SHORTCUT_DESCRIPTION).preferred_trigger(preferred);
    // No parent window: the desktop shows its binding dialog on its own.
    let response = portal
        .bind_shortcuts(&session, &[shortcut], None, BindShortcutsOptions::default())
        .await?
        .response()?;
    let description = response
        .shortcuts()
        .iter()
        .find(|s| s.id() == SHORTCUT_ID)
        .map(|s| s.trigger_description().to_owned());
    log::info!("GlobalShortcuts portal bound the wheel to {description:?}");
    *lock(bound) = description;

    let mut activated = portal.receive_activated().await?;
    while let Some(event) = activated.next().await {
        if event.shortcut_id() == SHORTCUT_ID {
            on_trigger();
        }
    }
    drop(session);
    Ok(())
}

/// Convert a Tauri accelerator (`Ctrl+Alt+Space`) to the portal's preferred
/// trigger syntax (XDG shortcuts spec: `CTRL+ALT+space`).
fn portal_trigger(accelerator: &str) -> String {
    accelerator
        .split('+')
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" => "CTRL".to_owned(),
            "alt" | "option" => "ALT".to_owned(),
            "shift" => "SHIFT".to_owned(),
            "super" | "meta" | "cmd" | "command" => "LOGO".to_owned(),
            key => key.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_modifiers_and_lowercases_the_key() {
        assert_eq!(portal_trigger("Ctrl+Alt+Space"), "CTRL+ALT+space");
        assert_eq!(portal_trigger("Super+Shift+K"), "LOGO+SHIFT+k");
    }
}
