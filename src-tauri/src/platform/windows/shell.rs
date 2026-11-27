//! Opening things the way Explorer does, and Windows command lines.

use ::windows::Win32::Foundation::ERROR_NO_ASSOCIATION;
use ::windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use ::windows::Win32::UI::Shell::{
    SEE_MASK_DOENVSUBST, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use ::windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use ::windows::core::{HRESULT, HSTRING, PCWSTR, w};

use super::com::Com;

/// Open `file` (a path, a program, a URL, `shell:…`) with its default verb,
/// passing `params` and starting in `dir`. Environment variables such as
/// `%SystemRoot%` are expanded. A file type with no app asks which app to
/// use, as Explorer does.
pub fn open(file: &str, params: Option<&str>, dir: Option<&str>) -> anyhow::Result<()> {
    let _com = Com::init();
    // vrrl had the last click, so it may hand the foreground to what it starts.
    // SAFETY: no preconditions; failing only means the app may open behind.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    match execute(file, params, dir, PCWSTR::null()) {
        Err(e) if e.code() == HRESULT::from_win32(ERROR_NO_ASSOCIATION.0) => {
            execute(file, params, dir, w!("openas")).map_err(os_error)
        }
        result => result.map_err(os_error),
    }
}

fn execute(file: &str, params: Option<&str>, dir: Option<&str>, verb: PCWSTR) -> ::windows::core::Result<()> {
    let file = HSTRING::from(file);
    let params = params.map(HSTRING::from);
    let dir = dir.map(HSTRING::from);
    let ptr = |s: &Option<HSTRING>| s.as_ref().map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr()));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Errors come back to vrrl, which shows them as a notification.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI | SEE_MASK_DOENVSUBST,
        lpVerb: verb,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: ptr(&params),
        lpDirectory: ptr(&dir),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: every string outlives the call; COM is initialized above.
    unsafe { ShellExecuteExW(&mut info) }
}

/// `%Name%` variables expanded, as Explorer would.
pub fn expand_env(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let source = HSTRING::from(text);
    // SAFETY: the first call only measures; the second writes into a buffer
    // of the size it asked for.
    unsafe {
        let needed = ExpandEnvironmentStringsW(&source, None);
        if needed == 0 {
            return text.to_owned();
        }
        let mut buffer = vec![0u16; needed as usize];
        let written = ExpandEnvironmentStringsW(&source, Some(&mut buffer));
        if written == 0 || written > needed {
            return text.to_owned();
        }
        String::from_utf16_lossy(&buffer[..written as usize - 1])
    }
}

/// One command line from separate arguments, quoted so that Windows
/// programs split it back into the same arguments.
pub fn join_args<S: AsRef<str>>(args: &[S]) -> String {
    args.iter().map(|a| quote(a.as_ref())).collect::<Vec<_>>().join(" ")
}

fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '"']) {
        return arg.to_owned();
    }
    let mut quoted = String::from('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                // Backslashes before a quote are escaped, and so is the quote.
                quoted.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                quoted.extend(std::iter::repeat_n('\\', backslashes));
                quoted.push(c);
                backslashes = 0;
            }
        }
    }
    // Backslashes before the closing quote are escaped too.
    quoted.extend(std::iter::repeat_n('\\', backslashes * 2));
    quoted.push('"');
    quoted
}

/// A Windows error as the user should read it: its message, without the code.
pub fn os_error(error: ::windows::core::Error) -> anyhow::Error {
    let message = error.message();
    let message = message.trim();
    if message.is_empty() {
        anyhow::anyhow!("{error}")
    } else {
        anyhow::anyhow!("{message}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_arguments_stay_as_they_are() {
        assert_eq!(join_args(&["--new-window", "C:\\x.txt"]), "--new-window C:\\x.txt");
    }

    #[test]
    fn arguments_with_spaces_or_nothing_are_quoted() {
        assert_eq!(join_args(&["a b", ""]), "\"a b\" \"\"");
    }

    #[test]
    fn quotes_inside_are_escaped() {
        assert_eq!(join_args(&["say \"hi\""]), r#""say \"hi\"""#);
        assert_eq!(join_args(&[r#"a\"b"#]), r#""a\\\"b""#);
    }

    #[test]
    fn a_trailing_backslash_doesnt_eat_the_closing_quote() {
        assert_eq!(join_args(&["C:\\My Files\\"]), r#""C:\My Files\\""#);
        assert_eq!(join_args(&["C:\\dir\\"]), "C:\\dir\\");
    }

    #[test]
    fn expands_environment_variables() {
        let windows = expand_env("%SystemRoot%\\notepad.exe");
        assert!(!windows.contains('%'), "{windows}");
        assert!(windows.to_ascii_lowercase().ends_with("\\notepad.exe"), "{windows}");
        assert_eq!(expand_env("C:\\plain"), "C:\\plain");
    }
}
