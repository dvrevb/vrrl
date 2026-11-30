//! `config.json`: the item tree and the settings, in one versioned file in
//! the app's config folder. Mirrored by hand in `src/shared/types.ts`.
//!
//! The file is read once at startup and written whenever Settings saves.
//! Edits made to it by hand while vrrl runs are picked up at the next start.

use std::collections::{BTreeSet, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock, RwLockReadGuard};

use serde::{Deserialize, Serialize};

use super::model::{Item, ItemKind, MouseButton, Os, Shell, SystemAction};
use crate::platform::Storage;

pub const FILE_NAME: &str = "config.json";
/// Where an unreadable config file is kept, so vrrl never overwrites it.
pub const BROKEN_FILE_NAME: &str = "config.broken.json";
/// The layout this build reads and writes. Raise it, and migrate older
/// files in `parse`, whenever the layout changes incompatibly.
pub const VERSION: u64 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub version: u64,
    #[serde(default)]
    pub settings: Settings,
    pub root: Item,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The wheel's shortcut in Tauri accelerator syntax (`Ctrl+Alt+Space`).
    /// `None` uses the platform's default, so a copied config still gets
    /// the right one on another OS.
    pub hotkey: Option<String>,
    /// After pasting a snippet, put back the text the clipboard held before.
    pub restore_clipboard: bool,
    /// How long a copied password stays on the clipboard.
    pub clipboard_clear_seconds: u32,
    /// How long the vault stays unlocked without being used.
    pub vault_lock_minutes: u32,
    /// The mouse button that opens the wheel when held, or `None`. Ignored
    /// where the platform can't watch the mouse (Wayland).
    pub mouse_button: Option<MouseButton>,
    /// How long the mouse button is held before the wheel opens.
    pub hold_milliseconds: u32,
    /// Leave the mouse button to the app while a full-screen app is in front.
    pub pause_in_fullscreen: bool,
    /// Show each website's own icon, fetched from the site. Off, vrrl asks
    /// no site for anything.
    pub site_icons: bool,
    /// Play the wheel's clicks: cylinders locking in and turning, an item
    /// chosen.
    pub click_sound: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: None,
            restore_clipboard: true,
            clipboard_clear_seconds: 20,
            vault_lock_minutes: 15,
            mouse_button: None,
            hold_milliseconds: 250,
            pause_in_fullscreen: true,
            site_icons: true,
            click_sound: false,
        }
    }
}

/// The values `clipboard_clear_seconds` may take.
pub const CLEAR_SECONDS: std::ops::RangeInclusive<u32> = 5..=600;
/// The values `vault_lock_minutes` may take.
pub const LOCK_MINUTES: std::ops::RangeInclusive<u32> = 1..=1440;
/// The values `hold_milliseconds` may take.
pub const HOLD_MILLISECONDS: std::ops::RangeInclusive<u32> = 150..=1500;

/// Something to fix before a config can be saved.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// The item at fault, or `None` for a setting or the tree as a whole.
    pub item_id: Option<String>,
    /// The field at fault, named as in the JSON (`label`, `url`, `hotkey`, …).
    pub field: &'static str,
    pub message: String,
}

/// What this platform can run, which some fields are checked against.
pub struct Rules<'a> {
    pub os: Os,
    pub shells: &'a [Shell],
    pub system_actions: &'a [SystemAction],
    /// The password refs that will have a password once saved, when that
    /// can be known (the vault is unlocked). Password items outside it need
    /// one entered.
    pub secrets: Option<&'a BTreeSet<String>>,
}

/// Read a config file's text, migrating older layouts.
pub fn parse(text: &str) -> Result<Config, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("it isn't valid JSON ({e})"))?;
    match value.get("version").and_then(serde_json::Value::as_u64) {
        Some(VERSION) => {}
        Some(v) if v > VERSION => {
            return Err(format!("it was written by a newer version of vrrl (layout {v})"));
        }
        Some(v) => return Err(format!("its layout version {v} isn't one vrrl knows")),
        None => return Err("it has no layout version".to_owned()),
    }
    let config: Config =
        serde_json::from_str(text).map_err(|e| format!("it doesn't have the expected layout ({e})"))?;
    if let Some(problem) = structure_problems(&config.root).into_iter().next() {
        return Err(problem.message);
    }
    Ok(config)
}

