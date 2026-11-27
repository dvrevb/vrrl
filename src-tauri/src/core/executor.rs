//! Running an item: what each kind of item asks of the platform.
//!
//! The wheel has already closed and given focus back by the time an item
//! runs, so a snippet pastes into the app the user was in.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::bail;

use super::clipboard::Mark;
use super::model::{Item, ItemKind, SnippetMode, SystemAction};
use crate::platform::{AppLaunch, Clipboard, Input, Launcher, PasteOutcome, ScriptRun, ScriptSource, System};

/// How long focus gets to settle on the previous app before a paste.
pub const PASTE_DELAY: Duration = Duration::from_millis(60);
/// How long the app gets to read a pasted snippet before the clipboard's
/// earlier text comes back.
pub const RESTORE_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// The snippet is on the clipboard for the user to paste, because this
    /// platform can't paste into other apps.
    Copied,
}

/// Everything running an item needs.
pub struct Runner<'a> {
    pub launcher: &'a dyn Launcher,
    pub system: &'a dyn System,
    pub clipboard: &'a dyn Clipboard,
    pub input: &'a dyn Input,
    /// System actions this platform can run.
    pub system_actions: &'a [SystemAction],
    pub home: Option<&'a Path>,
    /// Put the clipboard's earlier text back after pasting a snippet.
    pub restore_clipboard: bool,
    /// Pauses the running thread; tests pass one that only records.
    pub wait: &'a dyn Fn(Duration),
}

impl Runner<'_> {
    pub fn run(&self, item: &Item) -> anyhow::Result<Outcome> {
        match &item.kind {
            ItemKind::Group { .. } => bail!("It's a group, which opens in the wheel."),
            ItemKind::Website { url, browser } => {
                let browser = browser.as_deref().map(str::trim).filter(|b| !b.is_empty());
                self.launcher.open_url(url.trim(), browser.map(|b| self.expand(b)).as_deref())?;
            }
            ItemKind::App { path, args, cwd } => {
                let path = self.expand(path);
                let cwd = cwd.as_deref().map(str::trim).filter(|c| !c.is_empty()).map(|c| self.expand(c));
                self.launcher.launch_app(&AppLaunch {
                    path: &path,
                    args,
                    cwd: cwd.as_deref(),
                })?;
            }
            ItemKind::Path { path } => self.launcher.open_path(&self.expand(path))?,
            ItemKind::Script {
                shell,
                command,
                file,
                show_window,
            } => {
                let file = non_empty(file).map(|f| self.expand(f));
                let (source, cwd) = match (&file, non_empty(command)) {
                    // A script file runs in its own folder, a command in the home folder.
                    (Some(file), _) => (ScriptSource::File(file), parent(file)),
                    (None, Some(command)) => (ScriptSource::Command(command), self.home.map(Path::to_path_buf)),
                    (None, None) => bail!("It has no command or script file to run."),
                };
                self.launcher.run_script(&ScriptRun {
                    shell: *shell,
                    source,
                    show_window: *show_window,
                    cwd: cwd.as_deref(),
                })?;
            }
            ItemKind::Snippet { text, mode } => return self.snippet(text, *mode),
            ItemKind::System { action } => {
                if !self.system_actions.contains(action) {
                    bail!("This action isn't available on this system.");
                }
                self.system.run(*action)?;
            }
            // The wheel copies passwords through `copy_secret`, never here.
            ItemKind::Password { .. } => bail!("Passwords are copied from the vault."),
        }
        Ok(Outcome::Done)
    }

    fn snippet(&self, text: &str, mode: SnippetMode) -> anyhow::Result<Outcome> {
        let previous = if mode == SnippetMode::Paste && self.restore_clipboard {
            self.clipboard.text().unwrap_or_else(|e| {
                log::warn!("Couldn't read the clipboard: {e:#}");
                None
            })
        } else {
            None
        };
        self.clipboard.set_text(text)?;
        if mode == SnippetMode::Copy {
            return Ok(Outcome::Done);
        }
        let mark = Mark::of(self.clipboard, text);
        (self.wait)(PASTE_DELAY);
        if self.input.paste()? == PasteOutcome::CopiedOnly {
            return Ok(Outcome::Copied);
        }
        if let Some(previous) = previous {
            (self.wait)(RESTORE_DELAY);
            // Something copied in the meantime stays.
            if mark.still_there(self.clipboard)
                && let Err(e) = self.clipboard.set_text(&previous)
            {
                log::warn!("Couldn't put the clipboard's earlier text back: {e:#}");
            }
        }
        Ok(Outcome::Done)
    }

    fn expand(&self, path: &str) -> String {
        expand_home(path, self.home)
    }
}

