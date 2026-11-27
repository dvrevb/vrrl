//! Hearing when the user locks Windows (Win+L, switching user) or it goes
//! to sleep, so the vault can lock too.

use std::sync::OnceLock;
use std::sync::mpsc;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, PBT_APMSUSPEND, RegisterClassW,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE, WNDCLASSW,
    WTS_SESSION_LOCK,
};
use ::windows::core::w;
use anyhow::{Context, bail};

use super::shell::os_error;
use crate::platform::{SessionEvent, SessionFn, SessionWatcher};

/// Where the window procedure, which takes no context, finds the callback.
static ON_EVENT: OnceLock<SessionFn> = OnceLock::new();

pub struct WindowsSessionWatcher;

impl SessionWatcher for WindowsSessionWatcher {
    fn watch(&self, on_event: SessionFn) -> anyhow::Result<()> {
        if ON_EVENT.set(on_event).is_err() {
            bail!("vrrl is already watching the session.");
        }
        // The window's messages arrive on the thread that created it, so it
        // gets a thread of its own with a message loop.
        let (created, result) = mpsc::channel();
        std::thread::Builder::new()
            .name("session-watcher".into())
            .spawn(move || match create_window() {
                Ok(()) => {
                    let _ = created.send(Ok(()));
                    pump_messages();
                }
                Err(e) => {
                    let _ = created.send(Err(e));
                }
            })
            .context("vrrl couldn't start watching the session")?;
        result.recv().context("the session watcher stopped")?
    }
}

fn create_window() -> anyhow::Result<()> {
    let class_name = w!("vrrl-session-watcher");
    // SAFETY: the class and window names are static wide strings, and the
    // window procedure lives as long as the program.
    unsafe {
        let instance = GetModuleHandleW(None).map_err(os_error)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            bail!("Windows didn't register the session watcher: {}", std::io::Error::last_os_error());
        }
        // A hidden top-level window, never shown: a message-only window
        // wouldn't hear the power broadcast.
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("vrrl session watcher"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(os_error)?;
        WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION).map_err(os_error)?;
    }
    Ok(())
}

fn pump_messages() {
    let mut message = MSG::default();
    // SAFETY: `message` outlives each call; this thread owns the window.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let event = match message {
        WM_WTSSESSION_CHANGE if wparam.0 == WTS_SESSION_LOCK as usize => Some(SessionEvent::Locked),
        WM_POWERBROADCAST if wparam.0 == PBT_APMSUSPEND as usize => Some(SessionEvent::Sleeping),
        _ => None,
    };
    if let (Some(event), Some(on_event)) = (event, ON_EVENT.get()) {
        on_event(event);
    }
    // SAFETY: passing the message on unchanged.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
