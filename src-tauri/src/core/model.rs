//! The wheel's items. Mirrored by hand in `src/shared/types.ts`: keep the
//! two in sync (serde output is camelCase, with a `type` tag per item).

use serde::{Deserialize, Serialize};

// Each OS build constructs only its own variant, so the others look unused.
#[allow(dead_code, reason = "variants are constructed by other OS modules")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Windows,
    Macos,
    Linux,
}

impl Os {
    /// The system's name as people write it, for messages.
    pub fn name(self) -> &'static str {
        match self {
            Os::Windows => "Windows",
            Os::Macos => "macOS",
            Os::Linux => "Linux",
        }
    }
}

/// A mouse button that opens the wheel when held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    Middle,
    /// The side button browsers go back with (X1).
    Back,
    /// The side button browsers go forward with (X2).
    Forward,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub label: String,
    /// A built-in glyph name. Without one, the wheel picks a glyph by item
    /// kind or shows the label's first letter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The systems this item appears on. Empty means all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platforms: Vec<Os>,
    #[serde(flatten)]
    pub kind: ItemKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ItemKind {
    Group {
        children: Vec<Item>,
    },
    #[serde(rename_all = "camelCase")]
    Website {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        browser: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    App {
        path: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        args: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
    },
    /// A folder or a file.
    Path {
        path: String,
    },
    #[serde(rename_all = "camelCase")]
    Script {
        shell: Shell,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file: Option<String>,
        #[serde(default)]
        show_window: bool,
    },
    Snippet {
        text: String,
        mode: SnippetMode,
    },
    System {
        action: SystemAction,
    },
    #[serde(rename_all = "camelCase")]
    Password {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        username: Option<String>,
        secret_ref: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shell {
    Powershell,
    Pwsh,
    Cmd,
    Sh,
    Bash,
    Zsh,
}

impl Shell {
    /// The shell's command name, for messages.
    pub fn name(self) -> &'static str {
        match self {
            Shell::Powershell => "powershell",
            Shell::Pwsh => "pwsh",
            Shell::Cmd => "cmd",
            Shell::Sh => "sh",
            Shell::Bash => "bash",
            Shell::Zsh => "zsh",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SnippetMode {
    Paste,
    Copy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SystemAction {
    Lock,
    Sleep,
    Restart,
    Shutdown,
    PlayPause,
    NextTrack,
    PreviousTrack,
    Mute,
    VolumeUp,
    VolumeDown,
    Screenshot,
    ShowDesktop,
    TaskManager,
    EmptyTrash,
    ToggleDarkMode,
}

impl SystemAction {
    pub const ALL: [SystemAction; 15] = [
        Self::Lock,
        Self::Sleep,
        Self::Restart,
        Self::Shutdown,
        Self::PlayPause,
        Self::NextTrack,
        Self::PreviousTrack,
        Self::Mute,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Screenshot,
        Self::ShowDesktop,
        Self::TaskManager,
        Self::EmptyTrash,
        Self::ToggleDarkMode,
    ];
}

impl Item {
    /// Find the item with `id` in this item and its descendants.
    pub fn find(&self, id: &str) -> Option<&Item> {
        if self.id == id {
            return Some(self);
        }
        match &self.kind {
            ItemKind::Group { children } => children.iter().find_map(|c| c.find(id)),
            _ => None,
        }
    }

    pub fn is_group(&self) -> bool {
        matches!(self.kind, ItemKind::Group { .. })
    }

    /// Whether this item appears on `os`. An empty `platforms` list means
    /// every system.
    pub fn shows_on(&self, os: Os) -> bool {
        self.platforms.is_empty() || self.platforms.contains(&os)
    }

    /// A copy without the items meant for other systems. A group left out
    /// takes its contents with it.
    pub fn for_os(&self, os: Os) -> Item {
        let kind = match &self.kind {
            ItemKind::Group { children } => ItemKind::Group {
                children: children.iter().filter(|c| c.shows_on(os)).map(|c| c.for_os(os)).collect(),
            },
            other => other.clone(),
        };
        Item {
            id: self.id.clone(),
            label: self.label.clone(),
            icon: self.icon.clone(),
            platforms: self.platforms.clone(),
            kind,
        }
    }

    /// Visit this item and every descendant, parents before children.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Item)) {
        visit(self);
        if let ItemKind::Group { children } = &self.kind {
            for child in children {
                child.walk(visit);
            }
        }
    }

    /// The item kind's `type` tag, for logs.
    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            ItemKind::Group { .. } => "group",
            ItemKind::Website { .. } => "website",
            ItemKind::App { .. } => "app",
            ItemKind::Path { .. } => "path",
            ItemKind::Script { .. } => "script",
            ItemKind::Snippet { .. } => "snippet",
            ItemKind::System { .. } => "system",
            ItemKind::Password { .. } => "password",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn leaf(id: &str) -> Item {
        Item {
            id: id.into(),
            label: id.into(),
            icon: None,
            platforms: Vec::new(),
            kind: ItemKind::Path { path: "~".into() },
        }
    }

    fn group(id: &str, children: Vec<Item>) -> Item {
        Item {
            id: id.into(),
            label: id.into(),
            icon: None,
            platforms: Vec::new(),
            kind: ItemKind::Group { children },
        }
    }

    #[test]
    fn find_searches_nested_groups() {
        let tree = group("root", vec![leaf("a"), group("g", vec![group("h", vec![leaf("deep")])])]);
        assert_eq!(tree.find("deep").map(|i| i.id.as_str()), Some("deep"));
        assert_eq!(tree.find("root").map(|i| i.id.as_str()), Some("root"));
        assert!(tree.find("missing").is_none());
    }

    #[test]
    fn serializes_with_a_type_tag_and_camel_case_fields() {
        let script = Item {
            id: "s".into(),
            label: "Backup".into(),
            icon: Some("terminal".into()),
            platforms: vec![Os::Windows],
            kind: ItemKind::Script {
                shell: Shell::Pwsh,
                command: Some("Get-Date".into()),
                file: None,
                show_window: true,
            },
        };
        assert_eq!(
            serde_json::to_value(&script).expect("serializes"),
            json!({
                "id": "s",
                "label": "Backup",
                "icon": "terminal",
                "platforms": ["windows"],
                "type": "script",
                "shell": "pwsh",
                "command": "Get-Date",
                "showWindow": true
            })
        );
    }

    #[test]
    fn omits_empty_optional_fields() {
        let password = Item {
            id: "p".into(),
            label: "Bank".into(),
            icon: None,
            platforms: Vec::new(),
            kind: ItemKind::Password {
                username: None,
                secret_ref: "r1".into(),
            },
        };
        assert_eq!(
            serde_json::to_value(&password).expect("serializes"),
            json!({ "id": "p", "label": "Bank", "type": "password", "secretRef": "r1" })
        );
    }

    #[test]
    fn round_trips_through_json() {
        let tree = group(
            "root",
            vec![Item {
                id: "m".into(),
                label: "Mute".into(),
                icon: None,
                platforms: vec![Os::Linux, Os::Macos],
                kind: ItemKind::System {
                    action: SystemAction::Mute,
                },
            }],
        );
        let json = serde_json::to_string(&tree).expect("serializes");
        let back: Item = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(back, tree);
    }

    fn on(mut item: Item, platforms: &[Os]) -> Item {
        item.platforms = platforms.to_vec();
        item
    }

    fn ids(item: &Item) -> Vec<&str> {
        let mut ids = Vec::new();
        item.walk(&mut |i| ids.push(i.id.as_str()));
        ids
    }

    #[test]
    fn an_item_without_platforms_shows_everywhere() {
        let item = leaf("a");
        assert!(item.shows_on(Os::Windows) && item.shows_on(Os::Macos) && item.shows_on(Os::Linux));
    }

    #[test]
    fn an_item_with_platforms_shows_only_there() {
        let item = on(leaf("a"), &[Os::Macos, Os::Linux]);
        assert!(!item.shows_on(Os::Windows));
        assert!(item.shows_on(Os::Linux));
    }

    #[test]
    fn for_os_drops_other_systems_items_and_their_contents() {
        let tree = group(
            "root",
            vec![
                leaf("everywhere"),
                on(leaf("mac-only"), &[Os::Macos]),
                group("g", vec![on(leaf("win-only"), &[Os::Windows]), leaf("in-g")]),
                on(group("linux-group", vec![leaf("inside-linux-group")]), &[Os::Linux]),
            ],
        );
        assert_eq!(ids(&tree.for_os(Os::Windows)), ["root", "everywhere", "g", "win-only", "in-g"]);
        assert_eq!(
            ids(&tree.for_os(Os::Linux)),
            ["root", "everywhere", "g", "in-g", "linux-group", "inside-linux-group"]
        );
    }

    #[test]
    fn walk_visits_parents_before_children() {
        let tree = group("root", vec![group("g", vec![leaf("a")]), leaf("b")]);
        assert_eq!(ids(&tree), ["root", "g", "a", "b"]);
    }

    #[test]
    fn rejects_an_unknown_item_type() {
        let result = serde_json::from_value::<Item>(json!({ "id": "x", "label": "X", "type": "rocket" }));
        assert!(result.is_err());
    }
}
