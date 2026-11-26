//! Command-line arguments, for the first launch and for later launches that
//! the single-instance plugin forwards to the running app.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliAction {
    /// No recognised argument.
    None,
    /// `--open`: open the wheel (used for desktop shortcuts on Wayland).
    OpenWheel,
    /// `--settings`: open the Settings window.
    OpenSettings,
}

/// Parse arguments (without the program path). The last recognised one wins.
pub fn parse<I, S>(args: I) -> CliAction
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .fold(CliAction::None, |action, arg| match arg.as_ref() {
            "--open" => CliAction::OpenWheel,
            "--settings" => CliAction::OpenSettings,
            _ => action,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_arguments_means_no_action() {
        assert_eq!(parse(Vec::<String>::new()), CliAction::None);
    }

    #[test]
    fn recognises_open_and_settings() {
        assert_eq!(parse(["--open"]), CliAction::OpenWheel);
        assert_eq!(parse(["--settings"]), CliAction::OpenSettings);
    }

    #[test]
    fn ignores_unknown_arguments() {
        assert_eq!(parse(["--minimized", "--open", "extra"]), CliAction::OpenWheel);
        assert_eq!(parse(["--verbose"]), CliAction::None);
    }

    #[test]
    fn last_recognised_argument_wins() {
        assert_eq!(parse(["--open", "--settings"]), CliAction::OpenSettings);
    }
}
