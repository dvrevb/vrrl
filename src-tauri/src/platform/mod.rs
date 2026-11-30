//! The platform layer.
//!
//! Every OS-specific line of vrrl lives under this module. The rest of the
//! app talks to the OS only through the traits below, via the `Platform`
//! value that `detect()` builds once at startup:
//!
//! - `windows/`: Windows
//! - `macos/`: macOS
//! - `linux/x11/`, `linux/wayland/`: Linux, chosen at runtime by session type
//!
//! `common` and `native_hotkey` hold helpers built on Tauri's own
//! cross-platform API that several implementations share. They contain no OS
//! checks. `file_storage` is shared by every OS too, with the few lines that
//! differ (file permissions, syncing a directory) behind `cfg` inside it.
//! `unix` holds what Linux and macOS share for starting programs and scripts,
//! and for fetching from websites (curl).
//! `script_failure` turns a hidden script's error output into a message.

use serde::Serialize;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, WebviewWindow};

use crate::core::geometry::{MonitorArea, Point};
pub use crate::core::model::Os;
use crate::core::model::{MouseButton, Shell, SystemAction};

mod common;
mod file_storage;
mod native_hotkey;
mod script_failure;

#[cfg(test)]
pub mod fake;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

// Each OS build constructs only its own variants of `Session` and
// `HotkeyMode`, so the others look unused there.
#[allow(dead_code, reason = "variants are constructed by other OS modules")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Session {
    X11,
    Wayland,
}

/// How the wheel's shortcut is bound.
#[allow(dead_code, reason = "variants are constructed by other OS modules")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HotkeyMode {
    /// vrrl registers the shortcut itself.
    Native,
    /// The desktop's GlobalShortcuts portal owns the binding.
    Portal,
    /// No shortcut API: the user binds `vrrl --open` in their desktop.
    External,
}

/// What this platform can do. The frontend hides what isn't supported.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    pub cursor_position: bool,
    pub focus_restore: bool,
    pub mouse_hold: bool,
    pub paste: bool,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct ModifierLabels {
    pub ctrl: &'static str,
    pub alt: &'static str,
    pub shift: &'static str,
    pub meta: &'static str,
    /// What goes between the keys of a shortcut: `+`, or nothing on macOS (`⇧⌘Space`).
    pub joiner: &'static str,
}

/// Sent to the frontend by `get_platform_info`. Mirrors `src/shared/types.ts`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: Os,
    pub session: Option<Session>,
    pub hotkey_mode: HotkeyMode,
    pub hotkey: Option<String>,
    pub default_hotkey: &'static str,
    pub features: Features,
    pub modifier_labels: ModifierLabels,
    pub paste_key: &'static str,
    pub app_picker_label: &'static str,
    pub shells: &'static [Shell],
    pub system_actions: &'static [SystemAction],
}

/// Opaque handle to whatever had focus before the wheel opened
/// (a window handle, a process id, …, depending on the platform).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusToken(pub u64);

/// What the platform knew when the wheel was asked to open.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OverlayContext {
    /// Global cursor position in physical pixels, when the platform can read it.
    pub cursor: Option<Point>,
    /// The monitor under the cursor, when known.
    pub monitor: Option<MonitorArea>,
    pub prev_focus: Option<FocusToken>,
}

/// The wheel window, focus handling and the app's presence on screen.
pub trait Overlay: Send + Sync {
    /// Runs once during startup, before any window is created.
    fn setup(&self, _app: &AppHandle) -> anyhow::Result<()> {
        Ok(())
    }

    /// Read the cursor, its monitor and the focused window. Called before
    /// the wheel takes focus.
    fn capture(&self, app: &AppHandle) -> OverlayContext;

    /// Apply window flags the cross-platform builder can't express. Runs once,
    /// right after the hidden wheel window is created.
    fn prepare_wheel(&self, window: &WebviewWindow) -> anyhow::Result<()>;

    /// Place, show and focus the wheel window.
    fn show_wheel(&self, window: &WebviewWindow, ctx: &OverlayContext) -> anyhow::Result<()>;

