//! The `#[tauri::command]` surface. Which window may call what is set in
//! `capabilities/*.json`.

use tauri::{AppHandle, State};

use crate::platform::{Platform, PlatformInfo};
use crate::wheel;

#[tauri::command]
pub fn get_platform_info(platform: State<'_, Platform>) -> PlatformInfo {
    platform.info()
}

#[tauri::command]
pub fn hide_wheel(app: AppHandle, restore_focus: bool) {
    wheel::hide(&app, restore_focus);
}
