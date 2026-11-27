//! Where Linux desktops keep apps: XDG data folders, `.desktop` ids and the
//! programs on `PATH`.

use std::collections::HashSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::Context;

use super::desktop_entry::DesktopEntry;
use crate::platform::unix::run_to_end;
use crate::platform::{DefaultApp, InstalledApp};

/// Terminals as `.desktop` ids, the most likely default first.
const TERMINALS: &[&str] = &[
    "org.gnome.Ptyxis.desktop",
    "org.gnome.Console.desktop",
    "org.gnome.Terminal.desktop",
    "org.kde.konsole.desktop",
    "xfce4-terminal.desktop",
    "xterm.desktop",
];

/// The data folders, most important first: `$XDG_DATA_HOME`, then
/// `$XDG_DATA_DIRS`, then Flatpak's and Snap's exports if missing.
pub fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    data_dirs_from(
        std::env::var("XDG_DATA_HOME").ok().as_deref(),
        std::env::var("XDG_DATA_DIRS").ok().as_deref(),
        home.as_deref(),
    )
}

fn data_dirs_from(data_home: Option<&str>, data_dirs: Option<&str>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match data_home.filter(|d| !d.is_empty()) {
        Some(d) => dirs.push(PathBuf::from(d)),
        None => dirs.extend(home.map(|h| h.join(".local/share"))),
    }
    let system = data_dirs.filter(|d| !d.is_empty()).unwrap_or("/usr/local/share:/usr/share");
    dirs.extend(system.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    dirs.extend(home.map(|h| h.join(".local/share/flatpak/exports/share")));
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share"));
    dirs.push(PathBuf::from("/var/lib/snapd/desktop"));
    let mut seen = HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

/// The desktops in use, from `XDG_CURRENT_DESKTOP` (`ubuntu:GNOME`).
pub fn current_desktops() -> Vec<String> {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .filter(|d| !d.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn locale() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
}

/// A `.desktop` file from a path, or from a desktop id (`firefox.desktop`)
/// looked up in the data folders.
pub fn find_entry(path_or_id: &str) -> Option<PathBuf> {
    let path = Path::new(path_or_id);
    if path.is_absolute() {
        return path.is_file().then(|| path.to_path_buf());
    }
    // Ids map to subfolders: `kde-konsole.desktop` may be `kde/konsole.desktop`.
    let nested = path_or_id.replacen('-', "/", 1);
    data_dirs().into_iter().map(|d| d.join("applications")).find_map(|apps| {
        [apps.join(path_or_id), apps.join(&nested)].into_iter().find(|p| p.is_file())
    })
}

pub fn read_entry(path: &Path) -> anyhow::Result<DesktopEntry> {
    let text = std::fs::read_to_string(path).with_context(|| format!("Couldn't read {}", path.display()))?;
    Ok(DesktopEntry::parse(&text))
}

/// The first of `names` that's an executable on `PATH`.
pub fn find_program(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    names.iter().find_map(|name| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(name))
            .find(|candidate| is_executable(candidate))
    })
}

fn is_executable(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The apps menus list, by name. Each opens through its `.desktop` file.
pub fn installed_apps() -> Vec<InstalledApp> {
    let desktops = current_desktops();
    let desktops: Vec<&str> = desktops.iter().map(String::as_str).collect();
    let locale = locale();
    let mut seen_ids = HashSet::new();
    let mut apps = Vec::new();
    for apps_dir in data_dirs().into_iter().map(|d| d.join("applications")) {
        for (id, path) in desktop_files(&apps_dir) {
            // The first file with an id wins, even a hidden one: that's how
            // users hide a system app.
            if !seen_ids.insert(id) {
                continue;
            }
            let Ok(entry) = read_entry(&path) else { continue };
            if !entry.listed(&desktops) {
                continue;
            }
            if let Some(name) = entry.name(locale.as_deref()) {
                apps.push(InstalledApp {
                    name: name.to_owned(),
                    path: path.to_string_lossy().into_owned(),
                });
            }
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// Every `.desktop` file under `dir`, with its desktop id.
fn desktop_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "desktop")
                && let Ok(relative) = path.strip_prefix(dir)
            {
                found.push((relative.to_string_lossy().replace('/', "-"), path));
            }
        }
    }
    found
}

/// The default file manager and text editor (`xdg-mime`), and a terminal.
pub fn default_apps() -> Vec<DefaultApp> {
    let mut apps = Vec::new();
    let mut add = |slug: &'static str, fallback: &str, id: Option<String>| {
        let Some(path) = id.as_deref().and_then(find_entry) else { return };
        let name = read_entry(&path).ok().and_then(|e| e.name(locale().as_deref()).map(str::to_owned));
        apps.push(DefaultApp {
            slug,
            label: name.unwrap_or_else(|| fallback.to_owned()),
            path: path.to_string_lossy().into_owned(),
        });
    };
    add("files", "Files", mime_default("inode/directory"));
    add("editor", "Text editor", mime_default("text/plain"));
    add(
        "terminal",
        "Terminal",
        TERMINALS.iter().find(|id| find_entry(id).is_some()).map(|id| (*id).to_owned()),
    );
    apps
}

fn mime_default(mime: &str) -> Option<String> {
    run_to_end(Command::new("xdg-mime").args(["query", "default", mime]))
        .ok()
        .filter(|id| id.ends_with(".desktop"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dirs_default_per_spec() {
        let dirs = data_dirs_from(None, None, Some(Path::new("/home/ada")));
        assert_eq!(dirs[..3], [
            PathBuf::from("/home/ada/.local/share"),
            PathBuf::from("/usr/local/share"),
            PathBuf::from("/usr/share"),
        ]);
    }

    #[test]
    fn data_dirs_follow_the_environment_without_repeats() {
        let dirs = data_dirs_from(
            Some("/data/home"),
            Some("/var/lib/flatpak/exports/share:/usr/share"),
            Some(Path::new("/home/ada")),
        );
        assert_eq!(dirs, [
            PathBuf::from("/data/home"),
            PathBuf::from("/var/lib/flatpak/exports/share"),
            PathBuf::from("/usr/share"),
            PathBuf::from("/home/ada/.local/share/flatpak/exports/share"),
            PathBuf::from("/var/lib/snapd/desktop"),
        ]);
    }
}
