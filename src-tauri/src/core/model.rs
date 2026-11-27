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

    #[test]
    fn rejects_an_unknown_item_type() {
        let result = serde_json::from_value::<Item>(json!({ "id": "x", "label": "X", "type": "rocket" }));
        assert!(result.is_err());
    }
}
