//! The `#[tauri::command]` surface. Which window may call what is set in
//! `capabilities/*.json`.

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::core::config::{self, Config, ConfigState, Problem, Rules, Settings};
use crate::core::model::Item;
use crate::platform::{HotkeyMode, InstalledApp, Platform, PlatformInfo};
use crate::{actions, settings_window, wheel};

#[tauri::command]
pub fn get_platform_info(platform: State<'_, Platform>) -> PlatformInfo {
    platform.info()
}

/// The wheel's item tree: only the items meant for this system.
#[tauri::command]
pub fn get_tree(config: State<'_, ConfigState>) -> Item {
    config.wheel_tree()
}

/// Close the wheel, give focus back to the app the user was in, and run the
/// item with `id` there. What goes wrong from then on is reported as a
/// notification.
#[tauri::command]
pub fn execute(app: AppHandle, config: State<'_, ConfigState>, id: String) -> Result<(), String> {
    let item = config.wheel_item(&id).ok_or_else(|| format!("No item with id {id}"))?;
    if item.is_group() {
        return Err(format!("{} is a group, not something to run", item.label));
    }
    wheel::hide(&app, true);
    actions::run_in_background(&app, item, config.config().settings.restore_clipboard);
    Ok(())
}

/// The icon for an app item's `path`, as a `data:` URL, or null.
#[tauri::command]
pub async fn app_icon(app: AppHandle, path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || actions::icon_url(&app, &path))
        .await
        .ok()
        .flatten()
}

/// The apps Settings' app picker offers.
#[tauri::command]
pub async fn list_installed_apps(app: AppHandle) -> Result<Vec<InstalledApp>, String> {
    let listed = tauri::async_runtime::spawn_blocking(move || app.state::<Platform>().launcher.installed_apps())
        .await
        .map_err(|e| e.to_string())?;
    listed.map_err(|e| {
        log::warn!("Couldn't list the installed apps: {e:#}");
        format!("vrrl couldn't list the installed apps: {e:#}")
    })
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

/// What Settings edits. Mirrors `ConfigView` in `src/shared/types.ts`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigView {
    settings: Settings,
    /// The whole tree, including items meant for other systems.
    root: Item,
    /// Whether vrrl starts when the user signs in. The OS keeps this, not
    /// config.json.
    autostart: bool,
    /// Where config.json lives.
    path: String,
    /// Why config.json couldn't be read at startup, if it couldn't.
    problem: Option<String>,
}

#[tauri::command]
pub fn get_config(app: AppHandle, config: State<'_, ConfigState>) -> ConfigView {
    view(&app, &config)
}

/// Why `save_config` didn't save. Mirrors `SaveError` in `src/shared/types.ts`.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SaveError {
    /// The edits have problems to fix first. Nothing was saved.
    Invalid { problems: Vec<Problem> },
    /// Something outside the edits stopped the save. Nothing was saved.
    Failed { message: String },
}

/// Check, write and apply Settings' edits: the wheel gets the new tree, the
/// shortcut moves to the new keys, and starting at sign-in follows the
/// choice. Returns the config as now saved. If starting at sign-in couldn't
/// be changed, everything else is still saved and the returned `autostart`
/// shows what the OS kept.
#[tauri::command]
pub fn save_config(
    app: AppHandle,
    platform: State<'_, Platform>,
    config: State<'_, ConfigState>,
    settings: Settings,
    root: Item,
    autostart: bool,
) -> Result<ConfigView, SaveError> {
    let edited = Config {
        version: config::VERSION,
        settings,
        root,
    };
    let rules = Rules {
        os: platform.os,
        shells: platform.shells,
        system_actions: platform.system_actions,
    };
    let problems = config::validate(&edited, &rules);
    if !problems.is_empty() {
        return Err(SaveError::Invalid { problems });
    }

    let previous_hotkey = platform.hotkey.bound();
    let hotkey = edited.settings.hotkey.as_deref().unwrap_or(platform.default_hotkey).to_owned();
    let rebind = platform.hotkey.mode() == HotkeyMode::Native && previous_hotkey.as_deref() != Some(hotkey.as_str());
    if rebind && let Err(e) = platform.hotkey.register(&app, &hotkey, wheel::hotkey_trigger(&app)) {
        log::warn!("Couldn't bind the wheel shortcut {hotkey}: {e:#}");
        // A shortcut that was already unusable (another app took it) mustn't
        // block saving other edits; Settings keeps showing it isn't working.
        if edited.settings.hotkey != config.config().settings.hotkey {
            return Err(SaveError::Failed {
                message: format!("{hotkey} can't be used as the wheel shortcut. Another app may have it. Pick another one."),
            });
        }
    }

    let wheel_tree = match config.save(&*platform.storage, edited) {
        Ok(tree) => tree,
        Err(e) => {
            if rebind && let Some(old) = previous_hotkey {
                let _ = platform.hotkey.register(&app, &old, wheel::hotkey_trigger(&app));
            }
            log::error!("Couldn't write {}: {e}", config.path().display());
            return Err(SaveError::Failed {
                message: format!("vrrl couldn't write {}: {e}", config.path().display()),
            });
        }
    };
    log::info!("Saved {}", config.path().display());
    wheel::tree_changed(&app, &wheel_tree);
    set_autostart(&app, autostart);
    Ok(view(&app, &config))
}

fn view(app: &AppHandle, config: &ConfigState) -> ConfigView {
    let current = config.config();
    ConfigView {
        settings: current.settings,
        root: current.root,
        autostart: app.autolaunch().is_enabled().unwrap_or_else(|e| {
            log::warn!("Couldn't tell whether vrrl starts at sign-in: {e}");
            false
        }),
        path: config.path().display().to_string(),
        problem: config.problem(),
    }
}

fn set_autostart(app: &AppHandle, enabled: bool) {
    let autolaunch = app.autolaunch();
    if autolaunch.is_enabled().ok() == Some(enabled) {
        return;
    }
    let result = if enabled { autolaunch.enable() } else { autolaunch.disable() };
    if let Err(e) = result {
        log::warn!("Couldn't turn starting at sign-in {}: {e}", if enabled { "on" } else { "off" });
    }
}
