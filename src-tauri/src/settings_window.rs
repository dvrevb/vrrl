//! The Settings window: created when opened, destroyed when closed to free
//! its webview's memory.

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::platform::Platform;

pub const LABEL: &str = "settings";
/// Asks an open Settings window to show a tab. The payload is the tab's name.
const EVENT_SHOW_TAB: &str = "settings://show-tab";

/// Settings' tabs that others open it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Vault,
}

impl Tab {
    /// The tab's name in the frontend.
    fn name(self) -> &'static str {
        match self {
            Tab::Vault => "vault",
        }
    }
}

/// Show Settings, creating the window if needed, on `tab` when given. Safe
/// to call from any thread, including commands and event handlers.
pub fn open(app: &AppHandle, tab: Option<Tab>) {
    if focus_existing(app, tab) {
        return;
    }
    // Building a webview on the main thread from inside a sync command or an
    // event handler deadlocks on Windows (a known WebView2 limitation; see
    // `WebviewWindowBuilder`'s docs). With the wheel overlay still covering
    // the screen, that freezes the whole desktop. Building from a background
    // task lets the main thread finish what it's doing (hiding the wheel)
    // and then create the window.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if !focus_existing(&app, tab) {
            build(&app, tab);
        }
    });
}

fn focus_existing(app: &AppHandle, tab: Option<Tab>) -> bool {
    let Some(window) = app.get_webview_window(LABEL) else {
        return false;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    if let Some(tab) = tab
        && let Err(e) = app.emit_to(LABEL, EVENT_SHOW_TAB, tab.name())
    {
        log::warn!("Couldn't ask Settings to show the {} tab: {e}", tab.name());
    }
    true
}

fn build(app: &AppHandle, tab: Option<Tab>) {
    let platform = app.state::<Platform>();
    platform.overlay.settings_opened(app);

    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("settings.html".into()))
        .title("vrrl settings")
        .inner_size(1120.0, 720.0)
        .min_inner_size(720.0, 520.0)
        .center();
    if let Some(tab) = tab {
        // Read by the page as it loads (`openingTab` in src/shared/api.ts).
        builder = builder.initialization_script(format!("window.vrrlOpeningTab = {:?};", tab.name()));
    }
    let built = builder.build();

    match built {
        Ok(window) => {
            let handle = app.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::Destroyed = event {
                    handle.state::<Platform>().overlay.settings_closed(&handle);
                }
            });
        }
        Err(e) => {
            log::error!("Couldn't open Settings: {e}");
            platform.overlay.settings_closed(app);
        }
    }
}
