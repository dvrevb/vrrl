//! Opening websites, files, apps and scripts on macOS, through `open` and
//! Terminal. Written alongside Windows; first built in milestone 9.

use std::path::{Path, PathBuf};
use std::process::Command;

use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
use objc2_foundation::{NSDictionary, NSSize, NSString};

use crate::platform::unix::{run_hidden_script, run_to_end, sh_quote, shell_argv, spawn_detached};
use crate::platform::{AppLaunch, DefaultApp, Icon, InstalledApp, Launcher, ScriptRun};

/// Where apps live, as Finder's Applications and Utilities show them.
const APP_DIRS: &[&str] = &[
    "/Applications",
    "/Applications/Utilities",
    "/System/Applications",
    "/System/Applications/Utilities",
];
const ICON_POINTS: f64 = 96.0;

pub struct MacLauncher;

impl Launcher for MacLauncher {
    fn open_url(&self, url: &str, browser: Option<&str>) -> anyhow::Result<()> {
        let mut open = Command::new("open");
        if let Some(browser) = browser {
            open.args(["-a", browser]);
        }
        run_to_end(open.arg(url)).map(drop)
    }

    fn open_path(&self, path: &str) -> anyhow::Result<()> {
        run_to_end(Command::new("open").arg(path)).map(drop)
    }

    fn launch_app(&self, app: &AppLaunch) -> anyhow::Result<()> {
        if is_bundle(app.path) {
            let mut open = Command::new("open");
            open.args(["-a", app.path]);
            if !app.args.is_empty() {
                open.arg("--args").args(app.args);
            }
            return run_to_end(&mut open).map(drop);
        }
        let mut command = Command::new(app.path);
        command.args(app.args);
        if let Some(cwd) = app.cwd {
            command.current_dir(cwd);
        }
        spawn_detached(&mut command)
    }

    fn run_script(&self, script: &ScriptRun) -> anyhow::Result<()> {
        let argv = shell_argv(script.shell, script.source)?;
        if !script.show_window {
            let mut command = Command::new(&argv[0]);
            command.args(&argv[1..]);
            if let Some(cwd) = script.cwd {
                command.current_dir(cwd);
            }
            return run_hidden_script(&mut command);
        }
        // Terminal keeps the window open once the script ends.
        let mut line = String::new();
        if let Some(cwd) = script.cwd {
            line.push_str(&format!("cd {} && ", sh_quote(&cwd.to_string_lossy())));
        }
        line.push_str(&argv.iter().map(|a| sh_quote(a)).collect::<Vec<_>>().join(" "));
        let tell = format!(
            "tell application \"Terminal\"\nactivate\ndo script {}\nend tell",
            applescript_string(&line)
        );
        run_to_end(Command::new("osascript").arg("-e").arg(tell)).map(drop)
    }

    fn installed_apps(&self) -> anyhow::Result<Vec<InstalledApp>> {
        let home_apps = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"));
        let dirs = APP_DIRS.iter().map(PathBuf::from).chain(home_apps);
        let mut apps: Vec<InstalledApp> = dirs
            .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
            .map(|entry| entry.path())
            .filter(|path| is_bundle(&path.to_string_lossy()))
            .filter_map(|path| {
                Some(InstalledApp {
                    name: path.file_stem()?.to_string_lossy().into_owned(),
                    path: path.to_string_lossy().into_owned(),
                })
            })
            .collect();
        apps.sort_by_key(|a| a.name.to_lowercase());
        apps.dedup_by(|a, b| a.path == b.path);
        Ok(apps)
    }

    fn icon(&self, path: &str) -> anyhow::Result<Option<Icon>> {
        if !Path::new(path).exists() {
            return Ok(None);
        }
        let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
        image.setSize(NSSize::new(ICON_POINTS, ICON_POINTS));
        let Some(tiff) = image.TIFFRepresentation() else {
            return Ok(None);
        };
        let Some(bitmap) = NSBitmapImageRep::imageRepWithData(&tiff) else {
            return Ok(None);
        };
        // SAFETY: an empty properties dictionary is valid for PNG.
        let png = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) };
        Ok(png.map(|data| Icon {
            mime: "image/png",
            bytes: data.to_vec(),
        }))
    }

    fn default_apps(&self) -> Vec<DefaultApp> {
        [
            ("finder", "Finder", "/System/Library/CoreServices/Finder.app"),
            ("textedit", "TextEdit", "/System/Applications/TextEdit.app"),
            ("terminal", "Terminal", "/System/Applications/Utilities/Terminal.app"),
        ]
        .into_iter()
        .filter(|(_, _, path)| Path::new(path).exists())
        .map(|(slug, label, path)| DefaultApp {
            slug,
            label: label.to_owned(),
            path: path.to_owned(),
        })
        .collect()
    }
}

fn is_bundle(path: &str) -> bool {
    path.trim_end_matches('/').ends_with(".app")
}

/// `text` as an AppleScript string literal.
pub fn applescript_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_applescript_strings() {
        assert_eq!(applescript_string(r#"say "hi" \ bye"#), r#""say \"hi\" \\ bye""#);
    }

    #[test]
    fn recognises_app_bundles() {
        assert!(is_bundle("/Applications/Safari.app"));
        assert!(is_bundle("/Applications/Safari.app/"));
        assert!(!is_bundle("/usr/local/bin/code"));
    }
}
