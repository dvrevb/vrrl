//! The vault in the running app: telling the windows and the tray when it
//! locks or unlocks, locking it when it goes unused or the session locks,
//! and keeping a copied password on the clipboard only for a while.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::core::clipboard::SecretClip;
use crate::core::config::ConfigState;
use crate::core::vault::{self, Idle, Vault};
use crate::platform::{Platform, SessionEvent, lock as lock_mutex};
use crate::tray;

/// Sent to every window whenever the vault's status changes. The payload
/// is a `vault::Status`.
const EVENT_STATUS: &str = "vault://status";

/// How often an unlocked vault checks whether it's gone unused, at most.
/// Short enough that a shorter lock time set in Settings soon applies.
const IDLE_CHECK: Duration = Duration::from_secs(60);

/// The vault and the password last copied from it.
pub struct Passwords {
    pub vault: Vault,
    pub clip: SecretClip,
    /// The unlock whose idle time is being watched.
    watched: Mutex<Option<u64>>,
}

impl Passwords {
    pub fn load(app: &AppHandle) -> anyhow::Result<Self> {
        let path = app.path().app_config_dir()?.join(vault::FILE_NAME);
        let vault = Vault::load(&*app.state::<Platform>().storage, path, vault::DEFAULT_KDF);
        Ok(Self {
            vault,
            clip: SecretClip::default(),
            watched: Mutex::new(None),
        })
    }
}

/// The vault was just unlocked or created: watch for it going unused, and
/// tell the windows.
pub fn unlocked(app: &AppHandle) {
    let passwords = app.state::<Passwords>();
    if let Some(session) = passwords.vault.session() {
        let mut watched = lock_mutex(&passwords.watched);
        // Unlocking an unlocked vault is the same unlock, already watched.
        if *watched != Some(session) {
            *watched = Some(session);
            log::info!("Vault unlocked");
            watch_idle(app, session);
        }
    }
    status_changed(app);
}

/// Lock the vault, and take a password copied from it off the clipboard.
pub fn lock(app: &AppHandle, why: &str) {
    let passwords = app.state::<Passwords>();
    if passwords.vault.lock() {
        log::info!("Vault locked ({why})");
    }
    after_lock(app);
}

fn after_lock(app: &AppHandle) {
    let platform = app.state::<Platform>();
    if app.state::<Passwords>().clip.clear_now(&*platform.clipboard) {
        log::info!("Cleared the copied password from the clipboard");
    }
    status_changed(app);
}

/// Tell the windows and the tray what the vault's status is now.
pub fn status_changed(app: &AppHandle) {
    let status = app.state::<Passwords>().vault.status();
    tray::vault_changed(app, status.state == vault::State::Unlocked);
    if let Err(e) = app.emit(EVENT_STATUS, &status) {
        log::warn!("Couldn't tell the windows the vault's status: {e}");
    }
}

/// Lock when the user locks the computer or it goes to sleep.
pub fn watch_session(app: &AppHandle) {
    let handle = app.clone();
    let on_event = Arc::new(move |event: SessionEvent| {
        let why = match event {
            SessionEvent::Locked => "the session locked",
            SessionEvent::Sleeping => "the computer is going to sleep",
        };
        lock(&handle, why);
    });
    if let Err(e) = app.state::<Platform>().session_watcher.watch(on_event) {
        log::warn!("Not watching the session, so the vault won't lock with it: {e:#}");
    }
}

/// Lock the vault once it's gone unused for the time Settings gives.
fn watch_idle(app: &AppHandle, session: u64) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            let minutes = app.state::<ConfigState>().config().settings.vault_lock_minutes;
            let timeout = Duration::from_secs(60 * u64::from(minutes));
            match app.state::<Passwords>().vault.lock_if_idle(session, Instant::now(), timeout) {
                Idle::Remaining(wait) => std::thread::sleep(wait.min(IDLE_CHECK)),
                Idle::LockedNow => {
                    log::info!("Vault locked (unused for {minutes} min)");
                    after_lock(&app);
                    return;
                }
                Idle::Over => return,
            }
        }
    });
}

/// Put `secret` on the clipboard, and take it off again after the time
/// Settings gives, unless something else was copied since.
pub fn copy(app: &AppHandle, secret: &str) -> anyhow::Result<()> {
    let platform = app.state::<Platform>();
    let copy = app.state::<Passwords>().clip.copy(&*platform.clipboard, secret)?;
    let seconds = app.state::<ConfigState>().config().settings.clipboard_clear_seconds;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(u64::from(seconds)));
        let platform = app.state::<Platform>();
        if app.state::<Passwords>().clip.expire(&*platform.clipboard, copy) {
            log::info!("Cleared the copied password from the clipboard after {seconds} s");
        }
    });
    Ok(())
}

/// vrrl is quitting: a password it copied doesn't outlive it.
pub fn on_exit(app: &AppHandle) {
    let platform = app.state::<Platform>();
    if let Some(passwords) = app.try_state::<Passwords>()
        && passwords.clip.clear_now(&*platform.clipboard)
    {
        log::info!("Cleared the copied password from the clipboard");
    }
}
