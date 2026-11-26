//! Wheel window and focus handling on X11, through EWMH `_NET_ACTIVE_WINDOW`.

use std::sync::Mutex;

use tauri::{AppHandle, WebviewWindow};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, Window};
use x11rb::rust_connection::RustConnection;

use crate::platform::common;
use crate::platform::{FocusToken, Overlay, OverlayContext, lock};

/// Source indication "pager": window managers apply less focus-stealing
/// prevention to it than to a normal application request.
const SOURCE_PAGER: u32 = 2;

#[derive(Default)]
pub struct X11Overlay {
    /// Opened on first use and dropped after an error so the next call reconnects.
    x11: Mutex<Option<X11>>,
}

struct X11 {
    conn: RustConnection,
    root: Window,
    net_active_window: u32,
}

impl X11 {
    fn connect() -> anyhow::Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        let net_active_window = conn.intern_atom(false, b"_NET_ACTIVE_WINDOW")?.reply()?.atom;
        Ok(Self {
            conn,
            root,
            net_active_window,
        })
    }

    fn active_window(&self) -> anyhow::Result<Option<Window>> {
        let reply = self
            .conn
            .get_property(false, self.root, self.net_active_window, AtomEnum::WINDOW, 0, 1)?
            .reply()?;
        Ok(reply.value32().and_then(|mut v| v.next()).filter(|&w| w != 0))
    }

    fn activate(&self, window: Window) -> anyhow::Result<()> {
        let event = ClientMessageEvent::new(
            32,
            window,
            self.net_active_window,
            [SOURCE_PAGER, x11rb::CURRENT_TIME, 0, 0, 0],
        );
        self.conn.send_event(
            false,
            self.root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )?;
        self.conn.flush()?;
        Ok(())
    }
}

impl X11Overlay {
    fn with<T>(&self, f: impl FnOnce(&X11) -> anyhow::Result<T>) -> anyhow::Result<T> {
        let mut guard = lock(&self.x11);
        if guard.is_none() {
            *guard = Some(X11::connect()?);
        }
        let result = f(guard.as_ref().expect("connected above"));
        if result.is_err() {
            *guard = None;
        }
        result
    }
}

impl Overlay for X11Overlay {
    fn capture(&self, app: &AppHandle) -> OverlayContext {
        let (cursor, monitor) = common::cursor_and_monitor(app);
        let prev_focus = self
            .with(X11::active_window)
            .inspect_err(|e| log::warn!("Couldn't read _NET_ACTIVE_WINDOW: {e:#}"))
            .ok()
            .flatten()
            .map(|w| FocusToken(u64::from(w)));
        OverlayContext {
            cursor,
            monitor,
            prev_focus,
        }
    }

    fn prepare_wheel(&self, _window: &WebviewWindow) -> anyhow::Result<()> {
        Ok(())
    }

    fn show_wheel(&self, window: &WebviewWindow, ctx: &OverlayContext) -> anyhow::Result<()> {
        common::show_covering(window, ctx.monitor)
    }

    fn restore_focus(&self, token: FocusToken) {
        let Ok(window) = Window::try_from(token.0) else {
            return;
        };
        if let Err(e) = self.with(|x| x.activate(window)) {
            log::warn!("Couldn't restore focus to window {window:#x}: {e:#}");
        }
    }
}
