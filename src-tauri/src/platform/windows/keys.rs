//! Synthesized key presses.

use std::time::{Duration, Instant};

use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU,
    VK_RWIN, VK_SHIFT,
};
use ::windows::core::Error;

use super::shell::os_error;

/// Press and release a media or volume key.
pub fn tap_media(vk: VIRTUAL_KEY) -> anyhow::Result<()> {
    send(&[key(vk, KEYEVENTF_EXTENDEDKEY), key(vk, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)])
}

/// Press `vk` while holding Ctrl, e.g. Ctrl+V.
pub fn ctrl(vk: VIRTUAL_KEY) -> anyhow::Result<()> {
    let none = KEYBD_EVENT_FLAGS(0);
    send(&[
        key(VK_CONTROL, none),
        key(vk, none),
        key(vk, KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ])
}

/// Wait, up to `limit`, until the user lets go of Shift, Ctrl, Alt and the
/// Windows key, so held keys don't turn a synthesized Ctrl+V into
/// Ctrl+Alt+V.
pub fn wait_for_modifiers_released(limit: Duration) {
    let deadline = Instant::now() + limit;
    while modifier_held() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn modifier_held() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        // SAFETY: no preconditions. The high bit is set while the key is down.
        .any(|vk| unsafe { GetAsyncKeyState(i32::from(vk.0)) } < 0)
}

fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    // SAFETY: no preconditions; 0 for keys without a scan code.
    let scan = unsafe { MapVirtualKeyW(u32::from(vk.0), MAPVK_VK_TO_VSC) } as u16;
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Send synthesized keyboard or mouse input.
pub(super) fn send(inputs: &[INPUT]) -> anyhow::Result<()> {
    // SAFETY: `inputs` is a valid slice of keyboard inputs.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        // Windows blocks input sent to a window of a more privileged app.
        return Err(os_error(Error::from_thread()));
    }
    Ok(())
}