/// What a failure notification says went wrong, e.g. `Couldn't open GitHub`.
pub fn failure_title(item: &Item) -> String {
    let verb = match &item.kind {
        ItemKind::Script { .. } | ItemKind::System { .. } => "run",
        ItemKind::Snippet {
            mode: SnippetMode::Paste, ..
        } => "paste",
        ItemKind::Snippet { .. } | ItemKind::Password { .. } => "copy",
        _ => "open",
    };
    format!("Couldn't {verb} {}", item.label.trim())
}

/// `~` and paths under it (`~/…`, `~\…`) inside the home folder, joined with
/// this system's separator. Anything else comes back trimmed but unchanged.
pub fn expand_home(path: &str, home: Option<&Path>) -> String {
    let path = path.trim();
    let Some(home) = home else {
        return path.to_owned();
    };
    if path == "~" {
        return home.to_string_lossy().into_owned();
    }
    let Some(rest) = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) else {
        return path.to_owned();
    };
    rest.split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .fold(home.to_path_buf(), |dir, part| dir.join(part))
        .to_string_lossy()
        .into_owned()
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

fn parent(file: &str) -> Option<PathBuf> {
    Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::Arc;

    use super::*;
    use crate::core::model::Shell;
    use crate::platform::fake::{Call, FakeClipboard, FakeInput, FakeLauncher, FakeSystem};
    use crate::platform::lock;

    struct Fakes {
        launcher: FakeLauncher,
        system: FakeSystem,
        clipboard: Arc<FakeClipboard>,
        input: FakeInput,
        waits: RefCell<Vec<Duration>>,
    }

    impl Fakes {
        fn new() -> Self {
            let clipboard = Arc::new(FakeClipboard::with_marker());
            Self {
                launcher: FakeLauncher::default(),
                system: FakeSystem::default(),
                input: FakeInput::pasting(&clipboard),
                clipboard,
                waits: RefCell::new(Vec::new()),
            }
        }

        fn run(&self, item: &Item) -> anyhow::Result<Outcome> {
            self.run_with(item, true, &|d| self.waits.borrow_mut().push(d))
        }

        fn run_with(&self, item: &Item, restore: bool, wait: &dyn Fn(Duration)) -> anyhow::Result<Outcome> {
            Runner {
                launcher: &self.launcher,
                system: &self.system,
                clipboard: &*self.clipboard,
                input: &self.input,
                system_actions: &[SystemAction::Lock, SystemAction::Mute],
                home: Some(Path::new("/home/ada")),
                restore_clipboard: restore,
                wait,
            }
            .run(item)
        }

        fn calls(&self) -> Vec<Call> {
            lock(&self.launcher.calls).clone()
        }
    }

    fn item(kind: ItemKind) -> Item {
        Item {
            id: "x".into(),
            label: "Thing".into(),
            icon: None,
            platforms: Vec::new(),
            kind,
        }
    }

    fn home(rest: &[&str]) -> String {
        rest.iter()
            .fold(PathBuf::from("/home/ada"), |p, part| p.join(part))
            .to_string_lossy()
            .into_owned()
    }

    fn snippet(text: &str, mode: SnippetMode) -> Item {
        item(ItemKind::Snippet { text: text.into(), mode })
    }

    #[test]
    fn opens_a_website_in_the_default_browser() {
        let fakes = Fakes::new();
        let site = item(ItemKind::Website {
            url: " https://github.com ".into(),
            browser: Some("  ".into()),
        });
        assert_eq!(fakes.run(&site).expect("runs"), Outcome::Done);
        assert_eq!(
            fakes.calls(),
            [Call::OpenUrl {
                url: "https://github.com".into(),
                browser: None
            }]
        );
    }

    #[test]
    fn opens_a_website_in_the_chosen_browser() {
        let fakes = Fakes::new();
        let site = item(ItemKind::Website {
            url: "https://github.com".into(),
            browser: Some("~/bin/firefox".into()),
        });
        fakes.run(&site).expect("runs");
        assert_eq!(
            fakes.calls(),
            [Call::OpenUrl {
                url: "https://github.com".into(),
                browser: Some(home(&["bin", "firefox"]))
            }]
        );
    }

    #[test]
    fn launches_an_app_with_its_arguments_and_folder() {
        let fakes = Fakes::new();
        let app = item(ItemKind::App {
            path: "~/apps/editor".into(),
            args: vec!["--new-window".into(), "a b".into()],
            cwd: Some("~/work".into()),
        });
        fakes.run(&app).expect("runs");
        assert_eq!(
            fakes.calls(),
            [Call::LaunchApp {
                path: home(&["apps", "editor"]),
                args: vec!["--new-window".into(), "a b".into()],
                cwd: Some(home(&["work"])),
            }]
        );
    }

    #[test]
    fn an_app_without_a_folder_leaves_it_to_the_platform() {
        let fakes = Fakes::new();
        let app = item(ItemKind::App {
            path: "C:\\Tools\\app.exe".into(),
            args: Vec::new(),
            cwd: Some(" ".into()),
        });
        fakes.run(&app).expect("runs");
        assert_eq!(
            fakes.calls(),
            [Call::LaunchApp {
                path: "C:\\Tools\\app.exe".into(),
                args: Vec::new(),
                cwd: None,
            }]
        );
    }

    #[test]
    fn opens_the_home_folder() {
        let fakes = Fakes::new();
        fakes.run(&item(ItemKind::Path { path: "~".into() })).expect("runs");
        assert_eq!(fakes.calls(), [Call::OpenPath(home(&[]))]);
    }

    #[test]
    fn runs_a_command_in_the_home_folder() {
        let fakes = Fakes::new();
        let script = item(ItemKind::Script {
            shell: Shell::Pwsh,
            command: Some("Get-Date".into()),
            file: None,
            show_window: true,
        });
        fakes.run(&script).expect("runs");
        assert_eq!(
            fakes.calls(),
            [Call::RunScript {
                shell: Shell::Pwsh,
                command: Some("Get-Date".into()),
                file: None,
                show_window: true,
                cwd: Some(PathBuf::from("/home/ada")),
            }]
        );
    }

    #[test]
    fn runs_a_script_file_in_its_own_folder() {
        let fakes = Fakes::new();
        let script = item(ItemKind::Script {
            shell: Shell::Bash,
            command: None,
            file: Some("~/scripts/backup.sh".into()),
            show_window: false,
        });
        fakes.run(&script).expect("runs");
        assert_eq!(
            fakes.calls(),
            [Call::RunScript {
                shell: Shell::Bash,
                command: None,
                file: Some(home(&["scripts", "backup.sh"])),
                show_window: false,
                cwd: Some(PathBuf::from(home(&["scripts"]))),
            }]
        );
    }

    #[test]
    fn a_bare_script_file_name_gets_no_folder() {
        let fakes = Fakes::new();
        let script = item(ItemKind::Script {
            shell: Shell::Cmd,
            command: None,
            file: Some("tidy.bat".into()),
            show_window: false,
        });
        fakes.run(&script).expect("runs");
        let calls = fakes.calls();
        let [Call::RunScript { cwd, .. }] = calls.as_slice() else {
            panic!("one script run expected");
        };
        assert_eq!(*cwd, None);
    }

    #[test]
    fn runs_a_supported_system_action() {
        let fakes = Fakes::new();
        fakes.run(&item(ItemKind::System { action: SystemAction::Mute })).expect("runs");
        assert_eq!(*lock(&fakes.system.ran), [SystemAction::Mute]);
    }

    #[test]
    fn refuses_a_system_action_this_platform_lacks() {
        let fakes = Fakes::new();
        let result = fakes.run(&item(ItemKind::System {
            action: SystemAction::ShowDesktop,
        }));
        assert!(result.is_err());
        assert!(lock(&fakes.system.ran).is_empty());
    }

    #[test]
    fn refuses_groups_and_passwords() {
        let fakes = Fakes::new();
        assert!(fakes.run(&item(ItemKind::Group { children: Vec::new() })).is_err());
        let password = item(ItemKind::Password {
            username: None,
            secret_ref: "r1".into(),
        });
        assert!(fakes.run(&password).is_err());
        assert!(fakes.calls().is_empty());
    }

    #[test]
    fn passes_on_a_launch_failure() {
        let fakes = Fakes::new();
        *lock(&fakes.launcher.fail) = Some("The system cannot find the file specified.".into());
        let error = fakes
            .run(&item(ItemKind::Path { path: "C:\\gone".into() }))
            .expect_err("fails");
        assert_eq!(error.to_string(), "The system cannot find the file specified.");
    }

    #[test]
    fn pastes_a_snippet_then_puts_the_old_text_back() {
        let fakes = Fakes::new();
        fakes.clipboard.set_text("what the user had").expect("writes");
        let outcome = fakes.run(&snippet("¯\\_(ツ)_/¯", SnippetMode::Paste)).expect("runs");

        assert_eq!(outcome, Outcome::Done);
        assert_eq!(*lock(&fakes.input.pasted), [Some("¯\\_(ツ)_/¯".to_owned())]);
        assert_eq!(lock(&fakes.clipboard.text).as_deref(), Some("what the user had"));
        assert_eq!(*fakes.waits.borrow(), [PASTE_DELAY, RESTORE_DELAY]);
    }

    #[test]
    fn keeps_what_the_user_copied_while_the_snippet_was_pasting() {
        let fakes = Fakes::new();
        fakes.clipboard.set_text("old").expect("writes");
        let copy_during_restore_wait = |d: Duration| {
            if d == RESTORE_DELAY {
                fakes.clipboard.set_text("copied meanwhile").expect("writes");
            }
        };
        fakes
            .run_with(&snippet("snippet", SnippetMode::Paste), true, &copy_during_restore_wait)
            .expect("runs");
        assert_eq!(lock(&fakes.clipboard.text).as_deref(), Some("copied meanwhile"));
    }

    #[test]
    fn keeps_the_snippet_when_putting_back_is_off() {
        let fakes = Fakes::new();
        fakes.clipboard.set_text("old").expect("writes");
        fakes
            .run_with(&snippet("snippet", SnippetMode::Paste), false, &|_| {})
            .expect("runs");
        assert_eq!(lock(&fakes.clipboard.text).as_deref(), Some("snippet"));
    }

    #[test]
    fn leaves_a_clipboard_without_text_alone_after_pasting() {
        let fakes = Fakes::new();
        fakes.run(&snippet("snippet", SnippetMode::Paste)).expect("runs");
        assert_eq!(lock(&fakes.clipboard.text).as_deref(), Some("snippet"));
        assert_eq!(*fakes.waits.borrow(), [PASTE_DELAY]);
    }

    #[test]
    fn copies_a_snippet_without_pasting() {
        let fakes = Fakes::new();
        fakes.clipboard.set_text("old").expect("writes");
        let outcome = fakes.run(&snippet("snippet", SnippetMode::Copy)).expect("runs");
        assert_eq!(outcome, Outcome::Done);
        assert!(lock(&fakes.input.pasted).is_empty());
        assert_eq!(lock(&fakes.clipboard.text).as_deref(), Some("snippet"));
    }

    #[test]
    fn says_when_the_platform_could_only_copy() {
        let fakes = Fakes {
            input: FakeInput::copying_only(),
            ..Fakes::new()
        };
        fakes.clipboard.set_text("old").expect("writes");
        let outcome = fakes.run(&snippet("snippet", SnippetMode::Paste)).expect("runs");
        assert_eq!(outcome, Outcome::Copied);
        assert_eq!(lock(&fakes.clipboard.text).as_deref(), Some("snippet"));
    }

    #[test]
    fn expand_home_handles_both_separators() {
        let home_dir = Some(Path::new("/home/ada"));
        assert_eq!(expand_home("~", home_dir), home(&[]));
        assert_eq!(expand_home(" ~/a/b ", home_dir), home(&["a", "b"]));
        assert_eq!(expand_home("~\\a\\b", home_dir), home(&["a", "b"]));
    }

    #[test]
    fn expand_home_leaves_other_paths_alone() {
        let home_dir = Some(Path::new("/home/ada"));
        assert_eq!(expand_home("~ada/x", home_dir), "~ada/x");
        assert_eq!(expand_home("C:\\x\\~", home_dir), "C:\\x\\~");
        assert_eq!(expand_home("~/x", None), "~/x");
    }

    #[test]
    fn failure_titles_name_what_was_tried() {
        assert_eq!(failure_title(&item(ItemKind::Path { path: "~".into() })), "Couldn't open Thing");
        assert_eq!(failure_title(&snippet("s", SnippetMode::Paste)), "Couldn't paste Thing");
        assert_eq!(
            failure_title(&item(ItemKind::System { action: SystemAction::Lock })),
            "Couldn't run Thing"
        );
    }
}
