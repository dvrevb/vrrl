//! Holding a mouse button on X11: a passive grab of the button on the root
//! window, with only lock keys (Caps Lock, Num Lock) held, so Ctrl+click
//! and the like still reach apps.
//!
//! The grab is synchronous: the pointer waits at each press until vrrl
//! says whether to keep it or replay it to the window under the pointer.
//! Once the wheel opens, vrrl lets the pointer go so the wheel gets its
//! moves, and hears the release through XInput 2 raw events, which arrive
//! whoever has the pointer.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Context;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    Allow, AtomEnum, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ButtonIndex, ConnectionExt as _, EventMask, GrabMode,
    ModMask, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::core::model::MouseButton;
use crate::platform::{HoldSink, MouseHook, lock};

/// The X button numbers.
fn number(button: MouseButton) -> u8 {
    match button {
        MouseButton::Middle => 2,
        MouseButton::Back => 8,
        MouseButton::Forward => 9,
    }
}

/// The modifier states the grab covers: none, or only lock keys.
fn lock_states() -> [ModMask; 4] {
    let none = ModMask::from(0u16);
    [none, ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2]
}

#[derive(Default)]
pub struct X11MouseHook {
    /// Connected when a button is first watched.
    grabber: Mutex<Option<Arc<Grabber>>>,
}

impl X11MouseHook {
    fn connected(&self) -> Option<Arc<Grabber>> {
        lock(&self.grabber).clone()
    }

    /// The grabber, connecting and starting its event thread on first use.
    fn grabber(&self) -> anyhow::Result<Arc<Grabber>> {
        let mut guard = lock(&self.grabber);
        if let Some(grabber) = &*guard {
            return Ok(grabber.clone());
        }
        let grabber = Arc::new(Grabber::connect()?);
        let events = grabber.clone();
        std::thread::Builder::new()
            .name("mouse-grab".into())
            .spawn(move || events.run())
            .context("vrrl couldn't start watching the mouse")?;
        *guard = Some(grabber.clone());
        Ok(grabber)
    }
}

impl MouseHook for X11MouseHook {
    fn watch(&self, button: Option<MouseButton>, sink: HoldSink) -> anyhow::Result<()> {
        let grabber = match (button, self.connected()) {
            (None, None) => return Ok(()),
            (None, Some(grabber)) => grabber,
            (Some(_), _) => self.grabber()?,
        };
        *lock(&grabber.sink) = Some(sink);
        grabber.set_button(button.map_or(0, number))
    }

    fn holding(&self) {
        if let Some(grabber) = self.connected()
            && let Err(e) = grabber.let_pointer_go()
        {
            log::warn!("Couldn't hand the pointer to the wheel: {e:#}");
        }
    }

    fn click(&self, button: MouseButton) -> anyhow::Result<()> {
        self.grabber()?.click(number(button))
    }

    fn fullscreen_in_front(&self) -> bool {
        self.connected().is_some_and(|grabber| {
            grabber
                .fullscreen_in_front()
                .inspect_err(|e| log::warn!("Couldn't tell whether a full-screen app is in front: {e:#}"))
                .unwrap_or(false)
        })
    }
}

struct Grabber {
    conn: RustConnection,
    root: Window,
    /// The grabbed button's number, 0 for none.
    button: AtomicU8,
    sink: Mutex<Option<HoldSink>>,
    net_active_window: u32,
    net_wm_state: u32,
    net_wm_state_fullscreen: u32,
}