    /// Called after the wheel window was hidden.
    fn wheel_hidden(&self, _window: &WebviewWindow) {}

    /// Give focus back to what had it before the wheel opened.
    fn restore_focus(&self, token: FocusToken);

    /// The Settings window is about to open.
    fn settings_opened(&self, _app: &AppHandle) {}

    /// The Settings window was closed.
    fn settings_closed(&self, _app: &AppHandle) {}
}

pub type TriggerFn = Arc<dyn Fn() + Send + Sync + 'static>;

/// The global shortcut that opens the wheel.
pub trait Hotkey: Send + Sync {
    fn mode(&self) -> HotkeyMode;

    /// Bind `accelerator` (Tauri syntax, e.g. `Ctrl+Alt+Space`) to `on_trigger`,
    /// replacing the shortcut bound before. If the new one can't be bound,
    /// the old one stays bound and the error is returned.
    ///
    /// Implementations that bind asynchronously return `Ok` once binding has
    /// started and report failures through `mode()` and the log. Those are
    /// only ever called once, at startup: their desktop owns later changes.
    fn register(&self, app: &AppHandle, accelerator: &str, on_trigger: TriggerFn) -> anyhow::Result<()>;

    /// The shortcut as currently bound, when known.
    fn bound(&self) -> Option<String>;
}

/// Called by a `MouseHook` when the watched button goes down (`true`) or up
/// (`false`), on the hook's own thread. Returns whether to hold the event
/// back from apps. It must return quickly: Windows drops a hook that keeps
/// the mouse waiting.
pub type HoldSink = Arc<dyn Fn(bool) -> bool + Send + Sync + 'static>;

/// Holding a mouse button to open the wheel. `Platform::mouse_hook` is
/// `None` where apps can't watch the mouse (Wayland).
pub trait MouseHook: Send + Sync {
    /// Report `button`'s presses and releases to `sink` from now on, holding
    /// back those it asks to. `None` stops watching. Replaces what was
    /// watched before.
    fn watch(&self, button: Option<MouseButton>, sink: HoldSink) -> anyhow::Result<()>;

    /// The wheel opened for a press that's still held: until it's released,
    /// the pointer moves over the wheel as usual. The release still goes to
    /// the sink.
    fn holding(&self) {}

    /// Click `button` where the pointer is: the quick click the hook held
    /// back, for the app under the pointer. The hook lets it through.
    fn click(&self, button: MouseButton) -> anyhow::Result<()>;

    /// Whether a full-screen app (a game, a video, a presentation) is in front.
    fn fullscreen_in_front(&self) -> bool;
}

/// An app item to start. Paths arrive with `~` already expanded.
#[derive(Clone, Debug, PartialEq)]
pub struct AppLaunch<'a> {
    pub path: &'a str,
    pub args: &'a [String],
    /// The folder to start in, when the item names one.
    pub cwd: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScriptSource<'a> {
    Command(&'a str),
    File(&'a str),
}

/// A script item to run. Paths arrive with `~` already expanded.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptRun<'a> {
    pub shell: Shell,
    pub source: ScriptSource<'a>,
    /// Open a terminal or console window for it, which stays open afterwards.
    pub show_window: bool,
    /// The folder it runs in.
    pub cwd: Option<&'a Path>,
}

/// An app offered by Settings' app picker. Mirrors `InstalledApp` in
/// `src/shared/types.ts`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub name: String,
    /// What an app item's `path` is set to.
    pub path: String,
}

/// An app for the first run's Apps group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefaultApp {
    /// Makes the item's id, `apps/<slug>`.
    pub slug: &'static str,
    pub label: String,
    pub path: String,
}

/// An app's or a file's icon, as image bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

/// Opening things: websites, files and folders, apps, scripts.
///
/// Failures carry a message meant for the user ("The system cannot find the
/// file specified"); the caller says what was being opened.
pub trait Launcher: Send + Sync {
    /// Open `url` in the default browser, or in `browser` (a path, a
    /// program name, or what the platform calls an app) when given.
    fn open_url(&self, url: &str, browser: Option<&str>) -> anyhow::Result<()>;

