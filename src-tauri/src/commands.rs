//! The `#[tauri::command]` surface. Which window may call what is set in
//! `capabilities/*.json`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use zeroize::Zeroizing;

use crate::core::config::{self, Config, ConfigState, Problem, Rules, Settings};
use crate::core::executor;
use crate::core::model::{Item, ItemKind};
use crate::core::vault::{self, VaultError};
use crate::passwords::{self, Passwords};
use crate::platform::{HotkeyMode, InstalledApp, Platform, PlatformInfo};
use crate::settings_window::Tab;
use crate::{actions, mouse_hold, settings_window, wheel};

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

/// A website's own icon (its site's favicon) as a `data:` URL, or null:
/// none, or Settings turned site icons off.
#[tauri::command]
pub async fn site_icon(app: AppHandle, address: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || actions::site_icon_url(&app, &address))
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

/// Open Settings from the wheel, on the Vault tab with `vault`. Settings
/// takes focus, so the wheel doesn't hand it back to the previous app.
#[tauri::command]
pub fn open_settings(app: AppHandle, vault: bool) {
    wheel::hide(&app, false);
    settings_window::open(&app, vault.then_some(Tab::Vault));
}

/// Copy the password of item `id` and close the wheel. A locked or missing
/// vault is the wheel's to handle (it asks for the master password), so it
/// stays open for those. Anything else that goes wrong closes it and
/// becomes a notification.
#[tauri::command]
pub fn copy_secret(app: AppHandle, config: State<'_, ConfigState>, id: String) -> Result<(), VaultError> {
    let item = password_item(&config, &id)?;
    let ItemKind::Password { secret_ref, .. } = &item.kind else {
        unreachable!("password_item returns passwords");
    };
    let result = app.state::<Passwords>().vault.secret(secret_ref, Instant::now());
    let secret = match result {
        Err(e @ (VaultError::Locked | VaultError::Missing)) => return Err(e),
        other => other,
    };
    wheel::hide(&app, true);
    if let Err(e) = secret.map_err(anyhow::Error::from).and_then(|s| passwords::copy(&app, &s)) {
        log::warn!("Couldn't copy the password of \"{}\": {e:#}", item.label);
        actions::notify(&app, &executor::failure_title(&item), &format!("{e:#}"));
    } else {
        log::info!("Copied the password of \"{}\"", item.label);
    }
    Ok(())
}

/// Copy the user name of password item `id` and close the wheel.
#[tauri::command]
pub fn copy_username(app: AppHandle, config: State<'_, ConfigState>, id: String) -> Result<(), VaultError> {
    let item = password_item(&config, &id)?;
    let ItemKind::Password { username, .. } = &item.kind else {
        unreachable!("password_item returns passwords");
    };
    let username = username.as_deref().map(str::trim).filter(|u| !u.is_empty());
    let Some(username) = username else {
        return Err(VaultError::Failed(format!("{} has no user name.", item.label)));
    };
    wheel::hide(&app, true);
    if let Err(e) = app.state::<Platform>().clipboard.set_text(username) {
        actions::notify(&app, &format!("Couldn't copy the user name of {}", item.label.trim()), &format!("{e:#}"));
    }
    Ok(())
}

fn password_item(config: &ConfigState, id: &str) -> Result<Item, VaultError> {
    config
        .wheel_item(id)
        .filter(|item| matches!(item.kind, ItemKind::Password { .. }))
        .ok_or_else(|| VaultError::Failed(format!("No password item with id {id}")))
}

#[tauri::command]
pub fn vault_status(passwords: State<'_, Passwords>) -> vault::Status {
    passwords.vault.status()
}

/// Unlock the vault. Deriving the key takes a moment, so it runs off the
/// main thread.
#[tauri::command]
pub async fn vault_unlock(app: AppHandle, password: Zeroizing<String>) -> Result<(), VaultError> {
    blocking(app, move |app| {
        let platform = app.state::<Platform>();
        app.state::<Passwords>()
            .vault
            .unlock(&*platform.storage, &password, Instant::now())?;
        passwords::unlocked(app);
        Ok(())
    })
    .await
}

/// Create the vault with `password`. With `replace`, an existing vault is
/// set aside first (forgotten master password, damaged file); returns
/// where it went.
#[tauri::command]
pub async fn vault_create(
    app: AppHandle,
    password: Zeroizing<String>,
    replace: bool,
) -> Result<Option<String>, VaultError> {
    blocking(app, move |app| {
        let platform = app.state::<Platform>();
        let vault = &app.state::<Passwords>().vault;
        let kept = if replace {
            vault.replace(&*platform.storage, &password, Instant::now())?
        } else {
            vault.create(&*platform.storage, &password, Instant::now())?;
            None
        };
        log::info!("Created the vault at {}", vault.path().display());
        passwords::unlocked(app);
        Ok(kept.map(|p| p.display().to_string()))
    })
    .await
}

