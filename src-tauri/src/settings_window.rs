//! The Settings window: created when opened, destroyed when closed to free
//! its webview's memory.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::platform::Platform;

pub const LABEL: &str = "settings";

/// Show Settings, creating the window if needed. Safe to call from any
/// thread, including commands and event handlers.
pub fn open(app: &AppHandle) {
    if focus_existing(app) {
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
        if !focus_existing(&app) {
            build(&app);
        }
    });
}

fn focus_existing(app: &AppHandle) -> bool {
    let Some(window) = app.get_webview_window(LABEL) else {
        return false;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    true
}

fn build(app: &AppHandle) {
    let platform = app.state::<Platform>();
    platform.overlay.settings_opened(app);

    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("settings.html".into()))
        .title("vrrl settings")
        .inner_size(1120.0, 720.0)
        .min_inner_size(720.0, 520.0)
        .center()
        .build();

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
