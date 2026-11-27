//! `.desktop` files (the freedesktop Desktop Entry spec): what an app is
//! called, how to start it, and whether menus show it.

use std::collections::HashMap;

use anyhow::bail;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopEntry {
    keys: HashMap<String, String>,
}

impl DesktopEntry {
    /// The `[Desktop Entry]` group of a `.desktop` file.
    pub fn parse(text: &str) -> Self {
        let mut keys = HashMap::new();
        let mut in_entry = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            if !in_entry || line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                keys.entry(key.trim().to_owned()).or_insert_with(|| unescape(value.trim()));
            }
        }
        Self { keys }
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.keys.get(key).map(String::as_str).filter(|v| !v.is_empty())
    }

    fn flag(&self, key: &str) -> bool {
        self.get(key) == Some("true")
    }

    fn list(&self, key: &str) -> Vec<&str> {
        self.get(key)
            .map(|v| v.split(';').filter(|s| !s.is_empty()).collect())
            .unwrap_or_default()
    }

    /// The name in the user's language (`de_DE.UTF-8` tries `Name[de_DE]`,
    /// then `Name[de]`), else the plain `Name`.
    pub fn name(&self, locale: Option<&str>) -> Option<&str> {
        let lang = locale.map(|l| l.split(['.', '@']).next().unwrap_or(l));
        let short = lang.and_then(|l| l.split('_').next());
        [lang, short]
            .into_iter()
            .flatten()
            .find_map(|l| self.get(&format!("Name[{l}]")))
            .or_else(|| self.get("Name"))
    }

    pub fn icon(&self) -> Option<&str> {
        self.get("Icon")
    }

    /// The folder to start in.
    pub fn path(&self) -> Option<&str> {
        self.get("Path")
    }

    pub fn terminal(&self) -> bool {
        self.flag("Terminal")
    }

    /// Whether menus on `desktops` (from `XDG_CURRENT_DESKTOP`) list it.
    pub fn listed(&self, desktops: &[&str]) -> bool {
        let only = self.list("OnlyShowIn");
        let not = self.list("NotShowIn");
        self.get("Type") == Some("Application")
            && self.get("Exec").is_some()
            && !self.flag("NoDisplay")
            && !self.flag("Hidden")
            && (only.is_empty() || only.iter().any(|d| desktops.contains(d)))
            && !not.iter().any(|d| desktops.contains(d))
    }

    /// The program and arguments to start it with `targets` (files or URLs).
    /// `file` is where this entry was read from, for `%k`.
    pub fn command(&self, file: &str, targets: &[String]) -> anyhow::Result<Vec<String>> {
        let Some(exec) = self.get("Exec") else {
            bail!("The app's .desktop file doesn't say how to start it.");
        };
        let mut argv = Vec::new();
        let mut used_targets = false;
        for token in split_exec(exec)? {
            match token.as_str() {
                "%F" | "%U" => {
                    argv.extend(targets.iter().cloned());
                    used_targets = true;
                }
                "%f" | "%u" => {
                    argv.extend(targets.first().cloned());
                    used_targets = true;
                }
                "%i" => {
                    if let Some(icon) = self.icon() {
                        argv.extend(["--icon".to_owned(), icon.to_owned()]);
                    }
                }
                _ => {
                    let expanded = self.expand_codes(&token, file, targets, &mut used_targets);
                    // A token made only of codes that expand to nothing goes.
                    if !(expanded.is_empty() && token.contains('%')) {
                        argv.push(expanded);
                    }
                }
            }
        }
        if argv.is_empty() {
            bail!("The app's .desktop file has an empty Exec line.");
        }
        // Arguments the item adds still reach an app that takes no files.
        if !used_targets {
            argv.extend(targets.iter().cloned());
        }
        Ok(argv)
    }

    fn expand_codes(&self, token: &str, file: &str, targets: &[String], used: &mut bool) -> String {
        let mut out = String::new();
        let mut chars = token.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('%') => out.push('%'),
                Some('c') => out.push_str(self.name(None).unwrap_or_default()),
                Some('k') => out.push_str(file),
                Some('f' | 'u') => {
                    *used = true;
                    if let Some(target) = targets.first() {
                        out.push_str(target);
                    }
                }
                // Deprecated and unknown codes are dropped.
                _ => {}
            }
        }
        out
    }
}