#[tauri::command]
pub async fn vault_change_password(
    app: AppHandle,
    current: Zeroizing<String>,
    new: Zeroizing<String>,
) -> Result<(), VaultError> {
    blocking(app, move |app| {
        let platform = app.state::<Platform>();
        app.state::<Passwords>()
            .vault
            .change_password(&*platform.storage, &current, &new, Instant::now())?;
        log::info!("Changed the vault's master password");
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn vault_lock(app: AppHandle) {
    passwords::lock(&app, "locked from Settings");
}

/// The stored password under `secret_ref`, for Settings to show.
#[tauri::command]
pub fn vault_reveal(passwords: State<'_, Passwords>, secret_ref: String) -> Result<Zeroizing<String>, VaultError> {
    passwords.vault.secret(&secret_ref, Instant::now())
}

/// Run `work` on a thread that may block, for the vault's slow key derivation.
async fn blocking<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppHandle) -> Result<T, VaultError> + Send + 'static,
) -> Result<T, VaultError> {
    tauri::async_runtime::spawn_blocking(move || work(&app))
        .await
        .map_err(|e| VaultError::Failed(format!("vrrl couldn't finish: {e}")))?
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
/// shortcut moves to the new keys, the mouse button and its timing apply,
/// and starting at sign-in follows the choice. Returns the config as now
/// saved. If starting at sign-in couldn't be changed, everything else is
/// still saved and the returned `autostart` shows what the OS kept.
///
/// `secrets` holds the passwords entered for password items, by their
/// `secretRef`. They go into the vault, which must be unlocked for them,
/// after config.json is written. Deleted items' passwords leave the vault.
#[tauri::command]
#[allow(clippy::too_many_arguments, reason = "each argument is a named field of the invoke payload")]
pub fn save_config(
    app: AppHandle,
    platform: State<'_, Platform>,
    config: State<'_, ConfigState>,
    passwords: State<'_, Passwords>,
    settings: Settings,
    root: Item,
    autostart: bool,
    secrets: BTreeMap<String, Zeroizing<String>>,
) -> Result<ConfigView, SaveError> {
    let edited = Config {
        version: config::VERSION,
        settings,
        root,
    };
    let kept_refs = config::secret_refs(&edited.root);
    let removed: BTreeSet<String> = config::secret_refs(&config.config().root)
        .difference(&kept_refs)
        .cloned()
        .collect();
    // Only passwords for items still in the tree, and never empty ones.
    let secrets: BTreeMap<_, _> = secrets
        .into_iter()
        .filter(|(secret_ref, password)| kept_refs.contains(secret_ref) && !password.is_empty())
        .collect();
    let status = passwords.vault.status();
    let unlocked = status.state == vault::State::Unlocked;
    let will_have: Option<BTreeSet<String>> =
        unlocked.then(|| status.stored.into_iter().chain(secrets.keys().cloned()).collect());

    let rules = Rules {
        os: platform.os,
        shells: platform.shells,
        system_actions: platform.system_actions,
        secrets: will_have.as_ref(),
    };
    let problems = config::validate(&edited, &rules);
    if !problems.is_empty() {
        return Err(SaveError::Invalid { problems });
    }
    if !secrets.is_empty() && !unlocked {
        return Err(SaveError::Failed {
            message: "Unlock the vault to save the passwords you entered.".to_owned(),
        });
    }

    let new_settings = edited.settings.clone();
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
    mouse_hold::apply(&app, &new_settings);
    set_autostart(&app, autostart);

    // The vault last: if it fails, the items are saved and saving again
    // retries the passwords. A password left behind by a deleted item
    // (vault locked, or a failed write) does no harm.
    if passwords.vault.is_unlocked() && !(secrets.is_empty() && removed.is_empty()) {
        match passwords
            .vault
            .update(&*platform.storage, &secrets, &removed, Instant::now())
        {
            Ok(()) => passwords::status_changed(&app),
            Err(e) if !secrets.is_empty() => {
                log::error!("Couldn't save the passwords: {e}");
                return Err(SaveError::Failed {
                    message: format!("vrrl saved your items but not their passwords: {e} Save again to retry."),
                });
            }
            Err(e) => log::warn!("Couldn't remove deleted items' passwords from the vault: {e}"),
        }
    }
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