pub fn to_json(config: &Config) -> String {
    // A tree of strings, enums and bools always serializes.
    serde_json::to_string_pretty(config).expect("a config serializes to JSON")
}

/// Everything that stops `config` from being saved. Empty means it's fine.
pub fn validate(config: &Config, rules: &Rules) -> Vec<Problem> {
    let mut problems = structure_problems(&config.root);
    if let Some(hotkey) = &config.settings.hotkey
        && let Some(message) = hotkey_problem(hotkey)
    {
        problems.push(Problem {
            item_id: None,
            field: "hotkey",
            message,
        });
    }
    let settings = &config.settings;
    if !CLEAR_SECONDS.contains(&settings.clipboard_clear_seconds) {
        problems.push(Problem {
            item_id: None,
            field: "clipboardClearSeconds",
            message: format!(
                "Enter a number of seconds from {} to {}.",
                CLEAR_SECONDS.start(),
                CLEAR_SECONDS.end()
            ),
        });
    }
    if !LOCK_MINUTES.contains(&settings.vault_lock_minutes) {
        problems.push(Problem {
            item_id: None,
            field: "vaultLockMinutes",
            message: format!(
                "Enter a number of minutes from {} to {}.",
                LOCK_MINUTES.start(),
                LOCK_MINUTES.end()
            ),
        });
    }
    // Hidden in Settings while no button is chosen, so only checked then.
    if settings.mouse_button.is_some() && !HOLD_MILLISECONDS.contains(&settings.hold_milliseconds) {
        problems.push(Problem {
            item_id: None,
            field: "holdMilliseconds",
            message: format!(
                "Enter a number of milliseconds from {} to {}.",
                HOLD_MILLISECONDS.start(),
                HOLD_MILLISECONDS.end()
            ),
        });
    }
    check_items(&config.root, true, rules, &mut problems);
    problems
}

/// Every password ref in the tree, on every system.
pub fn secret_refs(root: &Item) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    root.walk(&mut |item| {
        if let ItemKind::Password { secret_ref, .. } = &item.kind {
            refs.insert(secret_ref.clone());
        }
    });
    refs
}

/// Problems that make a tree unusable at all, whatever the platform.
fn structure_problems(root: &Item) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut whole = |message: String| {
        problems.push(Problem {
            item_id: None,
            field: "root",
            message,
        })
    };
    if !root.is_group() {
        whole("the top of the tree isn't a group".to_owned());
    }
    let mut seen = HashSet::new();
    let mut duplicate = None;
    let mut unnamed = false;
    root.walk(&mut |item| {
        if item.id.trim().is_empty() {
            unnamed = true;
        } else if !seen.insert(item.id.as_str()) && duplicate.is_none() {
            duplicate = Some(item.id.clone());
        }
    });
    if unnamed {
        whole("an item has no id".to_owned());
    }
    if let Some(id) = duplicate {
        whole(format!("two items share the id \"{id}\""));
    }
    problems
}

/// A shortcut without Ctrl, Alt or the system key would take over a key
/// people type with (Shift alone doesn't help: Shift+K is a capital K).
pub fn hotkey_problem(accelerator: &str) -> Option<String> {
    let mut parts: Vec<&str> = accelerator.split('+').map(str::trim).collect();
    let key = parts.pop().unwrap_or_default();
    if key.is_empty() {
        return Some("The shortcut needs a key besides the modifiers.".to_owned());
    }
    let has_modifier = parts.iter().any(|m| {
        matches!(
            m.to_ascii_lowercase().as_str(),
            "ctrl" | "control" | "alt" | "option" | "super" | "meta" | "cmd" | "command" | "commandorcontrol" | "cmdorctrl"
        )
    });
    (!has_modifier).then(|| {
        "Add a modifier other than Shift, so the shortcut doesn't take over a key you type with.".to_owned()
    })
}

