//! Toast notifications.

use std::path::Path;

use ::windows::Data::Xml::Dom::XmlDocument;
use ::windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use ::windows::core::HSTRING;
use tauri::AppHandle;

use super::com::Com;
use super::shell::os_error;
use crate::platform::Notifier;

/// Windows shows a toast only for an app with a Start menu shortcut, which
/// the installer creates. A build run from `target\` borrows PowerShell's.
const POWERSHELL_APP_ID: &str = "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe";

pub struct WindowsNotifier;

impl Notifier for WindowsNotifier {
    fn notify(&self, app: &AppHandle, title: &str, body: &str) -> anyhow::Result<()> {
        let _com = Com::init();
        let xml = XmlDocument::new().map_err(os_error)?;
        xml.LoadXml(&HSTRING::from(toast_xml(title, body))).map_err(os_error)?;
        let toast = ToastNotification::CreateToastNotification(&xml).map_err(os_error)?;
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id(app))).map_err(os_error)?;
        notifier.Show(&toast).map_err(os_error)?;
        Ok(())
    }
}

fn app_id(app: &AppHandle) -> String {
    let installed = std::env::current_exe()
        .ok()
        .is_some_and(|exe| !exe.parent().is_some_and(is_build_folder));
    if installed {
        app.config().identifier.clone()
    } else {
        POWERSHELL_APP_ID.to_owned()
    }
}

/// `target\debug`, `target\release` and the like.
fn is_build_folder(dir: &Path) -> bool {
    dir.ancestors()
        .any(|d| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("target")))
}

fn toast_xml(title: &str, body: &str) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(body)
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_text_for_the_toast() {
        assert_eq!(
            toast_xml("Couldn't open <A & B>", "\"x\""),
            "<toast><visual><binding template=\"ToastGeneric\"><text>Couldn&apos;t open &lt;A &amp; B&gt;</text><text>&quot;x&quot;</text></binding></visual></toast>"
        );
    }

    #[test]
    fn a_build_folder_is_under_target() {
        assert!(is_build_folder(Path::new("C:\\src\\vrrl\\src-tauri\\target\\debug")));
        assert!(is_build_folder(Path::new("C:\\src\\vrrl\\src-tauri\\target\\x86_64-pc-windows-msvc\\release")));
        assert!(!is_build_folder(Path::new("C:\\Program Files\\vrrl")));
    }
}
