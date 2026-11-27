//! What a hidden script that failed tells the user: the first line of its
//! error output, which nobody else sees. Shared by every OS; no OS checks.

/// Notifications cut long text anyway; this keeps a message to a few lines.
const MAX_CHARS: usize = 300;

/// The message for a script that ended with exit code `code` (`None` when a
/// signal stopped it) after writing `stderr`.
pub fn script_failure(stderr: &[u8], code: Option<i32>) -> String {
    let text = strip_ansi(&String::from_utf8_lossy(stderr));
    // Windows PowerShell writes its errors as serialized objects when its
    // output goes to another program.
    let text = if text.contains("#< CLIXML") { clixml_errors(&text) } else { text };
    match text.lines().map(str::trim).find(|line| !line.is_empty()) {
        Some(line) if line.chars().count() > MAX_CHARS => {
            format!("{}…", line.chars().take(MAX_CHARS).collect::<String>())
        }
        Some(line) => line.to_owned(),
        None => match code {
            Some(code) => format!("It stopped with exit code {code}."),
            None => "It was stopped before it finished.".to_owned(),
        },
    }
}

/// Colour codes (`ESC [ … m`) some shells add to errors.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The text of the `<S S="Error">…</S>` records in PowerShell's CLIXML.
fn clixml_errors(text: &str) -> String {
    const OPEN: &str = "<S S=\"Error\">";
    let mut errors = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        let Some(end) = after.find("</S>") else { break };
        errors.push_str(&decode_xml(&after[..end]));
        rest = &after[end..];
    }
    errors
}

/// XML entities, and the `_x000D_`-style escapes CLIXML uses for control characters.
fn decode_xml(text: &str) -> String {
    text.replace("_x000D_", "")
        .replace("_x000A_", "\n")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_first_line_of_the_error_output() {
        let stderr = b"\r\nFile C:\\s\\a.ps1 cannot be loaded because running scripts is disabled on this system.\r\nAt line:1 char:1\r\n";
        assert_eq!(
            script_failure(stderr, Some(1)),
            "File C:\\s\\a.ps1 cannot be loaded because running scripts is disabled on this system."
        );
    }

    #[test]
    fn reads_errors_powershell_wrote_as_clixml() {
        let stderr = br#"#< CLIXML
<Objs Version="1.1.0.1" xmlns="http://schemas.microsoft.com/powershell/2004/04"><Obj S="progress" RefId="0"><TN RefId="0"><T>System.Management.Automation.PSCustomObject</T></TN></Obj><S S="Error">Get-Thing : The term 'Get-Thing' is not recognized &amp; so on._x000D__x000A_</S><S S="Error">At line:1 char:1_x000D__x000A_</S></Objs>"#;
        assert_eq!(
            script_failure(stderr, Some(1)),
            "Get-Thing : The term 'Get-Thing' is not recognized & so on."
        );
    }

    #[test]
    fn drops_colour_codes() {
        assert_eq!(script_failure(b"\x1b[31;1mError: boom\x1b[0m\n", Some(1)), "Error: boom");
    }

    #[test]
    fn falls_back_to_the_exit_code() {
        assert_eq!(script_failure(b"  \n", Some(3)), "It stopped with exit code 3.");
        assert_eq!(script_failure(b"", None), "It was stopped before it finished.");
    }

    #[test]
    fn shortens_a_very_long_line() {
        let message = script_failure("x".repeat(400).as_bytes(), Some(1));
        assert_eq!(message.chars().count(), MAX_CHARS + 1);
        assert!(message.ends_with('…'));
    }
}
