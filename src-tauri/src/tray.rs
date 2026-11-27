//! Tray icon (menu bar extra on macOS) and its menu.

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::core::triggers::TriggerState;
use crate::{passwords, settings_window, wheel};

/// The menu items that change while vrrl runs.
struct TrayItems {
    lock_vault: MenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open wheel", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    // Enabled while the vault is unlocked.
    let lock_vault = MenuItem::with_id(app, "lock-vault", "Lock vault", false, None::<&str>)?;
    let pause = CheckMenuItem::with_id(app, "pause", "Pause triggers", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &lock_vault,
            &pause,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    app.manage(TrayItems { lock_vault });

    let pause_item = pause.clone();
    let mut builder = TrayIconBuilder::with_id("vrrl")
        .tooltip("vrrl")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => wheel::open(app),
            "settings" => settings_window::open(app, None),
            "lock-vault" => passwords::lock(app, "locked from the tray"),
            "pause" => {
                // The check item flips itself when clicked; mirror its state.
                let paused = pause_item.is_checked().unwrap_or(false);
                app.state::<TriggerState>().set_paused(paused);
                log::info!("Triggers {}", if paused { "paused" } else { "resumed" });
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Offer "Lock vault" only while there's something to lock.
pub fn vault_changed(app: &AppHandle, unlocked: bool) {
    if let Some(items) = app.try_state::<TrayItems>()
        && let Err(e) = items.lock_vault.set_enabled(unlocked)
    {
        log::warn!("Couldn't update the tray menu: {e}");
    }
}
