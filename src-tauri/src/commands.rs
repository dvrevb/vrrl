//! The `#[tauri::command]` surface. Which window may call what is set in
//! `capabilities/*.json`.

use std::sync::{PoisonError, RwLock, RwLockReadGuard};

use tauri::{AppHandle, State};

use crate::core::model::Item;
use crate::platform::{Platform, PlatformInfo};
use crate::{settings_window, wheel};

/// The wheel's item tree. Until Settings can edit it (milestone 3), it's
/// the built-in default tree.
pub struct TreeState(pub RwLock<Item>);

impl TreeState {
    fn read(&self) -> RwLockReadGuard<'_, Item> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }
}

#[tauri::command]
pub fn get_platform_info(platform: State<'_, Platform>) -> PlatformInfo {
    platform.info()
}

#[tauri::command]
pub fn get_tree(tree: State<'_, TreeState>) -> Item {
    tree.read().clone()
}

/// Run the item with `id` and close the wheel.
#[tauri::command]
pub fn execute(app: AppHandle, tree: State<'_, TreeState>, id: String) -> Result<(), String> {
    let item = {
        let root = tree.read();
        let item = root.find(&id).ok_or_else(|| format!("No item with id {id}"))?;
        if item.is_group() {
            return Err(format!("{} is a group, not something to run", item.label));
        }
        item.clone()
    };
    // Actions arrive in milestone 4. Until then the selection is only logged.
    log::info!("Selected {} \"{}\" ({})", item.kind_name(), item.label, item.id);
    wheel::hide(&app, true);
    Ok(())
}

#[tauri::command]
pub fn hide_wheel(app: AppHandle, restore_focus: bool) {
    wheel::hide(&app, restore_focus);
}

/// Open Settings from the wheel's hub. Settings takes focus, so the wheel
/// doesn't hand it back to the previous app.
#[tauri::command]
pub fn open_settings(app: AppHandle) {
    wheel::hide(&app, false);
    settings_window::open(&app);
}
