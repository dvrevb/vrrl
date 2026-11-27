//! The config a new install starts with. Every item is editable later.
//!
//! Passwords start empty: they come from the vault.

use std::path::{Path, PathBuf};

use super::config::{Config, Settings, VERSION};
use super::model::{Item, ItemKind, SnippetMode, SystemAction};
use crate::platform::DefaultApp;

pub const ROOT_ID: &str = "root";

/// What the default tree needs to know about this computer.
pub struct Machine<'a> {
    /// System actions this platform can run; the others are left out.
    pub system_actions: &'a [SystemAction],
    /// The platform's file manager, text editor and terminal.
    pub apps: Vec<DefaultApp>,
    pub home: Option<PathBuf>,
    /// The Documents and Downloads folders, which can live outside the home
    /// folder (redirected to OneDrive, say).
    pub documents: Option<PathBuf>,
    pub downloads: Option<PathBuf>,
}

pub fn default_config(machine: &Machine) -> Config {
    Config {
        version: VERSION,
        settings: Settings::default(),
        root: default_tree(machine),
    }
}

pub fn default_tree(machine: &Machine) -> Item {
    group(
        ROOT_ID,
        "vrrl",
        None,
        vec![
            group("passwords", "Passwords", Some("key"), Vec::new()),
            group("websites", "Websites", Some("globe"), websites()),
            group("apps", "Apps", Some("apps"), apps(&machine.apps)),
            group("snippets", "Snippets", Some("clipboard"), snippets()),
            group("system", "System", Some("sliders"), system(machine.system_actions)),
            group("files", "Files", Some("folder"), files(machine)),
        ],
    )
}

fn websites() -> Vec<Item> {
    [
        ("github", "GitHub", "https://github.com"),
        ("stackoverflow", "Stack Overflow", "https://stackoverflow.com"),
        ("mdn", "MDN Web Docs", "https://developer.mozilla.org"),
        ("youtube", "YouTube", "https://www.youtube.com"),
        ("wikipedia", "Wikipedia", "https://www.wikipedia.org"),
        ("gmail", "Gmail", "https://mail.google.com"),
        ("maps", "Google Maps", "https://www.google.com/maps"),
        ("translate", "Google Translate", "https://translate.google.com"),
        ("reddit", "Reddit", "https://www.reddit.com"),
    ]
    .into_iter()
    .map(|(slug, label, url)| {
        item(
            &format!("websites/{slug}"),
            label,
            None,
            ItemKind::Website {
                url: url.into(),
                browser: None,
            },
        )
    })
    .collect()
}

fn apps(apps: &[DefaultApp]) -> Vec<Item> {
    apps.iter()
        .map(|app| {
            item(
                &format!("apps/{}", app.slug),
                &app.label,
                None,
                ItemKind::App {
                    path: app.path.clone(),
                    args: Vec::new(),
                    cwd: None,
                },
            )
        })
        .collect()
}

fn snippets() -> Vec<Item> {
    vec![
        snippet("snippets/shrug", "Shrug", r"¯\_(ツ)_/¯"),
        snippet("snippets/em-dash", "Em dash", "—"),
    ]
}

fn system(supported: &[SystemAction]) -> Vec<Item> {
    use SystemAction::*;
    let actions = |list: &[(&str, &str, SystemAction)]| -> Vec<Item> {
        list.iter()
            .filter(|(_, _, a)| supported.contains(a))
            .map(|&(id, label, a)| action(id, label, a))
            .collect()
    };
    let media = actions(&[
        ("system/media/play-pause", "Play or pause", PlayPause),
        ("system/media/next", "Next track", NextTrack),
        ("system/media/previous", "Previous track", PreviousTrack),
        ("system/media/mute", "Mute", Mute),
        ("system/media/volume-up", "Volume up", VolumeUp),
        ("system/media/volume-down", "Volume down", VolumeDown),
    ]);
    let power = actions(&[
        ("system/power/lock", "Lock", Lock),
        ("system/power/sleep", "Sleep", Sleep),
        ("system/power/restart", "Restart", Restart),
        ("system/power/shutdown", "Shut down", Shutdown),
    ]);
    let mut items = Vec::new();
    if !media.is_empty() {
        items.push(group("system/media", "Media", Some("music"), media));
    }
    if !power.is_empty() {
        items.push(group("system/power", "Power", Some("power"), power));
    }
    items.extend(actions(&[
        ("system/screenshot", "Screenshot", Screenshot),
        ("system/show-desktop", "Show desktop", ShowDesktop),
        ("system/task-manager", "Task manager", TaskManager),
        ("system/empty-trash", "Empty trash", EmptyTrash),
        ("system/dark-mode", "Dark mode", ToggleDarkMode),
    ]));
    items
}

fn files(machine: &Machine) -> Vec<Item> {
    let home = machine.home.as_deref();
    let mut items = vec![item("files/home", "Home", Some("home"), ItemKind::Path { path: "~".into() })];
    for (id, label, icon, dir) in [
        ("files/documents", "Documents", "document", &machine.documents),
        ("files/downloads", "Downloads", "download", &machine.downloads),
    ] {
        if let Some(dir) = dir {
            let path = home_relative(dir, home);
            items.push(item(id, label, Some(icon), ItemKind::Path { path }));
        }
    }
    items
}

