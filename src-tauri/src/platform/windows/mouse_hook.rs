//! Holding a mouse button on Windows: a low-level mouse hook on a thread of
//! its own, installed only while a button is chosen.
//!
//! Windows calls the hook for every mouse event and drops it if it keeps
//! the mouse waiting, so the hook only compares the event with the watched
//! button; the sink decides quickly and leaves the slow work to others.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, mpsc};

use ::windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::System::Threading::GetCurrentThreadId;
use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_XDOWN,
    MOUSEEVENTF_XUP, MOUSEINPUT,
};
use ::windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, HHOOK, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_QUIT, WM_USER, WM_XBUTTONDOWN, WM_XBUTTONUP,
};
use anyhow::Context;

use super::keys;
use super::shell::os_error;
use crate::core::model::MouseButton;
use crate::platform::{HoldSink, MouseHook, lock};

/// Marks the clicks vrrl sends on, so the hook lets them through.
const REPLAYED: usize = 0x7672_726c;
/// Which side button an X button event is about (the high word of its data).
const XBUTTON1: u16 = 1;
const XBUTTON2: u16 = 2;

/// The watched button (`code`), read by the hook on every button event.
static WATCHED: AtomicU8 = AtomicU8::new(0);
/// Where the hook procedure, which takes no context, finds the sink.
static SINK: Mutex<Option<HoldSink>> = Mutex::new(None);

#[derive(Default)]
pub struct WindowsMouseHook {
    /// The hook thread's id while the hook is installed.
    thread: Mutex<Option<u32>>,
}

impl MouseHook for WindowsMouseHook {
    fn watch(&self, button: Option<MouseButton>, sink: HoldSink) -> anyhow::Result<()> {
        let mut thread = lock(&self.thread);
        *lock(&SINK) = Some(sink);
        WATCHED.store(code(button), Ordering::Relaxed);
        match (button, *thread) {
            (Some(_), None) => *thread = Some(start()?),
            (None, Some(id)) => {
                // SAFETY: no preconditions. A thread that already ended can't
                // receive it, which is fine.
                if let Err(e) = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) } {
                    log::warn!("Couldn't stop the mouse hook: {}", os_error(e));
                }
                *thread = None;
            }
            _ => {}
        }
        Ok(())
    }

    fn click(&self, button: MouseButton) -> anyhow::Result<()> {
        let (down, up, data) = match button {
            MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
            MouseButton::Back => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1),
            MouseButton::Forward => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2),
        };
        keys::send(&[mouse_input(down, data), mouse_input(up, data)])
    }

    fn fullscreen_in_front(&self) -> bool {
        // SAFETY: no preconditions.
        let state = unsafe { SHQueryUserNotificationState() };
        matches!(state, Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE))
    }
}

fn code(button: Option<MouseButton>) -> u8 {
    match button {
        None => 0,
        Some(MouseButton::Middle) => 1,
        Some(MouseButton::Back) => 2,
        Some(MouseButton::Forward) => 3,
    }
}

/// The button a hook message is about, and whether it went down.
fn button_event(message: u32, mouse_data: u32) -> Option<(MouseButton, bool)> {
    let side = || match (mouse_data >> 16) as u16 {
        XBUTTON1 => Some(MouseButton::Back),
        XBUTTON2 => Some(MouseButton::Forward),
        _ => None,
    };
    match message {
        WM_MBUTTONDOWN => Some((MouseButton::Middle, true)),
        WM_MBUTTONUP => Some((MouseButton::Middle, false)),
        WM_XBUTTONDOWN => side().map(|b| (b, true)),
        WM_XBUTTONUP => side().map(|b| (b, false)),
        _ => None,
    }
}

fn mouse_input(flags: MOUSE_EVENT_FLAGS, data: u16) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: data.into(),
                dwFlags: flags,
                time: 0,
                dwExtraInfo: REPLAYED,
            },
        },
    }
}

/// Install the hook on a new thread, which pumps its messages until it's
/// sent `WM_QUIT`. Returns the thread's id.
fn start() -> anyhow::Result<u32> {
    let (started, result) = mpsc::channel();
    std::thread::Builder::new()
        .name("mouse-hook".into())
        .spawn(move || match install() {
            Ok(hook) => {
                // SAFETY: no preconditions.
                let _ = started.send(Ok(unsafe { GetCurrentThreadId() }));
                pump_messages();
                // SAFETY: the hook this thread installed.
                if let Err(e) = unsafe { UnhookWindowsHookEx(hook) } {
                    log::warn!("Couldn't remove the mouse hook: {}", os_error(e));
                }
            }
            Err(e) => {
                let _ = started.send(Err(e));
            }
        })
        .context("vrrl couldn't start watching the mouse")?;
    result.recv().context("the mouse hook stopped")?
}

fn install() -> anyhow::Result<HHOOK> {
    let mut message = MSG::default();
    // SAFETY: `message` outlives the call; the hook procedure lives as long
    // as the program.
    unsafe {
        // Make this thread's message queue now, before `WM_QUIT` is posted to it.
        let _ = PeekMessageW(&mut message, None, WM_USER, WM_USER, PM_NOREMOVE);
        let module = GetModuleHandleW(None).map_err(os_error)?;
        SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), Some(module.into()), 0)
            .map_err(os_error)
            .context("Windows didn't let vrrl watch the mouse")
    }
}

/// Windows calls the hook while this loop waits for messages.
fn pump_messages() {
    let mut message = MSG::default();
    // SAFETY: `message` outlives each call.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {}
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && hold_back(wparam, lparam) {
        return LRESULT(1);
    }
    // SAFETY: passing the event on unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Whether to keep this mouse event from apps.
fn hold_back(wparam: WPARAM, lparam: LPARAM) -> bool {
    // SAFETY: for HC_ACTION, `lparam` points at the event's MSLLHOOKSTRUCT.
    let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
    if event.dwExtraInfo == REPLAYED {
        return false;
    }
    let Some((button, pressed)) = button_event(wparam.0 as u32, event.mouseData) else {
        return false;
    };
    if code(Some(button)) != WATCHED.load(Ordering::Relaxed) {
        return false;
    }
    let sink = lock(&SINK).clone();
    sink.is_some_and(|sink| sink(pressed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_middle_button() {
        assert_eq!(button_event(WM_MBUTTONDOWN, 0), Some((MouseButton::Middle, true)));
        assert_eq!(button_event(WM_MBUTTONUP, 0), Some((MouseButton::Middle, false)));
    }

    #[test]
    fn reads_which_side_button_from_the_high_word() {
        assert_eq!(button_event(WM_XBUTTONDOWN, 1 << 16), Some((MouseButton::Back, true)));
        assert_eq!(button_event(WM_XBUTTONUP, 2 << 16), Some((MouseButton::Forward, false)));
        assert_eq!(button_event(WM_XBUTTONDOWN, 3 << 16), None);
    }

    #[test]
    fn ignores_other_mouse_events() {
        const WM_LBUTTONDOWN: u32 = 0x0201;
        const WM_MOUSEMOVE: u32 = 0x0200;
        assert_eq!(button_event(WM_LBUTTONDOWN, 0), None);
        assert_eq!(button_event(WM_MOUSEMOVE, 0), None);
    }

    #[test]
    fn each_button_has_its_own_code() {
        let codes = [None, Some(MouseButton::Middle), Some(MouseButton::Back), Some(MouseButton::Forward)].map(code);
        assert_eq!(codes, [0, 1, 2, 3]);
    }
}
