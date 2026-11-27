//! Clipboard text and pasting on Windows.

use std::time::Duration;

use ::windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use ::windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
    OpenClipboard, SetClipboardData,
};
use ::windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use ::windows::Win32::System::Ole::CF_UNICODETEXT;
use ::windows::Win32::UI::Input::KeyboardAndMouse::VK_V;
use anyhow::bail;

use super::keys::{ctrl, wait_for_modifiers_released};
use super::shell::os_error;
use crate::platform::{Clipboard, Input, PasteOutcome};

const TEXT: u32 = CF_UNICODETEXT.0 as u32;

pub struct WindowsClipboard;

/// The clipboard, open until dropped.
struct Open;

impl Open {
    fn new() -> anyhow::Result<Self> {
        // Another app may hold the clipboard for a moment.
        for _ in 0..10 {
            // SAFETY: closed again in `drop`.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Open);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        bail!("Another app is holding the clipboard.");
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: this thread opened the clipboard.
        let _ = unsafe { CloseClipboard() };
    }
}

impl Clipboard for WindowsClipboard {
    fn text(&self) -> anyhow::Result<Option<String>> {
        let _open = Open::new()?;
        // SAFETY: the clipboard is open; the memory is only read while locked.
        unsafe {
            if IsClipboardFormatAvailable(TEXT).is_err() {
                return Ok(None);
            }
            let memory = HGLOBAL(GetClipboardData(TEXT).map_err(os_error)?.0);
            let data = GlobalLock(memory).cast::<u16>();
            if data.is_null() {
                return Ok(None);
            }
            let units = std::slice::from_raw_parts(data, GlobalSize(memory) / 2);
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            let text = String::from_utf16_lossy(&units[..end]);
            let _ = GlobalUnlock(memory);
            Ok(Some(text))
        }
    }

    fn set_text(&self, text: &str) -> anyhow::Result<()> {
        let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _open = Open::new()?;
        // SAFETY: the clipboard is open; the memory is filled while locked and
        // belongs to the clipboard once `SetClipboardData` succeeds.
        unsafe {
            EmptyClipboard().map_err(os_error)?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2).map_err(os_error)?;
            let data = GlobalLock(memory).cast::<u16>();
            if data.is_null() {
                let _ = GlobalFree(Some(memory));
                bail!("Windows ran out of memory for the clipboard.");
            }
            data.copy_from_nonoverlapping(units.as_ptr(), units.len());
            let _ = GlobalUnlock(memory);
            if let Err(e) = SetClipboardData(TEXT, Some(HANDLE(memory.0))) {
                let _ = GlobalFree(Some(memory));
                return Err(os_error(e));
            }
        }
        Ok(())
    }

    fn change_marker(&self) -> Option<u64> {
        // SAFETY: no preconditions.
        Some(u64::from(unsafe { GetClipboardSequenceNumber() }))
    }
}

pub struct WindowsInput;

impl Input for WindowsInput {
    fn paste(&self) -> anyhow::Result<PasteOutcome> {
        // The wheel's own shortcut may still be held.
        wait_for_modifiers_released(Duration::from_secs(1));
        ctrl(VK_V)?;
        Ok(PasteOutcome::Pasted)
    }
}
