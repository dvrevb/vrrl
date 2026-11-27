//! Clipboard text and notifications, for both Linux sessions.
//!
//! The clipboard is CLIPBOARD only, never PRIMARY. On Wayland, arboard uses
//! the data-control protocol (KDE, wlroots); elsewhere it goes through X11
//! or XWayland.

use std::collections::HashMap;
use std::sync::Mutex;

use arboard::SetExtLinux;
use ashpd::zbus;
use ashpd::zbus::zvariant::Value;
use tauri::AppHandle;

use crate::platform::{Clipboard, Input, Notifier, PasteOutcome, lock};

/// Kept open: on X11 the text stays available only while vrrl serves it.
#[derive(Default)]
pub struct LinuxClipboard {
    inner: Mutex<Option<arboard::Clipboard>>,
}

impl LinuxClipboard {
    fn with<T>(&self, f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>) -> anyhow::Result<T> {
        let mut guard = lock(&self.inner);
        if guard.is_none() {
            *guard = Some(arboard::Clipboard::new()?);
        }
        let result = f(guard.as_mut().expect("opened above"));
        if result.is_err() {
            // Reconnect next time, in case the display connection broke.
            *guard = None;
        }
        Ok(result?)
    }
}

impl Clipboard for LinuxClipboard {
    fn text(&self) -> anyhow::Result<Option<String>> {
        self.with(|c| match c.get_text() {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(e) => Err(e),
        })
    }

    fn set_text(&self, text: &str) -> anyhow::Result<()> {
        self.with(|c| c.set_text(text))
    }

    /// With `x-kde-passwordManagerHint: secret`, which Klipper and other
    /// clipboard managers take as "don't keep this".
    fn set_secret(&self, text: &str) -> anyhow::Result<()> {
        self.with(|c| c.set().exclude_from_history().text(text))
    }

    fn clear(&self) -> anyhow::Result<()> {
        self.with(arboard::Clipboard::clear)
    }

    fn change_marker(&self) -> Option<u64> {
        None
    }
}

/// Wayland doesn't let apps type into other apps: the snippet stays on the
/// clipboard for the user to paste.
pub struct CopyOnlyInput;

impl Input for CopyOnlyInput {
    fn paste(&self) -> anyhow::Result<PasteOutcome> {
        Ok(PasteOutcome::CopiedOnly)
    }
}

/// Notifications through `org.freedesktop.Notifications`.
pub struct LinuxNotifier;

impl Notifier for LinuxNotifier {
    fn notify(&self, _app: &AppHandle, title: &str, body: &str) -> anyhow::Result<()> {
        tauri::async_runtime::block_on(async {
            let connection = zbus::Connection::session().await?;
            let actions: Vec<&str> = Vec::new();
            let hints: HashMap<&str, Value> = HashMap::new();
            connection
                .call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.Notifications"),
                    "Notify",
                    &("vrrl", 0u32, "", title, body, actions, hints, -1i32),
                )
                .await?;
            Ok(())
        })
    }
}
