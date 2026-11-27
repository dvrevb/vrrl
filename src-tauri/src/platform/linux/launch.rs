//! Opening websites, files, apps and scripts on Linux.

use std::path::Path;
use std::process::Command;

use anyhow::bail;

use super::{icons, xdg};
use crate::platform::unix::{kept_open, run_hidden_script, shell_argv, spawn_detached};
use crate::platform::{AppLaunch, DefaultApp, Icon, InstalledApp, Launcher, ScriptRun};

/// Terminals and how each takes the command to run, after `$TERMINAL`.
const TERMINALS: &[(&str, &str)] = &[
    ("x-terminal-emulator", "-e"),
    ("gnome-terminal", "--"),
    ("konsole", "-e"),
    ("xfce4-terminal", "-x"),
    ("xterm", "-e"),
];

pub struct LinuxLauncher;

impl Launcher for LinuxLauncher {
    fn open_url(&self, url: &str, browser: Option<&str>) -> anyhow::Result<()> {
        match browser {
            None => spawn_detached(Command::new("xdg-open").arg(url)),
            Some(browser) if browser.ends_with(".desktop") => start_entry(browser, &[url.to_owned()], None),
            Some(browser) => spawn_detached(Command::new(browser).arg(url)),
        }
    }

    fn open_path(&self, path: &str) -> anyhow::Result<()> {
        spawn_detached(Command::new("xdg-open").arg(path))
    }

    fn launch_app(&self, app: &AppLaunch) -> anyhow::Result<()> {
        if app.path.ends_with(".desktop") {
            return start_entry(app.path, app.args, app.cwd);
        }
        let mut command = Command::new(app.path);
        command.args(app.args);
        if let Some(cwd) = app.cwd {
            command.current_dir(cwd);
        }
        spawn_detached(&mut command)
    }

    fn run_script(&self, script: &ScriptRun) -> anyhow::Result<()> {
        let mut argv = shell_argv(script.shell, script.source)?;
        if script.show_window {
            argv = in_terminal(&kept_open(&argv))?;
        }
        let mut command = Command::new(&argv[0]);
        command.args(&argv[1..]);
        if let Some(cwd) = script.cwd {
            command.current_dir(cwd);
        }
        if script.show_window {
            spawn_detached(&mut command)
        } else {
            run_hidden_script(&mut command)
        }
    }

    fn installed_apps(&self) -> anyhow::Result<Vec<InstalledApp>> {
        Ok(xdg::installed_apps())
    }

    fn icon(&self, path: &str) -> anyhow::Result<Option<Icon>> {
        Ok(icons::icon(path))
    }

    fn default_apps(&self) -> Vec<DefaultApp> {
        xdg::default_apps()
    }
}

/// Start the app a `.desktop` file (or desktop id) describes.
fn start_entry(path_or_id: &str, targets: &[String], cwd: Option<&str>) -> anyhow::Result<()> {
    let Some(file) = xdg::find_entry(path_or_id) else {
        bail!("There's no app {path_or_id}.");
    };
    let entry = xdg::read_entry(&file)?;
    let mut argv = entry.command(&file.to_string_lossy(), targets)?;
    if entry.terminal() {
        argv = in_terminal(&argv)?;
    }
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]);
    if let Some(dir) = cwd.or(entry.path()).map(Path::new).filter(|d| d.is_dir()) {
        command.current_dir(dir);
    }
    spawn_detached(&mut command)
}

/// `argv` run in a terminal window: `$TERMINAL`, else the first installed of
/// the usual ones.
fn in_terminal(argv: &[String]) -> anyhow::Result<Vec<String>> {
    let chosen = std::env::var("TERMINAL")
        .ok()
        .filter(|t| !t.trim().is_empty())
        .map(|t| (t, "-e"))
        .or_else(|| {
            TERMINALS.iter().find_map(|&(name, flag)| {
                xdg::find_program(&[name]).map(|p| (p.to_string_lossy().into_owned(), flag))
            })
        });
    let Some((terminal, flag)) = chosen else {
        bail!("No terminal app was found. Set TERMINAL to the one you use.");
    };
    Ok(terminal_command(&terminal, flag, argv))
}

fn terminal_command(terminal: &str, flag: &str, argv: &[String]) -> Vec<String> {
    let mut command = vec![terminal.to_owned(), flag.to_owned()];
    command.extend(argv.iter().cloned());
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_gets_the_command_after_its_flag() {
        let argv = vec!["bash".to_owned(), "/s/x.sh".to_owned()];
        assert_eq!(
            terminal_command("/usr/bin/gnome-terminal", "--", &argv),
            ["/usr/bin/gnome-terminal", "--", "bash", "/s/x.sh"]
        );
    }
}
