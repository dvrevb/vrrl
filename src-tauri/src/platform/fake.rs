//! A test double for the platform layer. It records calls instead of
//! touching the OS, so core logic can be tested on any machine.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, WebviewWindow};

use super::{
    FocusToken, Features, Hotkey, HotkeyMode, ModifierLabels, Os, Overlay, OverlayContext,
    Platform, Storage, TriggerFn, lock,
};
use crate::core::model::{Shell, SystemAction};

#[derive(Default)]
pub struct FakeOverlay {
    pub context: OverlayContext,
    pub calls: Mutex<Vec<String>>,
}

impl FakeOverlay {
    fn record(&self, call: impl Into<String>) {
        lock(&self.calls).push(call.into());
    }
}

impl Overlay for FakeOverlay {
    fn capture(&self, _app: &AppHandle) -> OverlayContext {
        self.record("capture");
        self.context
    }

    fn prepare_wheel(&self, _window: &WebviewWindow) -> anyhow::Result<()> {
        self.record("prepare_wheel");
        Ok(())
    }

    fn show_wheel(&self, _window: &WebviewWindow, _ctx: &OverlayContext) -> anyhow::Result<()> {
        self.record("show_wheel");
        Ok(())
    }

    fn restore_focus(&self, token: FocusToken) {
        self.record(format!("restore_focus({})", token.0));
    }
}

pub struct FakeHotkey {
    pub mode: HotkeyMode,
    pub bound: Mutex<Option<String>>,
}

impl Hotkey for FakeHotkey {
    fn mode(&self) -> HotkeyMode {
        self.mode
    }

    fn register(&self, _app: &AppHandle, accelerator: &str, _on_trigger: TriggerFn) -> anyhow::Result<()> {
        *lock(&self.bound) = Some(accelerator.to_owned());
        Ok(())
    }

    fn bound(&self) -> Option<String> {
        lock(&self.bound).clone()
    }
}

/// Files kept in memory. Set `fail_writes` to make writes and renames fail
/// the way a full or read-only disk would.
#[derive(Default)]
pub struct FakeStorage {
    pub files: Mutex<HashMap<PathBuf, String>>,
    pub fail_writes: AtomicBool,
}

impl FakeStorage {
    pub fn with_file(path: &Path, contents: &str) -> Self {
        let storage = Self::default();
        lock(&storage.files).insert(path.to_owned(), contents.to_owned());
        storage
    }

    pub fn file(&self, path: &Path) -> Option<String> {
        lock(&self.files).get(path).cloned()
    }

    fn check_writable(&self) -> io::Result<()> {
        if self.fail_writes.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "access is denied"));
        }
        Ok(())
    }
}

impl Storage for FakeStorage {
    fn read(&self, path: &Path) -> io::Result<Option<String>> {
        Ok(self.file(path))
    }

    fn write_atomic(&self, path: &Path, contents: &str) -> io::Result<()> {
        self.check_writable()?;
        lock(&self.files).insert(path.to_owned(), contents.to_owned());
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.check_writable()?;
        let mut files = lock(&self.files);
        let contents = files
            .remove(from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such file"))?;
        files.insert(to.to_owned(), contents);
        Ok(())
    }
}

/// A Windows-like platform with a bound `Ctrl+Alt+Space` hotkey.
pub fn platform() -> Platform {
    Platform {
        os: Os::Windows,
        session: None,
        features: Features {
            cursor_position: true,
            focus_restore: true,
            mouse_hold: true,
            paste: true,
        },
        modifier_labels: ModifierLabels {
            ctrl: "Ctrl",
            alt: "Alt",
            shift: "Shift",
            meta: "Win",
            joiner: "+",
        },
        paste_key: "Ctrl+V",
        app_picker_label: "Start menu apps",
        default_hotkey: "Ctrl+Alt+Space",
        shells: &[Shell::Powershell, Shell::Pwsh, Shell::Cmd],
        system_actions: &SystemAction::ALL,
        overlay: Box::new(FakeOverlay::default()),
        hotkey: Box::new(FakeHotkey {
            mode: HotkeyMode::Native,
            bound: Mutex::new(Some("Ctrl+Alt+Space".to_owned())),
        }),
        storage: Box::new(FakeStorage::default()),
    }
}