fn check_items(item: &Item, is_root: bool, rules: &Rules, problems: &mut Vec<Problem>) {
    // Items for other systems are checked there: a zsh script meant for
    // macOS is fine in a config edited on Windows.
    if !item.shows_on(rules.os) {
        return;
    }
    let mut problem = |field: &'static str, message: String| {
        problems.push(Problem {
            item_id: Some(item.id.clone()),
            field,
            message,
        })
    };
    if !is_root && item.label.trim().is_empty() {
        problem("label", "Give this item a name.".to_owned());
    }
    match &item.kind {
        ItemKind::Group { children } => {
            for child in children {
                check_items(child, false, rules, problems);
            }
        }
        ItemKind::Website { url, .. } => {
            if !has_scheme(url.trim()) {
                problem("url", "Enter a web address, like https://example.com.".to_owned());
            }
        }
        ItemKind::App { path, .. } => {
            if path.trim().is_empty() {
                problem("path", "Enter the app's path, or drop the app onto this window.".to_owned());
            }
        }
        ItemKind::Path { path } => {
            if path.trim().is_empty() {
                problem("path", "Enter the path of a file or folder.".to_owned());
            }
        }
        ItemKind::Script {
            shell, command, file, ..
        } => {
            if !rules.shells.contains(shell) {
                problem(
                    "shell",
                    format!(
                        "{} doesn't run on {}. Pick another shell, or don't show this item on {}.",
                        shell.name(),
                        rules.os.name(),
                        rules.os.name()
                    ),
                );
            }
            match (non_empty(command), non_empty(file)) {
                (Some(_), None) | (None, Some(_)) => {}
                (None, None) if file.is_some() => {
                    problem("file", "Enter the path of the script file.".to_owned());
                }
                (None, None) => problem("command", "Enter the command to run.".to_owned()),
                (Some(_), Some(_)) => {
                    problem("command", "Run either a command or a script file, not both.".to_owned());
                }
            }
        }
        ItemKind::Snippet { text, .. } => {
            if text.is_empty() {
                problem("text", "Enter the snippet's text.".to_owned());
            }
        }
        ItemKind::System { action } => {
            if !rules.system_actions.contains(action) {
                problem(
                    "action",
                    format!(
                        "This action isn't available here. Pick another one, or don't show this item on {}.",
                        rules.os.name()
                    ),
                );
            }
        }
        ItemKind::Password { secret_ref, .. } => {
            if secret_ref.trim().is_empty() {
                problem("secretRef", "This password isn't linked to the vault.".to_owned());
            } else if rules.secrets.is_some_and(|secrets| !secrets.contains(secret_ref)) {
                problem("secret", "Enter the password.".to_owned());
            }
        }
    }
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// `https://…`, `mailto:…`, `vscode://…`: a scheme, then something after it.
fn has_scheme(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !rest.trim_start_matches('/').is_empty()
}

/// The config in use, and the wheel's view of it (only this system's items).
pub struct ConfigState {
    path: PathBuf,
    os: Os,
    current: RwLock<Current>,
}

struct Current {
    config: Config,
    wheel_tree: Item,
    /// Why the file couldn't be read at startup, for Settings to show.
    problem: Option<String>,
}

