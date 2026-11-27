//! System and media actions, the clipboard, pasting and notifications on
//! macOS. Written alongside Windows; first built in milestone 9.
//!
//! Posting key events (paste, media keys, the lock shortcut) needs the
//! Accessibility permission; System Events and Finder need Automation.

use std::process::Command;

use anyhow::{Context, bail};
use objc2_app_kit::{
    NSEvent, NSEventModifierFlags, NSEventType, NSPasteboard, NSPasteboardContentsOptions, NSPasteboardTypeString,
};
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventTapLocation};
use objc2_foundation::{NSPoint, NSString};
use tauri::AppHandle;

use super::launch::applescript_string;
use crate::core::model::SystemAction;
use crate::platform::unix::{run_to_end, spawn_detached};
use crate::platform::{Clipboard, Input, Notifier, PasteOutcome, System};

// `NX_KEYTYPE_*` from IOKit's ev_keymap.h.
const KEY_SOUND_UP: isize = 0;
const KEY_SOUND_DOWN: isize = 1;
const KEY_MUTE: isize = 7;
const KEY_PLAY: isize = 16;
const KEY_NEXT: isize = 17;
const KEY_PREVIOUS: isize = 18;
/// `kVK_ANSI_V`.
const KEY_V: u16 = 9;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

pub struct MacSystem;

impl System for MacSystem {
    fn run(&self, action: SystemAction) -> anyhow::Result<()> {
        use SystemAction::*;
        match action {
            // ⌃⌘Q, the system's own lock shortcut.
            Lock => osascript("tell application \"System Events\" to keystroke \"q\" using {control down, command down}"),
            Sleep => run_to_end(Command::new("pmset").arg("sleepnow")).map(drop),
            Restart => osascript("tell application \"System Events\" to restart"),
            Shutdown => osascript("tell application \"System Events\" to shut down"),
            PlayPause => media_key(KEY_PLAY),
            NextTrack => media_key(KEY_NEXT),
            PreviousTrack => media_key(KEY_PREVIOUS),
            Mute => media_key(KEY_MUTE),
            VolumeUp => media_key(KEY_SOUND_UP),
            VolumeDown => media_key(KEY_SOUND_DOWN),
            Screenshot => run_to_end(Command::new("open").args(["-a", "Screenshot"])).map(drop),
            ShowDesktop => spawn_detached(
                Command::new("/System/Applications/Mission Control.app/Contents/MacOS/Mission Control").arg("1"),
            ),
            TaskManager => run_to_end(Command::new("open").args(["-a", "Activity Monitor"])).map(drop),
            EmptyTrash => osascript("tell application \"Finder\" to empty trash"),
            ToggleDarkMode => osascript(
                "tell application \"System Events\" to tell appearance preferences to set dark mode to not dark mode",
            ),
        }
    }
}

fn osascript(script: &str) -> anyhow::Result<()> {
    run_to_end(Command::new("osascript").arg("-e").arg(script)).map(drop)
}

/// A media key press as the keyboard sends it: a system-defined event, so
/// macOS shows its own volume overlay.
fn media_key(key: isize) -> anyhow::Result<()> {
    for (flags, state) in [(0xa00, 0xa), (0xb00, 0xb)] {
        // SAFETY: plain values; no window or context is passed.
        let event = unsafe {
            NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
                NSEventType::SystemDefined,
                NSPoint::new(0.0, 0.0),
                NSEventModifierFlags(flags),
                0.0,
                0,
                None,
                8,
                (key << 16) | (state << 8),
                -1,
            )
        }
        .context("macOS didn't create the media key event.")?;
        let cg_event = event.CGEvent().context("macOS didn't create the media key event.")?;
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&cg_event));
    }
    Ok(())
}

pub struct MacClipboard;

impl Clipboard for MacClipboard {
    fn text(&self) -> anyhow::Result<Option<String>> {
        let pasteboard = NSPasteboard::generalPasteboard();
        // SAFETY: the type constant is a valid NSString.
        Ok(unsafe { pasteboard.stringForType(NSPasteboardTypeString) }.map(|s| s.to_string()))
    }

    fn set_text(&self, text: &str) -> anyhow::Result<()> {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        // SAFETY: the type constant is a valid NSString.
        if !unsafe { pasteboard.setString_forType(&NSString::from_str(text), NSPasteboardTypeString) } {
            bail!("macOS didn't take the text.");
        }
        Ok(())
    }

    /// Kept off other devices (no Universal Clipboard), and marked with the
    /// nspasteboard.org types clipboard managers take as "don't keep this".
    fn set_secret(&self, text: &str) -> anyhow::Result<()> {
        let pasteboard = NSPasteboard::generalPasteboard();
        // Empties the pasteboard too.
        pasteboard.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
        // SAFETY: the type constant is a valid NSString.
        if !unsafe { pasteboard.setString_forType(&NSString::from_str(text), NSPasteboardTypeString) } {
            bail!("macOS didn't take the password.");
        }
        for marker in ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"] {
            pasteboard.setString_forType(&NSString::from_str(""), &NSString::from_str(marker));
        }
        Ok(())
    }

    fn clear(&self) -> anyhow::Result<()> {
        NSPasteboard::generalPasteboard().clearContents();
        Ok(())
    }

    fn change_marker(&self) -> Option<u64> {
        u64::try_from(NSPasteboard::generalPasteboard().changeCount()).ok()
    }
}

pub struct MacInput;

impl Input for MacInput {
    fn paste(&self) -> anyhow::Result<PasteOutcome> {
        // SAFETY: no arguments.
        if !unsafe { AXIsProcessTrusted() } {
            // Without Accessibility, the snippet stays on the clipboard.
            return Ok(PasteOutcome::CopiedOnly);
        }
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, KEY_V, down).context("macOS didn't create the ⌘V event.")?;
            CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        }
        Ok(PasteOutcome::Pasted)
    }
}

pub struct MacNotifier;

impl Notifier for MacNotifier {
    fn notify(&self, _app: &AppHandle, title: &str, body: &str) -> anyhow::Result<()> {
        osascript(&format!(
            "display notification {} with title {}",
            applescript_string(body),
            applescript_string(title)
        ))
    }
}