/// A string value's escapes: `\s`, `\n`, `\t`, `\r`, `\\`.
fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// `Exec` split into arguments: spaces separate them, and double quotes
/// group them, with `\"`, `` \` ``, `\$` and `\\` escaped inside.
fn split_exec(exec: &str) -> anyhow::Result<Vec<String>> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_arg = false;
    let mut quoted = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                in_arg = true;
            }
            '\\' if quoted => current.extend(chars.next()),
            c if c.is_whitespace() && !quoted => {
                if in_arg {
                    args.push(std::mem::take(&mut current));
                    in_arg = false;
                }
            }
            c => {
                current.push(c);
                in_arg = true;
            }
        }
    }
    if quoted {
        bail!("The app's .desktop file has an unclosed quote in its Exec line.");
    }
    if in_arg {
        args.push(current);
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREFOX: &str = "[Desktop Entry]
Type=Application
Name=Firefox
Name[de]=Firefox-Webbrowser
Exec=firefox %u
Icon=firefox
# a comment
[Desktop Action new-window]
Name=New Window
Exec=firefox --new-window %u
";

    fn entry(lines: &str) -> DesktopEntry {
        DesktopEntry::parse(&format!("[Desktop Entry]\nType=Application\nName=App\n{lines}"))
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn reads_only_the_desktop_entry_group() {
        let firefox = DesktopEntry::parse(FIREFOX);
        assert_eq!(firefox.name(None), Some("Firefox"));
        assert_eq!(firefox.command("/f.desktop", &[]).expect("runs"), ["firefox"]);
    }

    #[test]
    fn picks_the_name_in_the_users_language() {
        let firefox = DesktopEntry::parse(FIREFOX);
        assert_eq!(firefox.name(Some("de_DE.UTF-8")), Some("Firefox-Webbrowser"));
        assert_eq!(firefox.name(Some("fr_FR.UTF-8")), Some("Firefox"));
    }

    #[test]
    fn fills_in_files_and_urls() {
        let firefox = DesktopEntry::parse(FIREFOX);
        let targets = strings(&["https://a.example", "https://b.example"]);
        assert_eq!(firefox.command("/f.desktop", &targets).expect("runs"), ["firefox", "https://a.example"]);
        let many = entry("Exec=gimp %F");
        assert_eq!(many.command("/g.desktop", &targets).expect("runs"), ["gimp", "https://a.example", "https://b.example"]);
    }

    #[test]
    fn expands_icon_name_and_file_codes() {
        let app = entry("Exec=app %i --title=%c --from %k 100%%\nIcon=app-icon");
        assert_eq!(
            app.command("/apps/app.desktop", &[]).expect("runs"),
            ["app", "--icon", "app-icon", "--title=App", "--from", "/apps/app.desktop", "100%"]
        );
    }

    #[test]
    fn drops_deprecated_codes() {
        assert_eq!(entry("Exec=app %d %m").command("/a.desktop", &[]).expect("runs"), ["app"]);
    }

    #[test]
    fn honours_quotes_and_escapes() {
        let app = entry(r#"Exec="/opt/My App/run" --name "a \"b\"" plain\sspace"#);
        assert_eq!(
            app.command("/a.desktop", &[]).expect("runs"),
            ["/opt/My App/run", "--name", "a \"b\"", "plain", "space"]
        );
    }

    #[test]
    fn hands_arguments_to_an_app_that_takes_no_files() {
        let app = entry("Exec=app --flag");
        assert_eq!(
            app.command("/a.desktop", &strings(&["x"])).expect("runs"),
            ["app", "--flag", "x"]
        );
    }

    #[test]
    fn refuses_a_broken_exec_line() {
        assert!(entry("Exec=app \"open").command("/a.desktop", &[]).is_err());
        assert!(entry("").command("/a.desktop", &[]).is_err());
    }

    #[test]
    fn menus_hide_what_the_entry_asks_them_to() {
        assert!(entry("Exec=app").listed(&["GNOME"]));
        assert!(!entry("Exec=app\nNoDisplay=true").listed(&["GNOME"]));
        assert!(!entry("Exec=app\nHidden=true").listed(&["GNOME"]));
        assert!(!entry("Exec=app\nOnlyShowIn=KDE;").listed(&["GNOME"]));
        assert!(entry("Exec=app\nOnlyShowIn=KDE;").listed(&["ubuntu", "KDE"]));
        assert!(!entry("Exec=app\nNotShowIn=GNOME;").listed(&["GNOME"]));
        assert!(!DesktopEntry::parse("[Desktop Entry]\nType=Link\nName=Docs\nURL=https://x").listed(&[]));
    }

    #[test]
    fn reads_terminal_icon_and_folder() {
        let app = entry("Exec=htop\nTerminal=true\nIcon=htop\nPath=/tmp");
        assert!(app.terminal());
        assert_eq!(app.icon(), Some("htop"));
        assert_eq!(app.path(), Some("/tmp"));
    }
}
