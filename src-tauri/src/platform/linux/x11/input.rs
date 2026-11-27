//! Pasting and showing the desktop on X11: XTest key presses and EWMH.

use anyhow::Context;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, Keycode, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::core::model::SystemAction;
use crate::platform::linux::system;
use crate::platform::{Input, PasteOutcome, System};

const XK_CONTROL_L: u32 = 0xffe3;
const XK_SHIFT_L: u32 = 0xffe1;
const XK_V: u32 = 0x0076;
/// Terminals paste with Ctrl+Shift+V; Ctrl+V means something else there.
const TERMINALS: &[&str] = &[
    "gnome-terminal-server",
    "org.gnome.ptyxis",
    "org.gnome.console",
    "kgx",
    "konsole",
    "xterm",
    "uxterm",
    "urxvt",
    "xfce4-terminal",
    "terminator",
    "tilix",
    "alacritty",
    "kitty",
    "wezterm-gui",
    "org.wezfurlong.wezterm",
    "st",
    "qterminal",
    "lxterminal",
    "mate-terminal",
    "terminology",
];

struct X11 {
    conn: RustConnection,
    root: Window,
}

impl X11 {
    fn connect() -> anyhow::Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        Ok(Self { conn, root })
    }

    fn atom(&self, name: &str) -> anyhow::Result<u32> {
        Ok(self.conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
    }

    fn cardinal(&self, window: Window, property: u32, kind: AtomEnum) -> anyhow::Result<Option<u32>> {
        let reply = self.conn.get_property(false, window, property, kind, 0, 1)?.reply()?;
        Ok(reply.value32().and_then(|mut v| v.next()))
    }

    fn keycode(&self, keysym: u32) -> anyhow::Result<Keycode> {
        let setup = self.conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let mapping = self.conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
        let per_key = usize::from(mapping.keysyms_per_keycode.max(1));
        let index = mapping
            .keysyms
            .chunks(per_key)
            .position(|syms| syms.contains(&keysym))
            .context("The keyboard layout has no key for pasting.")?;
        Ok(min + u8::try_from(index)?)
    }

    fn active_is_terminal(&self) -> anyhow::Result<bool> {
        let active = self.atom("_NET_ACTIVE_WINDOW")?;
        let Some(window) = self.cardinal(self.root, active, AtomEnum::WINDOW)?.filter(|&w| w != 0) else {
            return Ok(false);
        };
        let class = self
            .conn
            .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?
            .reply()?
            .value;
        Ok(is_terminal_class(&class))
    }

    fn press(&self, keys: &[Keycode]) -> anyhow::Result<()> {
        for &key in keys {
            self.conn.xtest_fake_input(KEY_PRESS_EVENT, key, x11rb::CURRENT_TIME, self.root, 0, 0, 0)?;
        }
        for &key in keys.iter().rev() {
            self.conn.xtest_fake_input(KEY_RELEASE_EVENT, key, x11rb::CURRENT_TIME, self.root, 0, 0, 0)?;
        }
        self.conn.sync()?;
        Ok(())
    }
}

/// `WM_CLASS` is "instance\0class\0"; either may name a terminal.
fn is_terminal_class(class: &[u8]) -> bool {
    class
        .split(|&b| b == 0)
        .filter_map(|part| std::str::from_utf8(part).ok())
        .any(|part| TERMINALS.contains(&part.to_lowercase().as_str()))
}

pub struct X11Input;

impl Input for X11Input {
    fn paste(&self) -> anyhow::Result<PasteOutcome> {
        let x11 = X11::connect()?;
        let mut keys = vec![x11.keycode(XK_CONTROL_L)?];
        if x11.active_is_terminal().unwrap_or(false) {
            keys.push(x11.keycode(XK_SHIFT_L)?);
        }
        keys.push(x11.keycode(XK_V)?);
        x11.press(&keys)?;
        Ok(PasteOutcome::Pasted)
    }
}

/// Linux's actions, plus showing the desktop through `_NET_SHOWING_DESKTOP`.
pub struct X11System;

impl System for X11System {
    fn run(&self, action: SystemAction) -> anyhow::Result<()> {
        if action != SystemAction::ShowDesktop {
            return system::run(action);
        }
        let x11 = X11::connect()?;
        let showing = x11.atom("_NET_SHOWING_DESKTOP")?;
        let shown = x11.cardinal(x11.root, showing, AtomEnum::CARDINAL)?.unwrap_or(0);
        let event = ClientMessageEvent::new(32, x11.root, showing, [u32::from(shown == 0), 0, 0, 0, 0]);
        x11.conn.send_event(
            false,
            x11.root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )?;
        x11.conn.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_terminals_by_either_class_part() {
        assert!(is_terminal_class(b"gnome-terminal-server\0Gnome-terminal\0"));
        assert!(is_terminal_class(b"Alacritty\0Alacritty\0"));
        assert!(!is_terminal_class(b"Navigator\0firefox\0"));
    }
}
