//! The apps Start lists, read from the shell's Apps folder (`shell:AppsFolder`),
//! which holds desktop programs and Store apps alike.

use std::ffi::c_void;

use ::windows::Win32::System::Com::CoTaskMemFree;
use ::windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT, SHCreateItemFromParsingName,
    SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use ::windows::core::HSTRING;

use super::com::Com;
use crate::platform::{DefaultApp, InstalledApp};

const APPS_FOLDER: &str = "shell:AppsFolder\\";
const TERMINAL: &str = "shell:AppsFolder\\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App";

/// Every app in Start, sorted by name. Items open as `shell:AppsFolder\<id>`.
pub fn installed() -> anyhow::Result<Vec<InstalledApp>> {
    let _com = Com::init();
    let mut apps = Vec::new();
    // SAFETY: COM is initialized; every returned interface is released on drop.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut batch = [None];
            let mut fetched = 0;
            if items.Next(&mut batch, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(item) = batch[0].take() else { break };
            let (Some(name), Some(id)) = (display_name(&item, SIGDN_NORMALDISPLAY), display_name(&item, SIGDN_PARENTRELATIVEPARSING))
            else {
                continue;
            };
            if is_app(&name, &id) {
                apps.push(InstalledApp {
                    name,
                    path: format!("{APPS_FOLDER}{id}"),
                });
            }
        }
    }
    sort(&mut apps);
    Ok(apps)
}

/// File Explorer, Notepad, and Windows Terminal (PowerShell without it).
pub fn defaults() -> Vec<DefaultApp> {
    let app = |slug, label: &str, path: &str| DefaultApp {
        slug,
        label: label.to_owned(),
        path: path.to_owned(),
    };
    let terminal = if exists(TERMINAL) {
        app("terminal", "Terminal", TERMINAL)
    } else {
        app(
            "terminal",
            "PowerShell",
            "%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
        )
    };
    vec![
        app("explorer", "File Explorer", "%SystemRoot%\\explorer.exe"),
        app("notepad", "Notepad", "%SystemRoot%\\System32\\notepad.exe"),
        terminal,
    ]
}

fn exists(parsing_name: &str) -> bool {
    let _com = Com::init();
    // SAFETY: COM is initialized; the item is released on drop.
    unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(parsing_name), None) }.is_ok()
}

fn display_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: the shell allocates the string; it's freed right after copying.
    unsafe {
        let raw = item.GetDisplayName(kind).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        text.filter(|t| !t.trim().is_empty())
    }
}

/// Start also lists uninstallers, readme files and web links; the picker
/// leaves those out.
fn is_app(name: &str, id: &str) -> bool {
    const DOCUMENTS: [&str; 10] = [".url", ".chm", ".txt", ".pdf", ".htm", ".html", ".rtf", ".md", ".ini", ".log"];
    let id = id.to_ascii_lowercase();
    !name.to_lowercase().starts_with("uninstall")
        && !id.starts_with("http:")
        && !id.starts_with("https:")
        && !DOCUMENTS.iter().any(|ext| id.ends_with(ext))
}

fn sort(apps: &mut Vec<InstalledApp>) {
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
    apps.dedup();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_programs_and_store_apps() {
        assert!(is_app("Notepad", "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\notepad.exe"));
        assert!(is_app("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
    }

    #[test]
    fn leaves_out_uninstallers_documents_and_links() {
        assert!(!is_app("Uninstall Tool", "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\\Tool\\uninst.exe"));
        assert!(!is_app("Tool readme", "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\\Tool\\README.TXT"));
        assert!(!is_app("Tool website", "https://example.com"));
        assert!(!is_app("Tool on the web", "C:\\ProgramData\\Tool\\Website.url"));
    }

    #[test]
    fn sorts_by_name_ignoring_case_and_drops_repeats() {
        let app = |name: &str, path: &str| InstalledApp {
            name: name.into(),
            path: path.into(),
        };
        let mut apps = vec![app("zoom", "z"), app("Alarms", "a"), app("Zoom", "z2"), app("Alarms", "a")];
        sort(&mut apps);
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Alarms", "zoom", "Zoom"]);
    }
}
