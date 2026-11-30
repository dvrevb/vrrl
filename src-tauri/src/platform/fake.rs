//! A test double for the platform layer. It records calls instead of
//! touching the OS, so core logic can be tested on any machine.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, WebviewWindow};

use super::{
    AppLaunch, Clipboard, DefaultApp, FocusToken, Features, Hotkey, HotkeyMode, Icon, Input, InstalledApp,
    Launcher, ModifierLabels, Notifier, Os, Overlay, OverlayContext, PasteOutcome, Platform, ScriptRun,
    ScriptSource, SessionFn, SessionWatcher, Storage, System, TriggerFn, Web, lock,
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
    pub files: Mutex<HashMap<PathBuf, Vec<u8>>>,
    pub fail_writes: AtomicBool,
}

impl FakeStorage {
    pub fn with_file(path: &Path, contents: &str) -> Self {
        let storage = Self::default();
        lock(&storage.files).insert(path.to_owned(), contents.as_bytes().to_vec());
        storage
    }

    /// A text file's contents.
    pub fn file(&self, path: &Path) -> Option<String> {
        self.bytes(path).map(|b| String::from_utf8(b).expect("a text file"))
    }

    pub fn bytes(&self, path: &Path) -> Option<Vec<u8>> {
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
    fn read_bytes(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
        Ok(self.bytes(path))
    }

    fn write_bytes_atomic(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        self.check_writable()?;
        lock(&self.files).insert(path.to_owned(), contents.to_vec());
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

/// What `FakeLauncher` was asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    OpenUrl {
        url: String,
        browser: Option<String>,
    },
    OpenPath(String),
    LaunchApp {
        path: String,
        args: Vec<String>,
        cwd: Option<String>,
    },
    RunScript {
        shell: Shell,
        command: Option<String>,
        file: Option<String>,
        show_window: bool,
        cwd: Option<PathBuf>,
    },
}

/// Records what it's asked to open. Set `fail` to make every call fail with
/// that message.
#[derive(Default)]
pub struct FakeLauncher {
    pub calls: Mutex<Vec<Call>>,
    pub fail: Mutex<Option<String>>,
}

impl FakeLauncher {
    fn record(&self, call: Call) -> anyhow::Result<()> {
        if let Some(message) = lock(&self.fail).clone() {
            anyhow::bail!(message);
        }
        lock(&self.calls).push(call);
        Ok(())
    }
}

impl Launcher for FakeLauncher {
    fn open_url(&self, url: &str, browser: Option<&str>) -> anyhow::Result<()> {
        self.record(Call::OpenUrl {
            url: url.to_owned(),
            browser: browser.map(str::to_owned),
        })
    }

    fn open_path(&self, path: &str) -> anyhow::Result<()> {
        self.record(Call::OpenPath(path.to_owned()))
    }

    fn launch_app(&self, app: &AppLaunch) -> anyhow::Result<()> {
        self.record(Call::LaunchApp {
            path: app.path.to_owned(),
            args: app.args.to_vec(),
            cwd: app.cwd.map(str::to_owned),
        })
    }

    fn run_script(&self, script: &ScriptRun) -> anyhow::Result<()> {
        let (command, file) = match script.source {
            ScriptSource::Command(c) => (Some(c.to_owned()), None),
            ScriptSource::File(f) => (None, Some(f.to_owned())),
        };
        self.record(Call::RunScript {
            shell: script.shell,
            command,
            file,
            show_window: script.show_window,
            cwd: script.cwd.map(Path::to_path_buf),
        })
    }

    fn installed_apps(&self) -> anyhow::Result<Vec<InstalledApp>> {
        Ok(Vec::new())
    }

    fn icon(&self, _path: &str) -> anyhow::Result<Option<Icon>> {
        Ok(None)
    }

    fn default_apps(&self) -> Vec<DefaultApp> {
        Vec::new()
    }
}

#[derive(Default)]
pub struct FakeSystem {
    pub ran: Mutex<Vec<SystemAction>>,
}

impl System for FakeSystem {
    fn run(&self, action: SystemAction) -> anyhow::Result<()> {
        lock(&self.ran).push(action);
        Ok(())
    }
}

/// Clipboard text in memory, with or without a change counter.
pub struct FakeClipboard {
    pub text: Mutex<Option<String>>,
    /// Whether the text was put there as a secret.
    pub secret: AtomicBool,
    has_marker: bool,
    writes: AtomicU64,
}

impl FakeClipboard {
    /// Like Windows and macOS, which count clipboard changes.
    pub fn with_marker() -> Self {
        Self {
            text: Mutex::new(None),
            secret: AtomicBool::new(false),
            has_marker: true,
            writes: AtomicU64::new(0),
        }
    }

