//! The tree a new install starts with. Every item is editable later.
//!
//! Apps and passwords start empty: apps come from the installed-app list
//! and passwords from the vault, in later milestones.

use super::model::{Item, ItemKind, SnippetMode, SystemAction};

pub const ROOT_ID: &str = "root";

pub fn default_tree() -> Item {
    group(
        ROOT_ID,
        "vrrl",
        None,
        vec![
            group("passwords", "Passwords", Some("key"), Vec::new()),
            group("websites", "Websites", Some("globe"), websites()),
            group("apps", "Apps", Some("apps"), Vec::new()),
            group("snippets", "Snippets", Some("clipboard"), snippets()),
            group("system", "System", Some("sliders"), system()),
            group("files", "Files", Some("folder"), files()),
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

fn snippets() -> Vec<Item> {
    vec![
        snippet("snippets/shrug", "Shrug", r"¯\_(ツ)_/¯"),
        snippet("snippets/em-dash", "Em dash", "—"),
    ]
}

fn system() -> Vec<Item> {
    use SystemAction::*;
    vec![
        group(
            "system/media",
            "Media",
            Some("music"),
            vec![
                action("system/media/play-pause", "Play or pause", PlayPause),
                action("system/media/next", "Next track", NextTrack),
                action("system/media/previous", "Previous track", PreviousTrack),
                action("system/media/mute", "Mute", Mute),
                action("system/media/volume-up", "Volume up", VolumeUp),
                action("system/media/volume-down", "Volume down", VolumeDown),
            ],
        ),
        group(
            "system/power",
            "Power",
            Some("power"),
            vec![
                action("system/power/lock", "Lock", Lock),
                action("system/power/sleep", "Sleep", Sleep),
                action("system/power/restart", "Restart", Restart),
                action("system/power/shutdown", "Shut down", Shutdown),
            ],
        ),
        action("system/screenshot", "Screenshot", Screenshot),
        action("system/show-desktop", "Show desktop", ShowDesktop),
        action("system/task-manager", "Task manager", TaskManager),
        action("system/empty-trash", "Empty trash", EmptyTrash),
        action("system/dark-mode", "Dark mode", ToggleDarkMode),
    ]
}

fn files() -> Vec<Item> {
    [
        ("files/home", "Home", "home", "~"),
        ("files/documents", "Documents", "document", "~/Documents"),
        ("files/downloads", "Downloads", "download", "~/Downloads"),
    ]
    .into_iter()
    .map(|(id, label, icon, path)| item(id, label, Some(icon), ItemKind::Path { path: path.into() }))
    .collect()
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

    fn collect_ids<'a>(item: &'a Item, ids: &mut Vec<&'a str>) {
        ids.push(&item.id);
        if let ItemKind::Group { children } = &item.kind {
            for child in children {
                collect_ids(child, ids);
            }
        }
    }

    #[test]
    fn root_is_a_group_of_six_categories() {
        let tree = default_tree();
        let ItemKind::Group { children } = &tree.kind else {
            panic!("root must be a group");
        };
        let labels: Vec<&str> = children.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["Passwords", "Websites", "Apps", "Snippets", "System", "Files"]);
        assert!(children.iter().all(Item::is_group));
    }

    #[test]
    fn ids_are_unique() {
        let tree = default_tree();
        let mut ids = Vec::new();
        collect_ids(&tree, &mut ids);
        let unique: HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len());
    }

    #[test]
    fn nests_three_levels_deep() {
        let tree = default_tree();
        let lock = tree.find("system/power/lock").expect("lock action exists");
        assert_eq!(lock.kind, ItemKind::System { action: SystemAction::Lock });
    }
}