/// `dir` as `~/…` when it's inside `home`, so the config reads the same on
/// another computer; otherwise as it is.
fn home_relative(dir: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| dir.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => Path::new("~").join(rest).to_string_lossy().into_owned(),
        None => dir.to_string_lossy().into_owned(),
    }
}

fn group(id: &str, label: &str, icon: Option<&str>, children: Vec<Item>) -> Item {
    item(id, label, icon, ItemKind::Group { children })
}

fn snippet(id: &str, label: &str, text: &str) -> Item {
    item(
        id,
        label,
        None,
        ItemKind::Snippet {
            text: text.into(),
            mode: SnippetMode::Paste,
        },
    )
}

fn action(id: &str, label: &str, action: SystemAction) -> Item {
    item(id, label, None, ItemKind::System { action })
}

fn item(id: &str, label: &str, icon: Option<&str>, kind: ItemKind) -> Item {
    Item {
        id: id.into(),
        label: label.into(),
        icon: icon.map(Into::into),
        platforms: Vec::new(),
        kind,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::core::config::{Rules, validate};
    use crate::core::model::{Os, Shell};

    fn machine() -> Machine<'static> {
        Machine {
            system_actions: &SystemAction::ALL,
            apps: vec![DefaultApp {
                slug: "editor",
                label: "Text editor".into(),
                path: "/usr/share/applications/editor.desktop".into(),
            }],
            home: Some(PathBuf::from("/home/ada")),
            documents: Some(PathBuf::from("/home/ada/Documents")),
            downloads: Some(PathBuf::from("/data/downloads")),
        }
    }

    fn path_of(tree: &Item, id: &str) -> Option<String> {
        match &tree.find(id)?.kind {
            ItemKind::Path { path } => Some(path.clone()),
            _ => None,
        }
    }

    #[test]
    fn root_is_a_group_of_six_categories() {
        let tree = default_tree(&machine());
        let ItemKind::Group { children } = &tree.kind else {
            panic!("root must be a group");
        };
        let labels: Vec<&str> = children.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["Passwords", "Websites", "Apps", "Snippets", "System", "Files"]);
        assert!(children.iter().all(Item::is_group));
    }

    #[test]
    fn ids_are_unique() {
        let tree = default_tree(&machine());
        let mut ids = Vec::new();
        tree.walk(&mut |i| ids.push(i.id.as_str()));
        let unique: HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len());
    }

    #[test]
    fn nests_three_levels_deep() {
        let tree = default_tree(&machine());
        let lock = tree.find("system/power/lock").expect("lock action exists");
        assert_eq!(lock.kind, ItemKind::System { action: SystemAction::Lock });
    }

    #[test]
    fn leaves_out_actions_this_platform_cant_run() {
        let supported = [SystemAction::Lock, SystemAction::Mute];
        let tree = default_tree(&Machine {
            system_actions: &supported,
            ..machine()
        });
        let mut actions = Vec::new();
        tree.walk(&mut |i| {
            if let ItemKind::System { action } = i.kind {
                actions.push(action);
            }
        });
        assert_eq!(actions, [SystemAction::Mute, SystemAction::Lock]);
    }

    #[test]
    fn drops_a_system_subgroup_left_empty() {
        let tree = default_tree(&Machine {
            system_actions: &[SystemAction::Lock],
            ..machine()
        });
        assert!(tree.find("system/media").is_none());
        assert!(tree.find("system/power").is_some());
    }

    #[test]
    fn apps_come_from_the_platform() {
        let tree = default_tree(&machine());
        let editor = tree.find("apps/editor").expect("the platform's app is there");
        assert_eq!(editor.label, "Text editor");
        assert_eq!(
            editor.kind,
            ItemKind::App {
                path: "/usr/share/applications/editor.desktop".into(),
                args: Vec::new(),
                cwd: None,
            }
        );
    }

    #[test]
    fn folders_inside_home_are_written_from_home() {
        let tree = default_tree(&machine());
        assert_eq!(path_of(&tree, "files/home").as_deref(), Some("~"));
        assert_eq!(
            path_of(&tree, "files/documents"),
            Some(Path::new("~").join("Documents").to_string_lossy().into_owned())
        );
    }

    #[test]
    fn folders_outside_home_keep_their_full_path() {
        let tree = default_tree(&machine());
        assert_eq!(
            path_of(&tree, "files/downloads"),
            Some(PathBuf::from("/data/downloads").to_string_lossy().into_owned())
        );
    }

    #[test]
    fn leaves_out_folders_the_system_doesnt_know() {
        let tree = default_tree(&Machine {
            documents: None,
            ..machine()
        });
        assert!(tree.find("files/documents").is_none());
        assert!(tree.find("files/home").is_some());
    }

    #[test]
    fn the_default_config_is_valid() {
        let rules = Rules {
            os: Os::Windows,
            shells: &[Shell::Powershell],
            system_actions: &SystemAction::ALL,
            secrets: None,
        };
        let found = validate(&default_config(&machine()), &rules);
        assert!(found.is_empty(), "{found:?}");
    }
}