    /// Open a folder in the file manager, or a file in its default app.
    fn open_path(&self, path: &str) -> anyhow::Result<()>;

    fn launch_app(&self, app: &AppLaunch) -> anyhow::Result<()>;

    /// Run a script. One in a window is started and left to the user, who
    /// sees what it prints. A hidden one is waited for: if it fails, the
    /// first line of its error output is the error, since nobody would
    /// otherwise see it. The caller is a background thread.
    fn run_script(&self, script: &ScriptRun) -> anyhow::Result<()>;

    /// The apps the system lists for the user, for Settings' app picker.
    fn installed_apps(&self) -> anyhow::Result<Vec<InstalledApp>>;

    /// The icon the system shows for the app or file at `path`, about 96
    /// pixels across. `None` when it has none.
    fn icon(&self, path: &str) -> anyhow::Result<Option<Icon>>;

    /// A file manager, a text editor and a terminal, for the first run's
    /// Apps group. Leaves out what this computer doesn't have.
    fn default_apps(&self) -> Vec<DefaultApp>;
}

/// System and media actions.
pub trait System: Send + Sync {
    /// Run `action`, one of `Platform::system_actions`.
    fn run(&self, action: SystemAction) -> anyhow::Result<()>;
}

/// The clipboard's text.
pub trait Clipboard: Send + Sync {
    /// The clipboard's text, or `None` when it holds something else or nothing.
    fn text(&self) -> anyhow::Result<Option<String>>;

    fn set_text(&self, text: &str) -> anyhow::Result<()>;

    /// Put a password on the clipboard, asking clipboard history, cloud
    /// clipboards and clipboard managers to leave it out where the platform
    /// has a way to.
    fn set_secret(&self, text: &str) -> anyhow::Result<()>;

    /// Empty the clipboard.
    fn clear(&self) -> anyhow::Result<()>;

    /// A number that changes whenever anything writes to the clipboard, on
    /// platforms that keep one.
    fn change_marker(&self) -> Option<u64>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    /// The user locked the computer, or switched to another user.
    Locked,
    /// The computer is about to sleep or hibernate.
    Sleeping,
}

pub type SessionFn = Arc<dyn Fn(SessionEvent) + Send + Sync + 'static>;

/// The user's session, which the vault locks with.
pub trait SessionWatcher: Send + Sync {
    /// Call `on_event` from now on whenever the session locks or the
    /// computer goes to sleep. Called once, at startup.
    fn watch(&self, on_event: SessionFn) -> anyhow::Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteOutcome {
    Pasted,
    /// This platform can't paste into other apps: the text stays on the
    /// clipboard for the user to paste.
    CopiedOnly,
}

/// Typing into other apps.
pub trait Input: Send + Sync {
    /// Paste the clipboard into the app that has focus.
    fn paste(&self) -> anyhow::Result<PasteOutcome>;
}

/// Desktop notifications, for what happened after the wheel closed.
pub trait Notifier: Send + Sync {
    fn notify(&self, app: &AppHandle, title: &str, body: &str) -> anyhow::Result<()>;
}

/// Fetching small files from websites: their icons.
pub trait Web: Send + Sync {
    /// GET `url` (http or https), following redirects. `Ok(None)` when the
    /// server answered with an error, or with more than `limit` bytes; an
    /// error when it couldn't be reached. Blocks until done, at most about
    /// 10 seconds: the caller is a background thread.
    fn get(&self, url: &str, limit: usize) -> anyhow::Result<Option<Vec<u8>>>;
}

/// The files vrrl keeps: its config and the vault.
pub trait Storage: Send + Sync {
    /// The file's bytes, or `None` if it doesn't exist.
    fn read_bytes(&self, path: &Path) -> io::Result<Option<Vec<u8>>>;

    /// Replace the file's contents so that a crash leaves either the old or
    /// the new contents, never a mix. Creates the parent folder if needed.
    /// Only the current user may read the result.
    fn write_bytes_atomic(&self, path: &Path, contents: &[u8]) -> io::Result<()>;