impl Grabber {
    fn connect() -> anyhow::Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        // Raw events reach every client, even while another has the
        // pointer, from XInput 2.1 on.
        let version = conn.xinput_xi_query_version(2, 2)?.reply().context("The X server has no XInput 2")?;
        if (version.major_version, version.minor_version) < (2, 1) {
            anyhow::bail!("The X server's XInput is too old ({}.{}).", version.major_version, version.minor_version);
        }
        let atom = |name: &str| -> anyhow::Result<u32> { Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom) };
        let net_active_window = atom("_NET_ACTIVE_WINDOW")?;
        let net_wm_state = atom("_NET_WM_STATE")?;
        let net_wm_state_fullscreen = atom("_NET_WM_STATE_FULLSCREEN")?;
        Ok(Self {
            conn,
            root,
            button: AtomicU8::new(0),
            sink: Mutex::new(None),
            net_active_window,
            net_wm_state,
            net_wm_state_fullscreen,
        })
    }

    fn sink(&self, pressed: bool) -> bool {
        let sink = lock(&self.sink).clone();
        sink.is_some_and(|sink| sink(pressed))
    }

    /// Grab `number` instead of the button grabbed before; 0 grabs none.
    fn set_button(&self, number: u8) -> anyhow::Result<()> {
        let old = self.button.swap(0, Ordering::Relaxed);
        if old != 0 {
            self.ungrab(old)?;
        }
        if number != 0 {
            self.grab(number)?;
            self.button.store(number, Ordering::Relaxed);
        }
        Ok(())
    }

    fn grab(&self, number: u8) -> anyhow::Result<()> {
        for modifiers in lock_states() {
            let grabbed = self
                .conn
                .grab_button(
                    false,
                    self.root,
                    EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE,
                    GrabMode::SYNC,
                    GrabMode::ASYNC,
                    x11rb::NONE,
                    x11rb::NONE,
                    ButtonIndex::from(number),
                    modifiers,
                )?
                .check();
            if grabbed.is_err() {
                let _ = self.ungrab(number);
                anyhow::bail!("Another app already uses this mouse button.");
            }
        }
        Ok(())
    }

    fn ungrab(&self, number: u8) -> anyhow::Result<()> {
        for modifiers in lock_states() {
            self.conn.ungrab_button(ButtonIndex::from(number), self.root, modifiers)?;
        }
        self.conn.flush()?;
        Ok(())
    }

    /// The wheel opened: let the pointer go so the wheel gets its moves, and
    /// listen for the release among the raw events instead.
    fn let_pointer_go(&self) -> anyhow::Result<()> {
        self.raw_releases(true)?;
        self.conn.ungrab_pointer(x11rb::CURRENT_TIME)?;
        self.conn.flush()?;
        Ok(())
    }

    fn raw_releases(&self, on: bool) -> anyhow::Result<()> {
        let mask = if on {
            xinput::XIEventMask::RAW_BUTTON_RELEASE
        } else {
            xinput::XIEventMask::from(0u32)
        };
        self.conn.xinput_xi_select_events(
            self.root,
            &[xinput::EventMask {
                deviceid: xinput::Device::ALL_MASTER.into(),
                mask: vec![mask],
            }],
        )?;
        self.conn.flush()?;
        Ok(())
    }

    /// Click `number` for the app under the pointer, without the grab
    /// catching it.
    fn click(&self, number: u8) -> anyhow::Result<()> {
        self.ungrab(number)?;
        let clicked = (|| -> anyhow::Result<()> {
            for kind in [BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT] {
                self.conn
                    .xtest_fake_input(kind, number, x11rb::CURRENT_TIME, self.root, 0, 0, 0)?;
            }
            // Processed before the grab comes back.
            self.conn.sync()?;
            Ok(())
        })();
        let regrabbed = if self.button.load(Ordering::Relaxed) == number {
            self.grab(number)
        } else {
            Ok(())
        };
        clicked.and(regrabbed)
    }

    fn fullscreen_in_front(&self) -> anyhow::Result<bool> {
        let active = self
            .conn
            .get_property(false, self.root, self.net_active_window, AtomEnum::WINDOW, 0, 1)?
            .reply()?;
        let Some(window) = active.value32().and_then(|mut v| v.next()).filter(|&w| w != 0) else {
            return Ok(false);
        };
        let state = self
            .conn
            .get_property(false, window, self.net_wm_state, AtomEnum::ATOM, 0, 64)?
            .reply()?;
        Ok(state
            .value32()
            .is_some_and(|mut atoms| atoms.any(|a| a == self.net_wm_state_fullscreen)))
    }

    fn run(&self) {
        loop {
            let event = match self.conn.wait_for_event() {
                Ok(event) => event,
                Err(e) => {
                    log::warn!("Stopped watching the mouse: {e}");
                    return;
                }
            };
            let watched = self.button.load(Ordering::Relaxed);
            if watched == 0 {
                continue;
            }
            match event {
                Event::ButtonPress(press) if press.detail == watched => {
                    let mode = if self.sink(true) {
                        Allow::ASYNC_POINTER
                    } else {
                        Allow::REPLAY_POINTER
                    };
                    let allowed = self.conn.allow_events(mode, press.time).map(|_| ());
                    if let Err(e) = allowed.and_then(|()| self.conn.flush()) {
                        log::warn!("Couldn't let the mouse button go: {e}");
                    }
                }
                Event::ButtonRelease(release) if release.detail == watched => {
                    self.sink(false);
                }
                Event::XinputRawButtonRelease(release) if release.detail == u32::from(watched) => {
                    if let Err(e) = self.raw_releases(false) {
                        log::warn!("Couldn't stop listening for raw mouse events: {e:#}");
                    }
                    self.sink(false);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_x_button_numbers() {
        assert_eq!(number(MouseButton::Middle), 2);
        assert_eq!(number(MouseButton::Back), 8);
        assert_eq!(number(MouseButton::Forward), 9);
    }

    #[test]
    fn grabs_with_lock_keys_only() {
        let states = lock_states().map(u16::from);
        assert_eq!(states, [0, u16::from(ModMask::LOCK), u16::from(ModMask::M2), u16::from(ModMask::LOCK | ModMask::M2)]);
    }
}
