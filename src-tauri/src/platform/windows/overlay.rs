//! Wheel window and focus handling on Windows.

use std::ffi::c_void;

use ::windows::Win32::Foundation::{HANDLE, HWND};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, IsWindow, SetForegroundWindow,
    SetPropW, SetWindowLongPtrW, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use ::windows::core::{Interface, w};
use tauri::{AppHandle, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
};

use crate::platform::common;
use crate::platform::{FocusToken, Overlay, OverlayContext};

pub struct WindowsOverlay;

impl Overlay for WindowsOverlay {
    fn capture(&self, app: &AppHandle) -> OverlayContext {
        let (cursor, monitor) = common::cursor_and_monitor(app);
        // SAFETY: no preconditions; returns a null handle when nothing is focused.
        let foreground = unsafe { GetForegroundWindow() };
        OverlayContext {
            cursor,
            monitor,
            prev_focus: (!foreground.is_invalid()).then_some(FocusToken(foreground.0 as usize as u64)),
        }
    }

    fn prepare_wheel(&self, window: &WebviewWindow) -> anyhow::Result<()> {
        // `skip_taskbar` hides the taskbar button; a tool window also stays
        // out of Alt+Tab.
        let hwnd = HWND(window.hwnd()?.0);
        // SAFETY: `hwnd` is the wheel window, which outlives this call.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let style = (style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            // The wheel covers its monitor, so the shell would take it for a
            // full-screen app and switch on Do not disturb while it's open.
            // This property says it isn't one (ITaskbarList2::MarkFullscreenWindow
            // remarks); it must be set before the window is first shown.
            let yes = HANDLE(std::ptr::without_provenance_mut(1));
            if let Err(e) = SetPropW(hwnd, w!("NonRudeHWND"), Some(yes)) {
                log::debug!("Couldn't mark the wheel as not full-screen: {e}");
            }
        }
        Ok(())
    }

    fn show_wheel(&self, window: &WebviewWindow, ctx: &OverlayContext) -> anyhow::Result<()> {
        set_memory_target(window, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
        common::show_covering(window, ctx.monitor)
    }

    fn wheel_hidden(&self, window: &WebviewWindow) {
        set_memory_target(window, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
    }

    fn restore_focus(&self, token: FocusToken) {
        let hwnd = HWND(token.0 as usize as *mut c_void);
        // SAFETY: `IsWindow` guards against a handle that closed meanwhile.
        // vrrl owns the foreground at this point, so Windows allows the switch.
        unsafe {
            if IsWindow(Some(hwnd)).as_bool() && !SetForegroundWindow(hwnd).as_bool() {
                log::debug!("SetForegroundWindow refused to restore focus");
            }
        }
    }
}

/// Ask WebView2 to keep the wheel's memory low while it's hidden (it may
/// page some out), and back to normal before it's shown. The request is
/// queued on the main thread behind earlier ones, so it lands before the
/// window shows. WebView2 runtimes older than 1.0.1661 are left as they are.
fn set_memory_target(window: &WebviewWindow, level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL) {
    let queued = window.with_webview(move |webview| {
        // SAFETY: runs on the main thread, where WebView2 expects its calls;
        // the controller lives as long as the window.
        let set = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_19>())
                .and_then(|core| core.SetMemoryUsageTargetLevel(level))
        };
        if let Err(e) = set {
            log::debug!("Couldn't set the wheel's memory target: {e}");
        }
    });
    if let Err(e) = queued {
        log::debug!("Couldn't reach the wheel's webview: {e}");
    }
}
