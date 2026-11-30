//! The wheel window: created hidden at startup, shown on demand.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::core::config::ConfigState;
use crate::core::geometry::{Point, cursor_in_window};
use crate::core::model::Item;
use crate::core::triggers::TriggerState;
use crate::platform::{FocusToken, Platform, TriggerFn, lock};

pub const LABEL: &str = "wheel";
const EVENT_OPEN: &str = "wheel://open";
const EVENT_CLOSE: &str = "wheel://close";
const EVENT_TREE: &str = "wheel://tree";
const EVENT_RELEASE: &str = "wheel://release";

#[derive(Default)]
pub struct WheelState {
    prev_focus: Mutex<Option<FocusToken>>,
    /// Whether the wheel is on screen, readable without asking the window
    /// (which waits for the main thread).
    shown: AtomicBool,
}

/// Payload of `wheel://open`. Mirrors `WheelOpen` in `src/shared/types.ts`.
#[derive(Clone, Serialize)]
struct WheelOpen {
    /// CSS pixels relative to the wheel window, or null when unknown.
    cursor: Option<Point>,
    /// Play the wheel's clicks (Settings' Sound).
    click: bool,
}

/// Create the hidden wheel window, so opening it later is instant.
pub fn create(app: &AppHandle) -> anyhow::Result<()> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("vrrl")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .resizable(false)
        .visible(false)
        .focused(false)
        .build()?;
    app.state::<Platform>().overlay.prepare_wheel(&window)?;

    let handle = app.clone();
    window.on_window_event(move |event| {
        // Losing focus closes the wheel. Focus already went somewhere the
        // user chose, so don't move it back.
        if let WindowEvent::Focused(false) = event {
            hide(&handle, false);
        }
    });
    Ok(())
}

/// What the wheel's shortcut does: toggle the wheel, unless triggers are
/// paused from the tray.
pub fn hotkey_trigger(app: &AppHandle) -> TriggerFn {
    let app = app.clone();
    Arc::new(move || {
        if !app.state::<TriggerState>().is_paused() {
            toggle(&app);
        }
    })
}

/// Whether the wheel is on screen.
pub fn is_shown(app: &AppHandle) -> bool {
    app.state::<WheelState>().shown.load(Ordering::Relaxed)
}

/// The mouse button held to open the wheel was let go: the wheel chooses
/// what's under the pointer.
pub fn released(app: &AppHandle) {
    if let Err(e) = app.emit_to(LABEL, EVENT_RELEASE, ()) {
        log::error!("Couldn't tell the wheel the mouse button was let go: {e}");
    }
}

/// Hand the wheel its new tree after Settings saved.
pub fn tree_changed(app: &AppHandle, tree: &Item) {
    if let Err(e) = app.emit_to(LABEL, EVENT_TREE, tree) {
        log::error!("Couldn't send the wheel its new items: {e}");
    }
}

pub fn toggle(app: &AppHandle) {
    match window(app) {
        Some(w) if w.is_visible().unwrap_or(false) => hide(app, true),
        Some(_) => open(app),
        None => {}
    }
}

pub fn open(app: &AppHandle) {
    let Some(window) = window(app) else { return };
    let platform = app.state::<Platform>();

    let ctx = platform.overlay.capture(app);
    *lock(&app.state::<WheelState>().prev_focus) = ctx.prev_focus;

    if let Err(e) = platform.overlay.show_wheel(&window, &ctx) {
        log::error!("Couldn't show the wheel: {e:#}");
        return;
    }
    app.state::<WheelState>().shown.store(true, Ordering::Relaxed);
    let cursor = ctx.cursor.zip(ctx.monitor).map(|(c, m)| cursor_in_window(c, &m));
    let click = app.state::<ConfigState>().config().settings.click_sound;
    if let Err(e) = app.emit_to(LABEL, EVENT_OPEN, WheelOpen { cursor, click }) {
        log::error!("Couldn't notify the wheel that it opened: {e}");
    }
}

/// Hide the wheel. With `restore_focus`, focus goes back to the window that
/// had it before the wheel opened (where the platform supports that).
pub fn hide(app: &AppHandle, restore_focus: bool) {
    let Some(window) = window(app) else { return };
    app.state::<WheelState>().shown.store(false, Ordering::Relaxed);
    if !window.is_visible().unwrap_or(false) {
        return;
    }
    let platform = app.state::<Platform>();

    if let Err(e) = app.emit_to(LABEL, EVENT_CLOSE, ()) {
        log::warn!("Couldn't notify the wheel that it closed: {e}");
    }
    if let Err(e) = window.hide() {
        log::error!("Couldn't hide the wheel: {e}");
    }
    platform.overlay.wheel_hidden(&window);

    let prev_focus = lock(&app.state::<WheelState>().prev_focus).take();
    if let (true, Some(token)) = (restore_focus, prev_focus) {
        platform.overlay.restore_focus(token);
    }
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    let window = app.get_webview_window(LABEL);
    if window.is_none() {
        log::error!("The wheel window is missing");
    }
    window
}