    /// Rename a file, replacing `to` if it exists.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// The file's text, or `None` if it doesn't exist.
    fn read(&self, path: &Path) -> io::Result<Option<String>> {
        self.read_bytes(path)?
            .map(|bytes| String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)))
            .transpose()
    }

    /// `write_bytes_atomic` for text.
    fn write_atomic(&self, path: &Path, contents: &str) -> io::Result<()> {
        self.write_bytes_atomic(path, contents.as_bytes())
    }
}

/// Everything the rest of the app needs from the OS.
pub struct Platform {
    pub os: Os,
    pub session: Option<Session>,
    pub features: Features,
    pub modifier_labels: ModifierLabels,
    pub paste_key: &'static str,
    pub app_picker_label: &'static str,
    /// Shortcut used until the user picks one in Settings.
    pub default_hotkey: &'static str,
    /// Shells a script item can run in here, the default first.
    pub shells: &'static [Shell],
    /// System actions this platform can run.
    pub system_actions: &'static [SystemAction],
    pub overlay: Box<dyn Overlay>,
    pub hotkey: Box<dyn Hotkey>,
    pub storage: Box<dyn Storage>,
    pub launcher: Box<dyn Launcher>,
    pub system: Box<dyn System>,
    pub clipboard: Box<dyn Clipboard>,
    pub input: Box<dyn Input>,
    pub notifier: Box<dyn Notifier>,
    pub web: Box<dyn Web>,
    pub session_watcher: Box<dyn SessionWatcher>,
    /// `None` where `features.mouse_hold` is false.
    pub mouse_hook: Option<Box<dyn MouseHook>>,
}

impl Platform {
    pub fn info(&self) -> PlatformInfo {
        PlatformInfo {
            os: self.os,
            session: self.session,
            hotkey_mode: self.hotkey.mode(),
            hotkey: self.hotkey.bound(),
            default_hotkey: self.default_hotkey,
            features: self.features,
            modifier_labels: self.modifier_labels,
            paste_key: self.paste_key,
            app_picker_label: self.app_picker_label,
            shells: self.shells,
            system_actions: self.system_actions,
        }
    }
}

/// Build the platform for the OS (compile time) and, on Linux, the session
/// type (runtime).
pub fn detect() -> Platform {
    #[cfg(windows)]
    use self::windows as os;
    #[cfg(target_os = "macos")]
    use self::macos as os;
    #[cfg(target_os = "linux")]
    use self::linux as os;

    os::platform()
}

impl Platform {
    /// One line for the startup log, e.g. `Linux (Wayland)`.
    pub fn describe(&self) -> String {
        match self.session {
            Some(session) => format!("{:?} ({session:?})", self.os),
            None => format!("{:?}", self.os),
        }
    }
}

/// Lock a mutex, recovering the data if a previous holder panicked.
/// Platform state is simple enough that a poisoned lock is still usable.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_reports_the_hotkey_implementation() {
        let platform = fake::platform();
        let info = platform.info();
        assert_eq!(info.hotkey_mode, HotkeyMode::Native);
        assert_eq!(info.hotkey.as_deref(), Some("Ctrl+Alt+Space"));
    }

    #[test]
    fn this_platform_offers_mouse_hold_only_with_a_hook() {
        let platform = detect();
        assert_eq!(platform.features.mouse_hold, platform.mouse_hook.is_some());
    }

    #[test]
    fn info_serializes_in_camel_case() {
        let json = serde_json::to_value(fake::platform().info()).expect("serializes");
        assert_eq!(json["os"], "windows");
        assert_eq!(json["hotkeyMode"], "native");
        assert_eq!(json["defaultHotkey"], "Ctrl+Alt+Space");
        assert_eq!(json["features"]["cursorPosition"], true);
        assert_eq!(json["modifierLabels"]["meta"], "Win");
        assert_eq!(json["modifierLabels"]["joiner"], "+");
        assert_eq!(json["shells"][0], "powershell");
        assert_eq!(json["systemActions"][0], "lock");
        assert!(json["session"].is_null());
    }
}
