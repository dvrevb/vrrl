//! The Settings window: created when opened, destroyed when closed to free
//! its webview's memory.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::platform::Platform;

pub const LABEL: &str = "settings";

pub fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }

    let platform = app.state::<Platform>();
    platform.overlay.settings_opened(app);

    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("settings.html".into()))
        .title("vrrl settings")
        .inner_size(760.0, 520.0)
        .min_inner_size(560.0, 400.0)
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
