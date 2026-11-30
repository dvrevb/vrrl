//! Helpers shared by Linux and macOS: starting programs and shell scripts,
//! and fetching from websites.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use anyhow::{Context, bail};

use crate::core::model::Shell;
use crate::platform::script_failure::script_failure;
use crate::platform::{ScriptSource, Web};

/// Start `command` without waiting for it, in a process group of its own so
/// it outlives vrrl. A thread waits for it to exit, so it doesn't linger as
/// a zombie.
pub fn spawn_detached(command: &mut Command) -> anyhow::Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| format!("{program} didn't start"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Run `command` to its end; its error output becomes the error.
pub fn run_to_end(command: &mut Command) -> anyhow::Result<String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = command
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("{program} didn't start"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        if message.is_empty() {
            bail!("{program} failed ({})", output.status);
        }
        bail!("{message}");
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Run a hidden script to its end, in a process group of its own. If it
/// fails, the first line of its error output is the error.
pub fn run_hidden_script(command: &mut Command) -> anyhow::Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0)
        .output()
        .with_context(|| format!("{program} didn't start"))?;
    if !output.status.success() {
        bail!(script_failure(&output.stderr, output.status.code()));
    }
    Ok(())
}

/// The program and arguments that run a script in `shell`.
pub fn shell_argv(shell: Shell, source: ScriptSource) -> anyhow::Result<Vec<String>> {
    let argv: Vec<&str> = match (shell, source) {
        (Shell::Sh | Shell::Bash | Shell::Zsh, ScriptSource::Command(text)) => vec![shell.name(), "-c", text],
        (Shell::Sh | Shell::Bash | Shell::Zsh, ScriptSource::File(file)) => vec![shell.name(), file],
        (Shell::Pwsh, ScriptSource::Command(text)) => vec!["pwsh", "-NoLogo", "-NoProfile", "-Command", text],
        (Shell::Pwsh, ScriptSource::File(file)) => vec!["pwsh", "-NoLogo", "-NoProfile", "-File", file],
        (Shell::Powershell | Shell::Cmd, _) => bail!("{} runs only on Windows.", shell.name()),
    };
    Ok(argv.into_iter().map(str::to_owned).collect())
}

/// `argv` wrapped so that, run in a terminal, the window stays open until
/// the user presses Enter. The arguments pass through as they are, never
/// re-parsed by a shell.
pub fn kept_open(argv: &[String]) -> Vec<String> {
    let mut wrapped: Vec<String> = [
        "sh",
        "-c",
        "\"$@\"; printf '\\n%s' 'Finished. Press Enter to close.'; read _",
        "sh",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    wrapped.extend(argv.iter().cloned());
    wrapped
}

/// Fetching from websites with curl, which macOS ships and most Linux
/// desktops have.
pub struct CurlWeb;

impl Web for CurlWeb {
    fn get(&self, url: &str, limit: usize) -> anyhow::Result<Option<Vec<u8>>> {
        let output = Command::new("curl")
            .args(curl_args(url, limit))
            .stdin(Stdio::null())
            .output()
            .context("curl didn't start")?;
        match output.status.code() {
            Some(0) if output.stdout.len() <= limit => Ok(Some(output.stdout)),
            // Larger than the limit (0, 63), an error from the server (22),
            // too many redirects (47).
            Some(0 | 22 | 47 | 63) => Ok(None),
            _ => {
                let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
                if message.is_empty() {
                    bail!("curl failed ({})", output.status);
                }
                bail!("{message}");
            }
        }
    }
}

/// curl's arguments for fetching `url`: the user's `.curlrc` is left out
/// (`--disable` works only first), and only http and https are followed.
fn curl_args(url: &str, limit: usize) -> Vec<String> {
    let limit = limit.to_string();
    [
        "--disable",
        "--silent",
        "--show-error",
        "--fail",
        "--location",
        "--max-redirs",
        "5",
        "--max-time",
        "10",
        "--max-filesize",
        &limit,
        "--proto",
        "=http,https",
        "--proto-redir",
        "=http,https",
        "--user-agent",
        "vrrl",
        "--url",
        url,
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

/// `text` quoted for a POSIX shell.
#[cfg_attr(target_os = "linux", allow(dead_code, reason = "only macOS builds shell lines"))]
pub fn sh_quote(text: &str) -> String {
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:@%+,".contains(c)) {
        return text.to_owned();
    }
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix_shells_take_a_command_after_dash_c() {
        assert_eq!(
            shell_argv(Shell::Bash, ScriptSource::Command("echo hi")).expect("runs"),
            ["bash", "-c", "echo hi"]
        );
        assert_eq!(shell_argv(Shell::Zsh, ScriptSource::File("/s/x.sh")).expect("runs"), ["zsh", "/s/x.sh"]);
    }

    #[test]
    fn pwsh_runs_without_a_profile() {
        assert_eq!(
            shell_argv(Shell::Pwsh, ScriptSource::File("/s/x.ps1")).expect("runs"),
            ["pwsh", "-NoLogo", "-NoProfile", "-File", "/s/x.ps1"]
        );
    }

    #[test]
    fn windows_shells_are_refused() {
        assert!(shell_argv(Shell::Cmd, ScriptSource::Command("dir")).is_err());
    }

    #[test]
    fn kept_open_passes_arguments_through() {
        let argv = vec!["bash".to_owned(), "-c".to_owned(), "echo 'a b'".to_owned()];
        let wrapped = kept_open(&argv);
        assert_eq!(&wrapped[..2], ["sh", "-c"]);
        assert_eq!(&wrapped[3..], ["sh", "bash", "-c", "echo 'a b'"]);
    }

    #[test]
    fn curl_skips_the_users_curlrc_and_stays_on_the_web() {
        let args = curl_args("https://github.com/favicon.ico", 262_144);
        assert_eq!(args[0], "--disable");
        let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].as_str());
        assert_eq!(after("--max-filesize"), Some("262144"));
        assert_eq!(after("--proto"), Some("=http,https"));
        assert_eq!(after("--proto-redir"), Some("=http,https"));
        assert_eq!(after("--max-time"), Some("10"));
        assert_eq!(&args[args.len() - 2..], ["--url", "https://github.com/favicon.ico"]);
    }

    #[test]
    fn quotes_for_a_posix_shell() {
        assert_eq!(sh_quote("/usr/bin/ls"), "/usr/bin/ls");
        assert_eq!(sh_quote("a b"), "'a b'");
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
        assert_eq!(sh_quote(""), "''");
    }
}
