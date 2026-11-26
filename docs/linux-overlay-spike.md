# Linux overlay spike

Milestone 1 asks whether the wheel overlay can work on Linux before the rest
is built on it. So far it has only run in WSLg (WSL's built-in Wayland
compositor, with XWayland), on 2026-11-26. WSLg isn't a real GNOME or KDE
desktop, so the questions below that depend on the desktop stay open until
milestone 8 runs on real Linux.

## Settled in WSLg

- The Linux code (common, X11, Wayland) compiles. Clippy is clean, and the
  tests pass: 14, including session detection and portal trigger conversion.
- vrrl starts, detects a Wayland session and logs `Linux (Wayland)`.
- With no GlobalShortcuts portal, it falls back to "external" mode and logs
  that the user should bind `vrrl --open`.
- `vrrl --open` from a second launch is forwarded by the single-instance
  plugin, and the running instance opens the wheel. The second launch exits
  straight away.
- The wheel window appears.

## Still open (needs a real desktop, milestone 8)

| Question | Where to check |
|---|---|
| Is the fullscreen overlay transparent? Test with `WEBKIT_DISABLE_DMABUF_RENDERER=1` too on NVIDIA. | GNOME Wayland, KDE Wayland, X11 with a compositor |
| Does the GlobalShortcuts portal show its binding dialog, and does the bound key open the wheel? | KDE Plasma 5.27+, GNOME 48+ |
| Does the overlay get keyboard focus (Esc works), or does GNOME show "vrrl is ready" instead? If so, pass the portal's activation token (from `Activated::options()`) or `XDG_ACTIVATION_TOKEN`. | GNOME Wayland |
| Does the wheel appear at the pointer (hub says `pointer`) rather than the center fallback? | Any Wayland desktop |
| X11: does it open at the cursor on each monitor, and does Esc return focus to the previous window (`_NET_ACTIVE_WINDOW`)? | Any X11 session |
| Is the tray icon visible? | GNOME needs the AppIndicator extension; KDE shows it |

## How to run it

On a Linux desktop with the Tauri prerequisites installed (see the plan's
Step 0):

```
npm install
npm run tauri dev
```

In a second terminal, `./src-tauri/target/debug/vrrl --open` opens the wheel.
In dev builds the hub says how the wheel was placed: `cursor`, `pointer` or
`center`.