impl ConfigState {
    /// Read the config at `path`.
    ///
    /// - Missing (first run): `defaults` is used and written there.
    /// - Unreadable or invalid: the file is kept as `config.broken.json`,
    ///   `defaults` is used and written, and `problem()` says what happened.
    /// - Can't be accessed at all: `defaults` is used without touching the
    ///   file, and `problem()` says so.
    pub fn load(storage: &dyn Storage, path: PathBuf, os: Os, defaults: impl FnOnce() -> Config) -> Self {
        let (config, problem) = match storage.read(&path) {
            Ok(Some(text)) => match parse(&text) {
                Ok(config) => (config, None),
                Err(reason) => {
                    let config = defaults();
                    (config.clone(), Some(set_aside(storage, &path, &config, &reason)))
                }
            },
            Ok(None) => {
                let config = defaults();
                if let Err(e) = storage.write_atomic(&path, &to_json(&config)) {
                    log::warn!("Couldn't write the default config to {}: {e}", path.display());
                }
                (config, None)
            }
            Err(e) => {
                log::warn!("Couldn't read {}: {e}", path.display());
                let problem = format!(
                    "vrrl couldn't open its config file ({e}), so it started with the default items. Saving will try to replace the file."
                );
                (defaults(), Some(problem))
            }
        };
        let wheel_tree = config.root.for_os(os);
        Self {
            path,
            os,
            current: RwLock::new(Current {
                config,
                wheel_tree,
                problem,
            }),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn config(&self) -> Config {
        self.read().config.clone()
    }

    pub fn problem(&self) -> Option<String> {
        self.read().problem.clone()
    }

    /// The tree the wheel shows: only the items meant for this system.
    pub fn wheel_tree(&self) -> Item {
        self.read().wheel_tree.clone()
    }

    /// The item with `id`, if the wheel shows it.
    pub fn wheel_item(&self, id: &str) -> Option<Item> {
        self.read().wheel_tree.find(id).cloned()
    }

    /// Write `config` and make it the one in use. If writing fails, nothing
    /// changes. Returns the new wheel tree.
    pub fn save(&self, storage: &dyn Storage, config: Config) -> io::Result<Item> {
        storage.write_atomic(&self.path, &to_json(&config))?;
        let wheel_tree = config.root.for_os(self.os);
        let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
        *current = Current {
            config,
            wheel_tree: wheel_tree.clone(),
            problem: None,
        };
        Ok(wheel_tree)
    }

    fn read(&self) -> RwLockReadGuard<'_, Current> {
        self.current.read().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Move an unreadable config out of the way and write `config` in its place.
fn set_aside(storage: &dyn Storage, path: &Path, config: &Config, reason: &str) -> String {
    log::warn!("Couldn't read {}: {reason}", path.display());
    let backup = path.with_file_name(BROKEN_FILE_NAME);
    if let Err(e) = storage.rename(path, &backup) {
        log::warn!("Couldn't keep it as {}: {e}", backup.display());
        return format!(
            "vrrl couldn't read its config file: {reason}. It started with the default items and left the file alone, so saving will replace it."
        );
    }
    if let Err(e) = storage.write_atomic(path, &to_json(config)) {
        log::warn!("Couldn't write the default config to {}: {e}", path.display());
    }
    format!(
        "vrrl couldn't read its config file: {reason}. It was kept as {BROKEN_FILE_NAME}, and vrrl started with the default items."
    )
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use serde_json::json;

    use super::*;
    use crate::core::model::SnippetMode;
    use crate::platform::fake::FakeStorage;

    const OS: Os = Os::Windows;
    const SHELLS: &[Shell] = &[Shell::Powershell, Shell::Pwsh, Shell::Cmd];
    const ACTIONS: &[SystemAction] = &[SystemAction::Lock, SystemAction::Mute];

    fn rules() -> Rules<'static> {
        Rules {
            os: OS,
            shells: SHELLS,
            system_actions: ACTIONS,
            secrets: None,
        }
    }

    fn password(id: &str, secret_ref: &str) -> Item {
        item(
            id,
            ItemKind::Password {
                username: None,
                secret_ref: secret_ref.into(),
            },
        )
    }

    fn path() -> PathBuf {
        PathBuf::from("config").join(FILE_NAME)
    }

    fn broken_path() -> PathBuf {
        PathBuf::from("config").join(BROKEN_FILE_NAME)
    }

    fn item(id: &str, kind: ItemKind) -> Item {
        Item {
            id: id.into(),
            label: id.into(),
            icon: None,
            platforms: Vec::new(),
            kind,
        }
    }

    fn group(id: &str, children: Vec<Item>) -> Item {
        item(id, ItemKind::Group { children })
    }

    fn site(id: &str, url: &str) -> Item {
        item(
            id,
            ItemKind::Website {
                url: url.into(),
                browser: None,
            },
        )
    }

    fn script(id: &str, shell: Shell, command: Option<&str>, file: Option<&str>) -> Item {
        item(
            id,
            ItemKind::Script {
                shell,
                command: command.map(Into::into),
                file: file.map(Into::into),
                show_window: false,
            },
        )
    }

    fn config_with(children: Vec<Item>) -> Config {
        Config {
            version: VERSION,
            settings: Settings::default(),
            root: group("root", children),
        }
    }

    fn defaults() -> Config {
        config_with(vec![site("default-site", "https://example.com")])
    }

    /// The (item, field) pairs `validate` finds.
    fn problems(config: &Config) -> Vec<(Option<String>, &'static str)> {
        validate(config, &rules()).into_iter().map(|p| (p.item_id, p.field)).collect()
    }

    fn at(id: &str, field: &'static str) -> (Option<String>, &'static str) {
        (Some(id.to_owned()), field)
    }

    #[test]
    fn parses_a_saved_config() {
        let config = config_with(vec![site("s", "https://example.com")]);
        assert_eq!(parse(&to_json(&config)), Ok(config));
    }

    #[test]
    fn settings_default_when_missing() {
        let text = json!({ "version": 1, "root": { "id": "root", "label": "vrrl", "type": "group", "children": [] } });
        let config = parse(&text.to_string()).expect("parses");
        assert_eq!(config.settings, Settings::default());
    }

    #[test]
    fn settings_saved_before_a_setting_existed_get_its_default() {
        let text = json!({
            "version": 1,
            "settings": { "hotkey": "Ctrl+Alt+K" },
            "root": { "id": "root", "label": "vrrl", "type": "group", "children": [] }
        });
        let settings = parse(&text.to_string()).expect("parses").settings;
        assert_eq!(settings.hotkey.as_deref(), Some("Ctrl+Alt+K"));
        assert!(settings.restore_clipboard);
    }

    #[test]
    fn rejects_text_that_isnt_json() {
        let error = parse("{ nope").expect_err("rejected");
        assert!(error.starts_with("it isn't valid JSON"), "{error}");
    }

    #[test]
    fn rejects_a_config_without_a_version() {
        let text = json!({ "root": { "id": "root", "label": "vrrl", "type": "group", "children": [] } });
        assert_eq!(parse(&text.to_string()), Err("it has no layout version".to_owned()));
    }

    #[test]
    fn rejects_a_config_from_a_newer_vrrl() {
        let text = json!({ "version": 2, "root": {} });
        let error = parse(&text.to_string()).expect_err("rejected");
        assert!(error.contains("newer version of vrrl"), "{error}");
    }

    #[test]
    fn rejects_a_config_whose_items_dont_fit_the_model() {
        let text = json!({ "version": 1, "root": { "id": "root", "label": "vrrl", "type": "rocket" } });
        let error = parse(&text.to_string()).expect_err("rejected");
        assert!(error.starts_with("it doesn't have the expected layout"), "{error}");
    }

    #[test]
    fn rejects_duplicate_ids_when_parsing() {
        let config = config_with(vec![site("same", "https://a.example"), site("same", "https://b.example")]);
        assert_eq!(parse(&to_json(&config)), Err("two items share the id \"same\"".to_owned()));
    }

    #[test]
    fn rejects_a_root_that_isnt_a_group() {
        let config = Config {
            version: VERSION,
            settings: Settings::default(),
            root: site("root", "https://example.com"),
        };
        assert_eq!(problems(&config), [(None, "root")]);
    }

    #[test]
    fn a_complete_config_has_no_problems() {
        let config = config_with(vec![
            site("s", "https://example.com"),
            site("mail", "mailto:me@example.com"),
            script("cmd", Shell::Pwsh, Some("Get-Date"), None),
            script("file", Shell::Cmd, None, Some("C:\\backup.cmd")),
            item(
                "m",
                ItemKind::System {
                    action: SystemAction::Mute,
                },
            ),
            group("empty-group", Vec::new()),
        ]);
        let found = problems(&config);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn an_item_needs_a_name() {
        let mut nameless = site("s", "https://example.com");
        nameless.label = "  ".into();
        assert_eq!(problems(&config_with(vec![nameless])), [at("s", "label")]);
    }

    #[test]
    fn a_website_needs_an_address_with_a_scheme() {
        let config = config_with(vec![site("bare", "example.com"), site("empty", ""), site("scheme-only", "https://")]);
        assert_eq!(
            problems(&config),
            [at("bare", "url"), at("empty", "url"), at("scheme-only", "url")]
        );
    }

    #[test]
    fn a_script_runs_a_command_or_a_file() {
        let config = config_with(vec![
            script("neither", Shell::Cmd, None, None),
            script("empty-file", Shell::Cmd, None, Some(" ")),
            script("both", Shell::Cmd, Some("dir"), Some("a.cmd")),
        ]);
        assert_eq!(
            problems(&config),
            [at("neither", "command"), at("empty-file", "file"), at("both", "command")]
        );
    }

    #[test]
    fn a_script_needs_a_shell_this_system_has() {
        let config = config_with(vec![script("z", Shell::Zsh, Some("ls"), None)]);
        let found = validate(&config, &rules());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].field, "shell");
        assert_eq!(
            found[0].message,
            "zsh doesn't run on Windows. Pick another shell, or don't show this item on Windows."
        );
    }

    #[test]
    fn items_for_other_systems_arent_checked_here() {
        let mut mac_script = script("z", Shell::Zsh, Some("ls"), None);
        mac_script.platforms = vec![Os::Macos];
        let mut mac_group = group("g", vec![site("bare", "example.com")]);
        mac_group.platforms = vec![Os::Macos, Os::Linux];
        let found = problems(&config_with(vec![mac_script, mac_group]));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_system_action_must_be_available_here() {
        let config = config_with(vec![item(
            "desk",
            ItemKind::System {
                action: SystemAction::ShowDesktop,
            },
        )]);
        assert_eq!(problems(&config), [at("desk", "action")]);
    }

    #[test]
    fn a_snippet_needs_text() {
        let config = config_with(vec![item(
            "t",
            ItemKind::Snippet {
                text: String::new(),
                mode: SnippetMode::Paste,
            },
        )]);
        assert_eq!(problems(&config), [at("t", "text")]);
    }

    #[test]
    fn a_shortcut_needs_a_modifier_other_than_shift() {
        assert_eq!(hotkey_problem("Ctrl+Alt+Space"), None);
        assert_eq!(hotkey_problem("Super+Shift+K"), None);
        assert!(hotkey_problem("Shift+K").is_some());
        assert!(hotkey_problem("K").is_some());
        assert!(hotkey_problem("Ctrl+").is_some());
    }

    #[test]
    fn validates_the_shortcut_setting() {
        let mut config = config_with(Vec::new());
        config.settings.hotkey = Some("Shift+K".into());
        assert_eq!(problems(&config), [(None, "hotkey")]);
    }

    #[test]
    fn settings_saved_before_the_vault_get_its_timers() {
        let text = json!({
            "version": 1,
            "settings": { "hotkey": null, "restoreClipboard": false },
            "root": { "id": "root", "label": "vrrl", "type": "group", "children": [] }
        });
        let settings = parse(&text.to_string()).expect("parses").settings;
        assert_eq!(settings.clipboard_clear_seconds, 20);
        assert_eq!(settings.vault_lock_minutes, 15);
        assert!(!settings.restore_clipboard);
    }

    #[test]
    fn the_vault_timers_stay_in_range() {
        let mut config = config_with(Vec::new());
        config.settings.clipboard_clear_seconds = 4;
        config.settings.vault_lock_minutes = 0;
        assert_eq!(problems(&config), [(None, "clipboardClearSeconds"), (None, "vaultLockMinutes")]);
        config.settings.clipboard_clear_seconds = 600;
        config.settings.vault_lock_minutes = 1440;
        assert!(problems(&config).is_empty());
        config.settings.clipboard_clear_seconds = 601;
        config.settings.vault_lock_minutes = 1441;
        assert_eq!(problems(&config).len(), 2);
    }

    #[test]
    fn settings_saved_before_mouse_hold_leave_it_off() {
        let text = json!({
            "version": 1,
            "settings": { "hotkey": null, "vaultLockMinutes": 30 },
            "root": { "id": "root", "label": "vrrl", "type": "group", "children": [] }
        });
        let settings = parse(&text.to_string()).expect("parses").settings;
        assert_eq!(settings.mouse_button, None);
        assert_eq!(settings.hold_milliseconds, 250);
        assert!(settings.pause_in_fullscreen);
        assert_eq!(settings.vault_lock_minutes, 30);
    }

    #[test]
    fn settings_saved_before_site_icons_and_sound_show_icons_without_a_click() {
        let text = json!({
            "version": 1,
            "settings": { "hotkey": null, "mouseButton": "middle" },
            "root": { "id": "root", "label": "vrrl", "type": "group", "children": [] }
        });
        let settings = parse(&text.to_string()).expect("parses").settings;
        assert!(settings.site_icons);
        assert!(!settings.click_sound);
        assert_eq!(settings.mouse_button, Some(MouseButton::Middle));
    }

    #[test]
    fn site_icons_and_sound_are_saved_in_camel_case() {
        let mut config = config_with(Vec::new());
        config.settings.site_icons = false;
        config.settings.click_sound = true;
        let json: serde_json::Value = serde_json::from_str(&to_json(&config)).expect("JSON");
        assert_eq!(json["settings"]["siteIcons"], false);
        assert_eq!(json["settings"]["clickSound"], true);
        assert_eq!(parse(&to_json(&config)), Ok(config));
    }

    #[test]
    fn the_mouse_button_is_saved_by_name() {
        let mut config = config_with(Vec::new());
        config.settings.mouse_button = Some(MouseButton::Back);
        let json: serde_json::Value = serde_json::from_str(&to_json(&config)).expect("JSON");
        assert_eq!(json["settings"]["mouseButton"], "back");
        assert_eq!(json["settings"]["holdMilliseconds"], 250);
        assert_eq!(json["settings"]["pauseInFullscreen"], true);
        assert_eq!(parse(&to_json(&config)), Ok(config));
    }

    #[test]
    fn the_hold_time_stays_in_range_while_a_button_is_chosen() {
        let mut config = config_with(Vec::new());
        config.settings.mouse_button = Some(MouseButton::Middle);
        config.settings.hold_milliseconds = 149;
        assert_eq!(problems(&config), [(None, "holdMilliseconds")]);
        config.settings.hold_milliseconds = 150;
        assert!(problems(&config).is_empty());
        config.settings.hold_milliseconds = 1500;
        assert!(problems(&config).is_empty());
        config.settings.hold_milliseconds = 1501;
        assert_eq!(problems(&config), [(None, "holdMilliseconds")]);
    }

    #[test]
    fn the_hold_time_isnt_checked_without_a_button() {
        let mut config = config_with(Vec::new());
        config.settings.hold_milliseconds = 0;
        assert!(problems(&config).is_empty());
    }

    #[test]
    fn a_password_needs_one_once_the_vault_can_tell() {
        let config = config_with(vec![password("bank", "r1"), password("router", "r2")]);
        // Locked: nothing to go by.
        assert!(problems(&config).is_empty());
        let stored = BTreeSet::from(["r1".to_owned()]);
        let found: Vec<_> = validate(
            &config,
            &Rules {
                secrets: Some(&stored),
                ..rules()
            },
        )
        .into_iter()
        .map(|p| (p.item_id, p.field, p.message))
        .collect();
        assert_eq!(found, [(Some("router".to_owned()), "secret", "Enter the password.".to_owned())]);
    }

    #[test]
    fn collects_password_refs_from_every_system() {
        let mut mac = password("mac", "r-mac");
        mac.platforms = vec![Os::Macos];
        let root = group("root", vec![password("a", "r1"), group("g", vec![mac, site("s", "https://x.example")])]);
        assert_eq!(secret_refs(&root), BTreeSet::from(["r1".to_owned(), "r-mac".to_owned()]));
    }

    #[test]
    fn first_run_writes_the_defaults() {
        let storage = FakeStorage::default();
        let state = ConfigState::load(&storage, path(), OS, defaults);
        assert_eq!(state.config(), defaults());
        assert_eq!(state.problem(), None);
        assert_eq!(storage.file(&path()).map(|t| parse(&t)), Some(Ok(defaults())));
    }

    #[test]
    fn loads_an_existing_config() {
        let saved = config_with(vec![site("mine", "https://example.org")]);
        let storage = FakeStorage::with_file(&path(), &to_json(&saved));
        let state = ConfigState::load(&storage, path(), OS, defaults);
        assert_eq!(state.config(), saved);
        assert_eq!(state.problem(), None);
    }

    #[test]
    fn keeps_an_unreadable_config_and_starts_with_the_defaults() {
        let storage = FakeStorage::with_file(&path(), "{ nope");
        let state = ConfigState::load(&storage, path(), OS, defaults);
        assert_eq!(state.config(), defaults());
        assert_eq!(storage.file(&broken_path()).as_deref(), Some("{ nope"));
        assert_eq!(storage.file(&path()).map(|t| parse(&t)), Some(Ok(defaults())));
        let problem = state.problem().expect("explains what happened");
        assert!(problem.contains("isn't valid JSON"), "{problem}");
        assert!(problem.contains(BROKEN_FILE_NAME), "{problem}");
    }

    #[test]
    fn leaves_an_unreadable_config_alone_if_it_cant_be_moved() {
        let storage = FakeStorage::with_file(&path(), "{ nope");
        storage.fail_writes.store(true, Ordering::Relaxed);
        let state = ConfigState::load(&storage, path(), OS, defaults);
        assert_eq!(state.config(), defaults());
        assert_eq!(storage.file(&path()).as_deref(), Some("{ nope"));
        assert!(state.problem().expect("explains").contains("left the file alone"));
    }

    #[test]
    fn the_wheel_tree_holds_only_this_systems_items() {
        let mut mac_only = site("mac", "https://example.org");
        mac_only.platforms = vec![Os::Macos];
        let saved = config_with(vec![site("everywhere", "https://example.com"), mac_only]);
        let storage = FakeStorage::with_file(&path(), &to_json(&saved));
        let state = ConfigState::load(&storage, path(), OS, defaults);
        assert!(state.wheel_item("everywhere").is_some());
        assert!(state.wheel_item("mac").is_none());
        assert!(state.config().root.find("mac").is_some());
    }

    #[test]
    fn saving_writes_the_file_and_updates_the_wheel() {
        let storage = FakeStorage::default();
        let state = ConfigState::load(&storage, path(), OS, defaults);
        let edited = config_with(vec![site("new", "https://example.net")]);
        let wheel = state.save(&storage, edited.clone()).expect("saves");
        assert!(wheel.find("new").is_some());
        assert_eq!(state.config(), edited);
        assert_eq!(storage.file(&path()).map(|t| parse(&t)), Some(Ok(edited)));
    }

    #[test]
    fn a_failed_save_changes_nothing() {
        let storage = FakeStorage::default();
        let state = ConfigState::load(&storage, path(), OS, defaults);
        storage.fail_writes.store(true, Ordering::Relaxed);
        let result = state.save(&storage, config_with(Vec::new()));
        assert_eq!(result.map_err(|e| e.kind()), Err(io::ErrorKind::PermissionDenied));
        assert_eq!(state.config(), defaults());
        assert!(state.wheel_item("default-site").is_some());
    }

    #[test]
    fn saving_clears_the_load_problem() {
        let storage = FakeStorage::with_file(&path(), "{ nope");
        let state = ConfigState::load(&storage, path(), OS, defaults);
        state.save(&storage, defaults()).expect("saves");
        assert_eq!(state.problem(), None);
    }
}
