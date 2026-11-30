//! Holding a mouse button on macOS: an event tap for the other mouse
//! buttons on a run loop of its own. It needs the Accessibility permission.
//! Written alongside Windows; first built in milestone 9.
//!
//! macOS turns a tap off when it keeps events waiting, so the callback only
//! compares the event with the watched button; the sink decides quickly.

use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicI64, AtomicPtr, Ordering};
use std::sync::{Mutex, mpsc};

use anyhow::Context;
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{
    CFDictionary, CFMachPort, CFNumber, CFRetained, CFRunLoop, CFRunLoopSource, CFString, CGRect,
    kCFRunLoopCommonModes,
};
use objc2_core_graphics::{
    CGDisplayBounds, CGError, CGEvent, CGEventField, CGEventMask, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType, CGGetActiveDisplayList, CGMouseButton,
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID,
    kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerPID,
};

use crate::core::model::MouseButton;
use crate::platform::{HoldSink, MouseHook, lock};

/// Marks the clicks vrrl sends on, so the tap lets them through.
const REPLAYED: i64 = 0x7672_726c;
const NOT_WATCHING: i64 = -1;

/// The watched button's number, read by the tap on every button event.
static WATCHED: AtomicI64 = AtomicI64::new(NOT_WATCHING);
/// Where the tap callback finds the sink.
static SINK: Mutex<Option<HoldSink>> = Mutex::new(None);
/// The tap, to turn it back on when macOS turns it off.
static TAP: AtomicPtr<CFMachPort> = AtomicPtr::new(ptr::null_mut());

/// macOS's numbers for the other mouse buttons.
fn number(button: MouseButton) -> i64 {
    match button {
        MouseButton::Middle => 2,
        MouseButton::Back => 3,
        MouseButton::Forward => 4,
    }
}

#[derive(Default)]
pub struct MacMouseHook {
    /// Whether the tap's thread is running. It stays, letting everything
    /// through, once no button is watched.
    started: Mutex<bool>,
}

impl MouseHook for MacMouseHook {
    fn watch(&self, button: Option<MouseButton>, sink: HoldSink) -> anyhow::Result<()> {
        let mut started = lock(&self.started);
        *lock(&SINK) = Some(sink);
        WATCHED.store(button.map_or(NOT_WATCHING, number), Ordering::Relaxed);
        if button.is_some() && !*started {
            start()?;
            *started = true;
        }
        Ok(())
    }

    fn click(&self, button: MouseButton) -> anyhow::Result<()> {
        let at = CGEvent::new(None)
            .map(|e| CGEvent::location(Some(&e)))
            .context("macOS didn't say where the pointer is.")?;
        for kind in [CGEventType::OtherMouseDown, CGEventType::OtherMouseUp] {
            let event = CGEvent::new_mouse_event(None, kind, at, CGMouseButton::Center)
                .context("macOS didn't create the click.")?;
            CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventButtonNumber, number(button));
            CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, REPLAYED);
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        }
        Ok(())
    }

    /// A window of the frontmost app, in the normal layer, covering a whole
    /// display.
    fn fullscreen_in_front(&self) -> bool {
        let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
            return false;
        };
        let pid = i64::from(front.processIdentifier());
        let displays = display_bounds();
        let options = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let Some(windows) = CGWindowListCopyWindowInfo(options, kCGNullWindowID) else {
            return false;
        };
        // SAFETY: the window list holds one dictionary per window, and the
        // keys are CoreGraphics' own constants.
        unsafe {
            let windows = windows.cast_unchecked::<CFDictionary>();
            windows.iter().any(|window| {
                number_at(&window, kCGWindowOwnerPID) == Some(pid)
                    && number_at(&window, kCGWindowLayer) == Some(0)
                    && rect_at(&window, kCGWindowBounds).is_some_and(|bounds| displays.contains(&bounds))
            })
        }
    }
}

/// # Safety
/// The value under `key`, if any, must be a CFNumber.
unsafe fn number_at(window: &CFDictionary, key: &CFString) -> Option<i64> {
    let value = unsafe { window.value((key as *const CFString).cast()) }.cast::<CFNumber>();
    unsafe { value.as_ref() }?.as_i64()
}

/// # Safety
/// The value under `key`, if any, must be a rectangle's dictionary.
unsafe fn rect_at(window: &CFDictionary, key: &CFString) -> Option<CGRect> {
    let value = unsafe { window.value((key as *const CFString).cast()) }.cast::<CFDictionary>();
    let dictionary = unsafe { value.as_ref() }?;
    let mut rect = CGRect::default();
    unsafe { CGRectMakeWithDictionaryRepresentation(Some(dictionary), &mut rect) }.then_some(rect)
}

fn display_bounds() -> Vec<CGRect> {
    let mut ids = [0u32; 16];
    let mut count = 0u32;
    // SAFETY: `ids` has room for the 16 displays asked for.
    let listed = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
    if listed != CGError::Success {
        return Vec::new();
    }
    ids[..count as usize].iter().map(|&id| CGDisplayBounds(id)).collect()
}

/// Create the tap on a new thread, which runs its run loop from then on.
fn start() -> anyhow::Result<()> {
    let (created, result) = mpsc::channel();
    std::thread::Builder::new()
        .name("mouse-tap".into())
        .spawn(move || match create_tap() {
            Ok(tap) => {
                let _ = created.send(Ok(()));
                CFRunLoop::run();
                drop(tap);
            }
            Err(e) => {
                let _ = created.send(Err(e));
            }
        })
        .context("vrrl couldn't start watching the mouse")?;
    result.recv().context("the mouse tap stopped")?
}

fn create_tap() -> anyhow::Result<(CFRetained<CFMachPort>, CFRetained<CFRunLoopSource>)> {
    let mask: CGEventMask = (1 << CGEventType::OtherMouseDown.0) | (1 << CGEventType::OtherMouseUp.0);
    // SAFETY: the callback lives as long as the program and ignores its
    // user info.
    let port = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            mask,
            Some(on_event),
            ptr::null_mut(),
        )
    }
    .context("macOS didn't let vrrl watch the mouse. Allow vrrl in System Settings → Privacy & Security → Accessibility.")?;
    let source = CFMachPort::new_run_loop_source(None, Some(&port), 0).context("macOS didn't make a run loop source for the mouse tap.")?;
    let run_loop = CFRunLoop::current().context("This thread has no run loop.")?;
    // SAFETY: a CoreFoundation constant.
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    TAP.store(CFRetained::as_ptr(&port).as_ptr(), Ordering::Release);
    CGEvent::tap_enable(&port, true);
    Ok((port, source))
}

unsafe extern "C-unwind" fn on_event(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _user_info: *mut c_void,
) -> *mut CGEvent {
    let pass = event.as_ptr();
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        // SAFETY: the tap lives as long as its thread, which is running this.
        if let Some(port) = unsafe { TAP.load(Ordering::Acquire).as_ref() } {
            CGEvent::tap_enable(port, true);
        }
        return pass;
    }
    // SAFETY: macOS passes a live event.
    let event = unsafe { event.as_ref() };
    if CGEvent::integer_value_field(Some(event), CGEventField::EventSourceUserData) == REPLAYED {
        return pass;
    }
    let button = CGEvent::integer_value_field(Some(event), CGEventField::MouseEventButtonNumber);
    if button != WATCHED.load(Ordering::Relaxed) {
        return pass;
    }
    let sink = lock(&SINK).clone();
    if sink.is_some_and(|sink| sink(kind == CGEventType::OtherMouseDown)) {
        ptr::null_mut()
    } else {
        pass
    }
}
