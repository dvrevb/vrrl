//! Opening websites, files, apps and scripts on Windows.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use ::windows::Win32::System::Threading::CREATE_NO_WINDOW;
use anyhow::{Context, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::shell::{expand_env, join_args, open};
use super::{apps, icons};
use crate::core::model::Shell;
use crate::platform::script_failure::script_failure;
use crate::platform::{AppLaunch, DefaultApp, Icon, InstalledApp, Launcher, ScriptRun, ScriptSource};

pub struct WindowsLauncher;

impl Launcher for WindowsLauncher {
    fn open_url(&self, url: &str, browser: Option<&str>) -> anyhow::Result<()> {
        match browser {
            None => open(url, None, None),
            Some(browser) => open(browser, Some(&join_args(&[url])), None),
        }
    }

    fn open_path(&self, path: &str) -> anyhow::Result<()> {
        open(path, None, None)
    }

    fn launch_app(&self, app: &AppLaunch) -> anyhow::Result<()> {
        let params = (!app.args.is_empty()).then(|| join_args(app.args));
        let cwd = app.cwd.map(str::to_owned).or_else(|| program_folder(app.path));
        open(app.path, params.as_deref(), cwd.as_deref())
    }

    fn run_script(&self, script: &ScriptRun) -> anyhow::Result<()> {
        let (program, params) = command_line(script)?;
        let cwd = script.cwd.map(|c| c.to_string_lossy().into_owned());
        if script.show_window {
            // Started like a double-click, a console program gets a console
            // window of its own.
            return open(program, Some(&params), cwd.as_deref());
        }
        let mut command = Command::new(program);
        command
            .raw_arg(&params)
            .creation_flags(CREATE_NO_WINDOW.0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        if let Some(cwd) = &cwd {
            command.current_dir(cwd);
        }
        let output = command.output().with_context(|| format!("{program} didn't start"))?;
        if !output.status.success() {
            bail!(script_failure(&output.stderr, output.status.code()));
        }
        Ok(())
    }

    fn installed_apps(&self) -> anyhow::Result<Vec<InstalledApp>> {
        apps::installed()
    }

    fn icon(&self, path: &str) -> anyhow::Result<Option<Icon>> {
        icons::icon(path)
    }

    fn default_apps(&self) -> Vec<DefaultApp> {
        apps::defaults()
    }
}

/// An `.exe` given by its full path starts in its own folder, as a
/// shortcut to it would. Anything else starts where Windows decides.
fn program_folder(path: &str) -> Option<String> {
    let path = expand_env(path);
    let path = Path::new(&path);
    let is_exe = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    (is_exe && path.is_absolute())
        .then(|| path.parent())
        .flatten()
        .map(|p| p.to_string_lossy().into_owned())
}

/// The program and the rest of the command line that run `script`.
fn command_line(script: &ScriptRun) -> anyhow::Result<(&'static str, String)> {
    match script.shell {
        Shell::Powershell | Shell::Pwsh => {
            let program = if script.shell == Shell::Powershell { "powershell.exe" } else { "pwsh.exe" };
            // The user's execution policy applies: a script file it blocks
            // doesn't run.
            let mut args = vec!["-NoLogo", "-NoProfile"];
            if script.show_window {
                args.push("-NoExit");
            }
            let encoded;
            match script.source {
                // Encoded, the command reaches PowerShell exactly as written,
                // whatever quotes it holds.
                ScriptSource::Command(text) => {
                    encoded = encode_command(text);
                    args.extend(["-EncodedCommand", &encoded]);
                }
                ScriptSource::File(file) => args.extend(["-File", file]),
            }
            Ok((program, join_args(&args)))
        }
        Shell::Cmd => {
            // With /s, cmd drops only the outermost quotes and runs the rest
            // as written.
            let keep = if script.show_window { "/k" } else { "/c" };
            let what = match script.source {
                ScriptSource::Command(text) => format!("\"{text}\""),
                ScriptSource::File(file) => format!("\"\"{file}\"\""),
            };
            Ok(("cmd.exe", format!("/d /s {keep} {what}")))
        }
        other => bail!("{} doesn't run on Windows.", other.name()),
    }
}

/// What PowerShell's `-EncodedCommand` takes: base64 of the UTF-16LE text.
fn encode_command(text: &str) -> String {
    let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(shell: Shell, source: ScriptSource, show_window: bool) -> ScriptRun {
        ScriptRun {
            shell,
            source,
            show_window,
            cwd: None,
        }
    }

    #[test]
    fn encodes_powershell_commands_as_utf16_base64() {
        // PowerShell's own example: "dir" → "ZABpAHIA".
        assert_eq!(encode_command("dir"), "ZABpAHIA");
    }

    #[test]
    fn a_hidden_powershell_command_exits_when_done() {
        let (program, params) = command_line(&script(Shell::Powershell, ScriptSource::Command("dir"), false))
            .expect("runs on Windows");
        assert_eq!(program, "powershell.exe");
        assert_eq!(params, "-NoLogo -NoProfile -EncodedCommand ZABpAHIA");
    }

    #[test]
    fn a_shown_powershell_script_keeps_its_window() {
        let (program, params) =
            command_line(&script(Shell::Pwsh, ScriptSource::File("C:\\My Scripts\\a.ps1"), true))
                .expect("runs on Windows");
        assert_eq!(program, "pwsh.exe");
        assert_eq!(
            params,
            "-NoLogo -NoProfile -NoExit -File \"C:\\My Scripts\\a.ps1\""
        );
    }

    #[test]
    fn cmd_gets_the_command_as_written() {
        let (program, params) =
            command_line(&script(Shell::Cmd, ScriptSource::Command("echo \"a & b\" > out.txt"), false))
                .expect("runs on Windows");
        assert_eq!(program, "cmd.exe");
        assert_eq!(params, "/d /s /c \"echo \"a & b\" > out.txt\"");
    }

    #[test]
    fn a_shown_cmd_script_file_keeps_its_window() {
        let (_, params) = command_line(&script(Shell::Cmd, ScriptSource::File("C:\\a b\\x.bat"), true))
            .expect("runs on Windows");
        assert_eq!(params, "/d /s /k \"\"C:\\a b\\x.bat\"\"");
    }

    #[test]
    fn refuses_shells_windows_lacks() {
        assert!(command_line(&script(Shell::Zsh, ScriptSource::Command("ls"), false)).is_err());
    }

    #[test]
    fn a_full_exe_path_starts_in_its_folder() {
        assert_eq!(program_folder("C:\\Tools\\app.EXE").as_deref(), Some("C:\\Tools"));
        assert_eq!(program_folder("notepad.exe"), None);
        assert_eq!(program_folder("C:\\Links\\app.lnk"), None);
        assert_eq!(program_folder("shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), None);
    }
}
