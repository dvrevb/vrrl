//! Wheel window and focus handling on Windows.

use std::ffi::c_void;

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, IsWindow, SetForegroundWindow,
    SetWindowLongPtrW, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use tauri::{AppHandle, WebviewWindow};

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
        }
        Ok(())
    }

    fn show_wheel(&self, window: &WebviewWindow, ctx: &OverlayContext) -> anyhow::Result<()> {
        common::show_covering(window, ctx.monitor)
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