    fn write(&self, text: Option<&str>, secret: bool) {
        *lock(&self.text) = text.map(str::to_owned);
        self.secret.store(secret, Ordering::Relaxed);
        self.writes.fetch_add(1, Ordering::Relaxed);
    }

    /// Like Linux, which doesn't.
    pub fn without_marker() -> Self {
        Self {
            has_marker: false,
            ..Self::with_marker()
        }
    }
}

impl Clipboard for FakeClipboard {
    fn text(&self) -> anyhow::Result<Option<String>> {
        Ok(lock(&self.text).clone())
    }

    fn set_text(&self, text: &str) -> anyhow::Result<()> {
        self.write(Some(text), false);
        Ok(())
    }

    fn set_secret(&self, text: &str) -> anyhow::Result<()> {
        self.write(Some(text), true);
        Ok(())
    }

    fn clear(&self) -> anyhow::Result<()> {
        self.write(None, false);
        Ok(())
    }

    fn change_marker(&self) -> Option<u64> {
        self.has_marker.then(|| self.writes.load(Ordering::Relaxed))
    }
}

/// Records each paste, with the clipboard's text at that moment.
pub struct FakeInput {
    outcome: PasteOutcome,
    clipboard: Option<Arc<FakeClipboard>>,
    pub pasted: Mutex<Vec<Option<String>>>,
}

impl FakeInput {
    /// Pastes what's on `clipboard`.
    pub fn pasting(clipboard: &Arc<FakeClipboard>) -> Self {
        Self {
            outcome: PasteOutcome::Pasted,
            clipboard: Some(clipboard.clone()),
            pasted: Mutex::new(Vec::new()),
        }
    }

    /// Like Wayland, which can't paste into other apps.
    pub fn copying_only() -> Self {
        Self {
            outcome: PasteOutcome::CopiedOnly,
            clipboard: None,
            pasted: Mutex::new(Vec::new()),
        }
    }
}

impl Input for FakeInput {
    fn paste(&self) -> anyhow::Result<PasteOutcome> {
        if self.outcome == PasteOutcome::Pasted {
            let text = self.clipboard.as_ref().and_then(|c| lock(&c.text).clone());
            lock(&self.pasted).push(text);
        }
        Ok(self.outcome)
    }
}

#[derive(Default)]
pub struct FakeNotifier {
    pub shown: Mutex<Vec<(String, String)>>,
}

impl Notifier for FakeNotifier {
    fn notify(&self, _app: &AppHandle, title: &str, body: &str) -> anyhow::Result<()> {
        lock(&self.shown).push((title.to_owned(), body.to_owned()));
        Ok(())
    }
}

/// What a fake website answers: its body (`Ok(Some)`), a refusal
/// (`Ok(None)`), or nothing (`Err`, the message).
pub type WebAnswer = Result<Option<Vec<u8>>, String>;

/// Websites in memory. URLs it doesn't know are unreachable. Records every
/// URL asked for.
#[derive(Default)]
pub struct FakeWeb {
    pub answers: Mutex<HashMap<String, WebAnswer>>,
    pub asked: Mutex<Vec<String>>,
}

impl FakeWeb {
    pub fn answering(url: &str, answer: WebAnswer) -> Self {
        let web = Self::default();
        lock(&web.answers).insert(url.to_owned(), answer);
        web
    }
}

impl Web for FakeWeb {
    fn get(&self, url: &str, limit: usize) -> anyhow::Result<Option<Vec<u8>>> {
        lock(&self.asked).push(url.to_owned());
        match lock(&self.answers).get(url) {
            Some(Ok(Some(body))) if body.len() > limit => Ok(None),
            Some(Ok(answer)) => Ok(answer.clone()),
            Some(Err(message)) => Err(anyhow::anyhow!(message.clone())),
            None => Err(anyhow::anyhow!("The server name or address could not be resolved")),
        }
    }
}

/// Never reports anything; tests call the vault's lock directly.
pub struct FakeSessionWatcher;

impl SessionWatcher for FakeSessionWatcher {
    fn watch(&self, _on_event: SessionFn) -> anyhow::Result<()> {
        Ok(())
    }
}

/// A Windows-like platform with a bound `Ctrl+Alt+Space` hotkey and no
/// mouse hook.
pub fn platform() -> Platform {
    Platform {
        os: Os::Windows,
        session: None,
        features: Features {
            cursor_position: true,
            focus_restore: true,
            mouse_hold: false,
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
        launcher: Box::new(FakeLauncher::default()),
        system: Box::new(FakeSystem::default()),
        clipboard: Box::new(FakeClipboard::with_marker()),
        input: Box::new(FakeInput::copying_only()),
        notifier: Box::new(FakeNotifier::default()),
        web: Box::new(FakeWeb::default()),
        session_watcher: Box::new(FakeSessionWatcher),
        mouse_hook: None,
    }
}
