# vrrl

A revolver-style radial launcher for Windows, macOS and Linux. Press a
shortcut and a revolver cylinder spins in under the pointer. Each chamber is
a category or an item. Aim at a chamber and it opens a smaller cylinder,
or runs what it holds: a website, an app, a file, a script, a snippet, a
system action, or a password from an encrypted vault.

vrrl lives in the tray, draws nothing until it's called, and is built with
[Tauri 2](https://tauri.app) (Rust) and [Svelte 5](https://svelte.dev) on
plain Vite.

```
                    ◉                      ◉  a cartridge: an item, its icon in the primer
              ◉           ◉                ○  a bare bore: an empty chamber
                                           ▸  engraved on the rim: this chamber opens a wheel
           ◉      ( hub )      ○
                                           hub: names what you aim at; on the
              ◉           ◉                     first wheel, a click opens Settings
                    ◉
```

---

## Contents

- [Quick start](#quick-start)
  - [Requirements](#requirements)
  - [Install](#install)
  - [Run](#run)
  - [Build an installer](#build-an-installer)
  - [Use it](#use-it)
- [Features at a glance](#features-at-a-glance)
- [Project structure at a glance](#project-structure-at-a-glance)
- [Status](#status)
- **In detail**
  - [Architecture](#architecture)
  - [The platform layer](#the-platform-layer)
  - [The wheel](#the-wheel)
  - [Running items](#running-items)
  - [Config](#config)
  - [The vault](#the-vault)
  - [Settings](#settings)
  - [Process, tray and command line](#process-tray-and-command-line)
  - [Security model](#security-model)
  - [Frontend](#frontend)
  - [Design](#design)
  - [Testing and checks](#testing-and-checks)
  - [Known limits](#known-limits)
  - [Contributing](#contributing)

---

## Quick start

### Requirements

| | Needed |
|---|---|
| All systems | [Node.js](https://nodejs.org) 20.19+ or 22.12+ (Vite 8), npm, and [Rust](https://rustup.rs) stable 1.88 or newer (edition 2024) |
| Windows 10 (1803+) / 11 | Visual Studio Build Tools with **Desktop development with C++**, and the MSVC toolchain: `rustup default stable-msvc`. WebView2 ships with Windows 11; on Windows 10 install the Evergreen runtime if it's missing. |
| Linux (Debian/Ubuntu 22.04+) | `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` |
| Linux (Fedora 36+) | `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel libxdo-devel` and `sudo dnf group install development-tools` |
| macOS 10.15+ | `xcode-select --install` |

Windows is the platform vrrl is developed and verified on. The Linux and
macOS code is written behind the same interfaces and gets its own bring-up
milestone (see [Status](#status)).

### Install

```sh
git clone <this repository> vrrl
cd vrrl
npm install
```

`npm install` fetches the frontend dependencies. The Rust dependencies are
fetched by Cargo on the first build.

### Run

```sh
npm run tauri dev
```

This starts Vite on `http://127.0.0.1:1420`, builds the Rust side, and runs
vrrl. Rust logs go to the terminal, and Rust files rebuild when they change.
No window appears: vrrl starts in the tray.

- Press **Ctrl+Alt+Space** (**⇧⌘Space** on macOS) to open the wheel.
- Open **Settings** from the tray icon, or from the wheel's hub.

To look at the UI without the app, run the frontend alone in a browser.
Every call to Rust is then answered with fixture data:

```sh
npm run dev
# http://127.0.0.1:1420/                 the wheel
# http://127.0.0.1:1420/settings.html    Settings
```

See [Browser preview](#browser-preview) for the URL parameters that set up
a state to look at.

### Build an installer

```sh
npm run tauri build
```

The bundles land in `src-tauri/target/release/bundle/`: an NSIS installer
on Windows (`nsis/vrrl_<version>_x64-setup.exe`, about 2.4 MB), `.deb`,
`.rpm` and AppImage on Linux, `.app` and `.dmg` on macOS. The release
profile is tuned for size (`opt-level = "s"`, LTO, one codegen unit,
`panic = "abort"`, stripped). `npm run tauri bundle` packages an existing
release build again without rebuilding it.

**The Windows installer.** `tauri.windows.conf.json` builds only the NSIS
installer (an MSI would need WiX, and administrator rights to install).
The first build downloads NSIS into Tauri's tools folder.
- It installs for you alone, into `%LOCALAPPDATA%\vrrl`, without asking
  for administrator rights. It adds a Start menu shortcut, and a desktop
  one unless you untick it on the last page. A running vrrl is closed
  first.
- Uninstalling (Windows Settings → Apps) removes the app, its shortcuts
  and the "Start at sign-in" entry, including the on/off state Windows
  keeps for it (`installer-hooks.nsh`).
- Your items and the vault stay in `%APPDATA%\com.vrrl.launcher`, unless
  you tick "Delete the application data" in the uninstaller, which deletes
  the vault too.
- To update, run a new installer over the installed vrrl; there's no need
  to uninstall first. For the same version (`version` in
  `tauri.conf.json`) it offers "Add/Reinstall components": keep that. For
  a newer one it suggests "Uninstall before installing": choose "Do not
  uninstall" instead. Both replace the app in place and keep your items,
  the vault and "Start at sign-in". Uninstalling first works too, but
  leave "Delete the application data" unticked, and turn "Start at
  sign-in" back on afterwards, since the uninstall removes it.
- `npm run tauri dev` uses the same folders, so the installed app opens
  with the items you made while developing. "Start at sign-in" starts
  whichever `vrrl.exe` turned it on: if a development build did, turn it
  off and on again in the installed app.

**Keep your user folder out of the build.** Rust writes source paths into
the binary for its error messages, and the paths of downloaded crates
start with your user folder (`C:\Users\<you>\.cargo\registry\…`), so a
build you share carries your Windows user name. To have them start with
`~` instead, create `.cargo/config.toml` in the vrrl folder:

```toml
[build]
rustflags = ["--remap-path-prefix", 'C:\Users\<you>=~']
```

Then add the line `/.cargo/config.toml` to `.git/info/exclude`, which
stays on your PC, so your user name never reaches the repository. (Your
own `%USERPROFILE%\.cargo\config.toml` works too, for every Rust project.)
The next build recompiles everything once. To check, search the binary for
your user name: `rg -a -c "<you>" src-tauri/target/release/vrrl.exe`
prints nothing when it's gone.

To check a build on VirusTotal without sharing it, search for its hash
(`certutil -hashfile <file> SHA256`) instead of uploading it: uploaded
files go to the antivirus vendors, and VirusTotal's paying customers can
download them.

**Signing (Windows).** The builds aren't signed yet, so SmartScreen says
"Windows protected your PC" (More info → Run anyway). That's fine on your
own PC; it matters only once vrrl is shared. To sign, get a code-signing
certificate and tell Tauri about it in `tauri.windows.conf.json`
(`bundle.windows.certificateThumbprint`, or `signCommand` for a cloud
signing service, plus a `timestampUrl`); `tauri build` then signs
`vrrl.exe`, the installer and the uninstaller with Microsoft's `signtool`.
Ways to get one:
- **Certum Open Source Developer**: the cheapest paid route for an
  individual, if the repository is public.
- **Azure Trusted Signing**: about $10 a month, open only in some
  countries.
- **A certificate authority** (Sectigo, SSL.com, DigiCert): roughly
  $100–500 a year.
- **SignPath Foundation**: free for open source, but signs builds made on
  GitHub Actions.

Since 2023 the key must live on a hardware token or in the issuer's cloud,
not in a file. Even signed, SmartScreen may warn until downloads build the
publisher's reputation. A self-signed certificate only helps for testing.
Prices and eligibility change, so check the current offers.

Unsigned, the installer is also flagged by a few antivirus engines that
judge files by machine learning (on 2026-11-30: Arctic Wolf, DeepInstinct
and SecureAge on VirusTotal). They see a new, unsigned NSIS installer
for an app that hooks the mouse, sends key presses, reads the clipboard
and starts at sign-in, which is also what spyware does. These are false
positives; each vendor has a form to report one. Signing, and the
reputation it builds, is what makes them go away.

### Use it

| To | Do |
|---|---|
| Open the wheel | Press the shortcut, or run `vrrl --open` |
| Open it with the mouse | Hold the button chosen in Settings → General, then let go over an item to run it |
| Pick a chamber | Point at it (the angle picks it), or press 1–9, or the arrow keys |
| Open a group | Rest on it for a moment, or click it, or press Enter |
| Run an item | Click it, or press Enter or Space |
| Turn a wheel with more than 8 items | Scroll, or arrow past either end |
| Go up a level | Backspace |
| Close | Esc, or click empty space |
| Copy a password | Click it (the wheel asks for the master password if the vault is locked) |
| Copy a password's user name | Right-click it, or Shift+Enter |
| Open Settings | Click the first wheel's hub, use the tray menu, or run `vrrl --settings` |

Sleep, Restart, Shut down and Empty trash run only on a second click (or key
press) on the same chamber.

---

## Features at a glance

- **A wheel at the pointer.** A revolver cylinder opens where the pointer
  is, on the monitor it's on. Groups open smaller cylinders beside their
  chamber, as deep as you nest them, turning away from screen edges and from
  each other.
- **Or hold a mouse button.** Choose the middle, Back or Forward button:
  hold it to open the wheel, and let go over an item to run it. A quick
  click still reaches the app under the pointer.
- **Muscle memory first.** A chamber's position never shifts as a group
  grows to six. The pointer's angle picks it, and number keys pick it too.
- **Eight item types:**
  - group
  - website (in the default or a chosen browser)
  - app (with arguments and a start folder)
  - file or folder
  - script (PowerShell, pwsh, cmd, sh, bash, zsh; a command or a file; hidden or in a window)
  - snippet (pasted into the app you were in, or copied)
  - system action
  - password
- **15 system actions:**
  - lock, sleep, restart, shut down
  - play/pause, next and previous track
  - mute, volume up and down
  - screenshot, show desktop, task manager
  - empty trash, dark mode toggle
- **App and website icons.** App items show the app's own icon, websites
  their site's icon (fetched from the site, kept for a month, and switched
  off with one checkbox). Settings has an app picker that lists installed
  apps.
- **Optional clicks** as a cylinder locks into place, as one turns, and as
  you choose an item.
- **A password vault.**
  - One encrypted file, using Argon2id and AES-256-GCM.
  - Copying a password keeps it out of clipboard history and clears it again after 20 s.
  - The vault locks after 15 minutes without use, when you lock the computer, and when it sleeps.
- **Settings.**
  - A tree editor with drag and drop. Dropped files become items.
  - Per-item forms, and a live preview of the cylinder you're editing.
  - Per-system visibility, so one config works on every machine.
  - The shortcut, start at sign-in, and the vault.
- **Safe by default.**
  - Edits go to a draft until you save.
  - A broken config is kept aside, never overwritten.
  - Failures after the wheel has closed become notifications.
- **Light.**
  - No CPU use while hidden, and on Windows the hidden wheel's webview asks
    for low memory.
  - No UI library, and a strict content security policy.
  - Per-window permissions.
- **Cross-platform by construction.** All OS code sits behind traits in one
  folder. The rest of the app never asks which OS it's on.

---

## Project structure at a glance

```
vrrl/
├── index.html                  the wheel window's page
├── settings.html               the Settings window's page
├── package.json, vite.config.ts, tsconfig.json
├── src/                        frontend (Svelte 5 + TypeScript)
│   ├── shared/                 types mirrored from Rust, api.ts (the only Tauri caller), fixtures
│   ├── wheel/                  the overlay: Wheel, Cylinder, UnlockPlate, intent, geometry, placement
│   └── settings/               the Settings window: tree editor, item form, vault and general tabs
├── src-tauri/                  backend (Rust, Tauri 2)
│   ├── Cargo.toml, build.rs, tauri.conf.json
│   ├── capabilities/           which window may call which command
│   ├── permissions/            generated per-command permissions
│   ├── icons/
│   └── src/
│       ├── lib.rs              builder, plugins, setup, run loop
│       ├── commands.rs         every #[tauri::command]
│       ├── wheel.rs            the wheel window: create, open, hide, focus
│       ├── settings_window.rs  the Settings window, created on demand
│       ├── tray.rs             tray icon and menu
│       ├── actions.rs          running items in the background, app and site icon caches, notifications
│       ├── passwords.rs        the vault in the running app: timers, events, clipboard
│       ├── mouse_hold.rs       holding a mouse button to open the wheel
│       ├── core/               platform-independent logic (no OS code)
│       └── platform/           every line of OS-specific code
│           ├── mod.rs          the traits and the Platform struct
│           ├── windows/        Win32, COM, WinRT
│           ├── macos/          AppKit, Core Graphics (built in milestone 9)
│           ├── linux/          shared by both sessions; x11/ and wayland/ for what differs
│           └── fake.rs         a recording double for tests
├── docs/                       design notes, performance measurements, the Linux overlay spike
└── CLAUDE.md                   working notes for contributors and coding agents
```

---

## Status

vrrl is built in milestones. Milestones 2–7 are done when they work on
Windows. Linux and macOS code is written alongside them, then built and
verified in milestones 8 and 9.

| # | Milestone | State |
|---|---|---|
| 1 | Shell and platform layer: tray, single instance, CLI, autostart, hidden overlay, Linux overlay spike | Done |
| 2 | Wheel UI: cylinders, nesting, spin, keyboard, edge flipping | Done |
| 3 | Config and Settings: tree editor, forms, atomic save, per-OS defaults | Done |
| 4 | Actions: launching, scripts, system actions, snippets, app picker and icons | Done |
| 5 | Vault: encrypted passwords, auto-lock, sensitive clipboard, unlock in the wheel | Done |
| 6 | Mouse-hold trigger: hold a mouse button to open, release to run | Done |
| 7 | Polish: website icons, low memory while hidden, sound, measurements | Done |
| 8 | Linux bring-up (X11 and Wayland) | Planned; code exists and builds in WSL |
| 9 | macOS bring-up on a real Mac | Planned; code exists, not yet compiled |

---

# In detail

## Architecture

```mermaid
flowchart TB
    subgraph FE["Frontend: Svelte 5 + TypeScript (src/)"]
        W["Wheel window<br/>src/wheel"]
        S["Settings window<br/>src/settings"]
        API["src/shared/api.ts<br/>the only module that calls Tauri"]
    end

    subgraph RS["Rust: src-tauri/src"]
        CMD["commands.rs<br/>the command surface"]
        APP["lib.rs, wheel.rs, settings_window.rs, tray.rs,<br/>actions.rs, passwords.rs, mouse_hold.rs"]
        CORE["core/<br/>model, config, defaults, executor, clipboard,<br/>vault, geometry, cli, triggers, hold"]
        TR["platform/mod.rs<br/>traits and the Platform struct"]
    end

    subgraph OS["platform/ implementations"]
        WIN["windows/"]
        MAC["macos/"]
        LIN["linux/ (shared)"]
        X11["linux/x11/"]
        WL["linux/wayland/"]
        FAKE["fake.rs (tests)"]
    end

    W --> API
    S --> API
    API -- "invoke, events" --> CMD
    CMD --> APP
    CMD --> CORE
    APP --> CORE
    APP --> TR
    CORE --> TR
    TR --> WIN
    TR --> MAC
    TR --> X11
    TR --> WL
    TR --> FAKE
    X11 --> LIN
    WL --> LIN
```

The layering has one rule that everything else follows: **only
`src-tauri/src/platform/` may know which OS it's on.**

- `#[cfg(windows | unix | target_os = …)]` appears only under `platform/`
  and in `Cargo.toml`'s target dependency tables.
- `core/`, `commands.rs`, the window modules and the whole frontend never
  branch on the OS.
- The frontend learns what the system can do only from `PlatformInfo`
  (`get_platform_info`), never from `navigator.platform` or an OS plugin.

Two checks enforce this, and both must print nothing:

```sh
rg "cfg\((windows|unix|target_os)" ./src-tauri/src --glob '!**/platform/**'
rg "navigator\.(platform|userAgent)|plugin-os" ./src
```

`core/` is pure logic that's tested against `platform/fake.rs`, so it runs
the same tests on any machine.

## The platform layer

### Choosing the platform

```mermaid
flowchart LR
    D["platform::detect()"] --> C{"compiled for"}
    C -- Windows --> WIN["windows::platform()"]
    C -- macOS --> MAC["macos::platform()"]
    C -- Linux --> L{"XDG_SESSION_TYPE,<br/>else WAYLAND_DISPLAY"}
    L -- x11 --> X11["linux::x11::platform()"]
    L -- wayland --> WL["linux::wayland::platform()"]
```

- The OS is chosen at compile time.
- On Linux, the *session* type decides at runtime, not the GTK backend.
  Under Wayland, X11 grabs made through XWayland aren't global, so XWayland
  doesn't count as X11.

`detect()` builds one `Platform` value at startup. It holds the trait
objects below and some per-OS data:
- modifier labels (Ctrl/Alt or ⌃⌥⇧⌘)
- the default shortcut
- the paste key's name
- the app picker's title
- the shells scripts can use
- the system actions this system supports

### The traits

| Trait | What it does |
|---|---|
| `Overlay` | Read the cursor, its monitor and the focused window before the wheel takes focus; set the wheel window's flags; show it on the right monitor; give focus back. |
| `Hotkey` | Bind the wheel's shortcut. `Native` (vrrl binds it), `Portal` (the desktop's GlobalShortcuts portal binds it) or `External` (the user binds `vrrl --open`). |
| `Storage` | Read files and replace them atomically: write a temp file, sync, rename. Owner-only on Unix. |
| `Launcher` | Open URLs, files and folders, apps, scripts; list installed apps; app icons; the first run's default apps. |
| `System` | Run a system or media action. |
| `Clipboard` | Read and write text; copy a password with the "don't keep this" markers; clear; a change counter where the OS has one. |
| `Input` | Paste into the focused app: `Pasted`, or `CopiedOnly` where the system doesn't allow it. |
| `Notifier` | Desktop notifications, for what happens after the wheel has closed. |
| `Web` | Fetch a small file from a website (its icon), following redirects, with a size limit and a timeout. |
| `SessionWatcher` | Report the session locking and the computer going to sleep, so the vault can lock. |
| `MouseHook` | Watch the button chosen for the wheel and hold back the presses it's asked to; pass a quick click on to the app; tell whether a full-screen app is in front. `Platform.mouse_hook` is `None` on Wayland. |

Trait methods return `anyhow::Result` with messages meant for the user
("The system cannot find the file specified"); the caller adds what was
being done ("Couldn't open GitHub").

### What each system uses

| | Windows | macOS | Linux X11 | Linux Wayland |
|---|---|---|---|---|
| Wheel window | transparent, topmost, no taskbar entry | transparent (private API), Accessory policy, above full-screen apps | transparent (needs a compositor), always on top | transparent full-screen window on the focused output |
| Cursor and monitor | Tauri cursor and monitor APIs | same | same | unknown until the first pointer event |
| Focus save and restore | `GetForegroundWindow` / `SetForegroundWindow` | frontmost app / `activate` | `_NET_ACTIVE_WINDOW` | left to the compositor |
| Shortcut | global-shortcut plugin | global-shortcut plugin | global-shortcut plugin | GlobalShortcuts portal, else `vrrl --open` |
| Open things | `ShellExecuteExW` | `open`, `open -a` | `xdg-open`, `.desktop` `Exec` | same as X11 |
| Installed apps | `FOLDERID_AppsFolder` (Start menu, Store apps) | `.app` bundles in the Applications folders | `.desktop` files in XDG, Flatpak and Snap folders | same as X11 |
| App icons | `IShellItemImageFactory` → PNG | `NSWorkspace` icon | icon theme lookup (PNG/SVG) | same as X11 |
| Website icons | WinHTTP, with the system's proxy settings | `curl` | `curl` | same as X11 |
| Hidden wheel | WebView2 memory target set to low | nothing extra | nothing extra | nothing extra |
| Paste | `SendInput` Ctrl+V | `CGEventPost` ⌘V (Accessibility) | XTest Ctrl+V, Ctrl+Shift+V in terminals | not allowed: copy only |
| Password copy | plus `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` = 0, `CanUploadToCloudClipboard` = 0 | `CurrentHostOnly`, plus nspasteboard.org concealed and transient types | `x-kde-passwordManagerHint: secret` | same as X11 |
| Session lock, sleep | hidden window: `WTSRegisterSessionNotification`, `WM_POWERBROADCAST` | `com.apple.screenIsLocked`, `NSWorkspaceWillSleepNotification` | logind `Lock`, `LockedHint`, `PrepareForSleep` | same as X11 |
| Notifications | WinRT toasts | `osascript` `display notification` | `org.freedesktop.Notifications` | same as X11 |
| Mouse hold | low-level mouse hook (`WH_MOUSE_LL`) on its own thread, installed only while a button is chosen; clicks passed on with `SendInput`, marked in `dwExtraInfo` | event tap on its own run loop (Accessibility); clicks posted with a marker in `EventSourceUserData` | synchronous passive grab on the root window; clicks passed on with XTest; the release heard through XInput 2 raw events once the wheel has the pointer | not available |
| Full-screen app in front | `SHQueryUserNotificationState` | a window of the frontmost app covering a display | `_NET_WM_STATE_FULLSCREEN` on the active window | not needed |

D-Bus on Linux goes through `ashpd`'s re-exported zbus 5, the same version
Tauri's Linux stack uses.

## The wheel

### Its life cycle

The wheel window is created hidden at startup, so opening it is instant:
- transparent and undecorated
- always on top, with no taskbar entry

The sequence below shows one open, from the shortcut to the item running.

```mermaid
sequenceDiagram
    actor U as User
    participant OS
    participant R as Rust (wheel.rs)
    participant P as Platform
    participant WV as Wheel webview
    participant A as actions.rs (thread)

    U->>OS: presses the shortcut
    OS->>R: hotkey trigger (unless paused from the tray)
    R->>P: Overlay.capture(): cursor, monitor, focused window
    R->>P: Overlay.show_wheel(): size to that monitor, show, focus
    R->>WV: event wheel://open with the cursor in CSS pixels
    WV->>WV: place the cylinder, spin it in
    U->>WV: aims and clicks
    WV->>R: execute(id)
    R->>R: hide the wheel
    R->>P: Overlay.restore_focus(): back to the previous app
    R->>A: run the item on its own thread
    A->>P: Launcher / System / Clipboard / Input
    A-->>U: a notification if it failed
```

- **Placement.** The wheel goes at the cursor position from Rust. If that's
  unknown (Wayland), it goes at the first pointer event, or at the screen
  center after 50 ms.
- **Closing.** Esc or a click on empty space hides the wheel and restores
  focus. Losing focus hides it without moving focus, since the user already
  put it somewhere.
- **Settings changes.** Saving in Settings sends the new tree to the wheel
  (`wheel://tree`), so the next open uses it.
- **Sound.** With Settings → General → Sound on, `wheel://open` says so,
  and the page plays clicks made with Web Audio (`src/shared/sound.ts`):
  - the wheel locking into place, 195 ms in, at the spin-in's overshoot;
  - a sub-wheel locking in, softer, 150 ms in;
  - a tick each time a cylinder turns;
  - the hammer as an item is chosen.

  Under reduced motion the locks play as the fade ends. `src/wheel/sounds.ts`
  tells which from the open cylinders (a new key opened, a moved turn
  count turned). The audio context is suspended again 300 ms after the
  last sound asked for, so a hidden wheel holds no audio stream open.
- **An easter egg** waits in the cylinders' hubs; `docs/wheel-design.md`
  gives it away.
- **While hidden.** On Windows, hiding the wheel sets its WebView2 memory
  target to low, and showing it sets it back to normal first.

### Opening by holding a mouse button

Settings → General can choose the middle, Back or Forward button. The
platform's `MouseHook` reports its presses and releases on a thread of its
own, and `core/hold.rs` tells a quick click from a hold:

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Pressed: button down (held back from apps)
    Idle --> Idle: button down while paused, behind a full-screen app, or with the wheel open (left to the app)
    Pressed --> Idle: let go within the hold time (the click goes on to the app)
    Pressed --> Holding: still down after the hold time, 250 ms by default (the wheel opens at the pointer)
    Holding --> Idle: let go (the wheel chooses what's under the pointer)
```

- **Quick, then slow.** The hook has to answer at once whether to hold an
  event back (Windows drops a hook that keeps the mouse waiting). So the
  sink only asks the detector and hands everything else to a timer thread
  in `mouse_hold.rs`. The timer thread sleeps until a press, opens the
  wheel when the hold time is up, and passes quick clicks on.
- **Letting go.** The page never sees the button, so Rust sends
  `wheel://release`, and `release` in `intent.ts` acts where the pointer
  is:
  - Over a chamber, it chooses it as a click would: an item runs, a group
    opens, Shut down and the like ask for a second click, and a locked
    password asks for the master password.
  - Over a hub, or before the pointer has moved, the wheel stays open for
    clicking.
  - Outside the wheel, it closes.
- **Left to the app.** While triggers are paused from the tray, while a
  full-screen app is in front (if that setting is on), and while the wheel
  is already open, the button works as if vrrl weren't there.

### Geometry

| | Value |
|---|---|
| Root radius | 150 px |
| Sub-wheels | 75% of the root at every depth |
| Hub | 30% of a wheel's radius |
| Chambers | 6 for up to six items; 7 or 8 when needed; 8 that turn beyond that |
| Reach | Angle selection works up to 1.9× a wheel's radius; a click beyond is empty space |
| Sub-wheel placement | Outward along the chamber's direction; near a screen edge or another wheel it turns toward the screen center in 15° steps |

Unused chambers stay as bare bores, so an item's position never moves as a
group grows to six.

### Aiming

The interaction logic is a set of pure functions over an `Intent`
(`src/wheel/intent.ts`). Each takes the time as an argument and returns
effects (`execute`, `copySecret`, `copyUsername`, `close`, `openSettings`,
`schedule`), so all of it is unit-tested without a DOM or timers.

```mermaid
stateDiagram-v2
    [*] --> Hub: the wheel opens
    Hub --> Chamber: pointer angle, arrows, 1-9
    Chamber --> Waiting: rests on a group
    Waiting --> SubWheel: after 120 ms
    SubWheel --> Chamber: aims inside it
    Chamber --> Armed: Sleep, Restart, Shut down, Empty trash
    Armed --> Runs: chosen again
    Armed --> Chamber: aims elsewhere
    Chamber --> Runs: click, Enter, Space
    Chamber --> Asks: a password while the vault is locked
    Asks --> Copies: right master password
    Asks --> Chamber: Esc or a click elsewhere
    Runs --> [*]
    Copies --> [*]
```

- **Hover delay.** A group's sub-wheel opens after the pointer rests on it
  for 120 ms.
- **Heading for a sub-wheel.** A sub-wheel that turned away from an edge
  can sit in line with another chamber. While the pointer heads for it
  (inside the cone from where it left the opening chamber) and keeps closing
  in, other chambers don't take the aim. If it stops for 250 ms on the way,
  the chamber under it does. A click always acts on what's under it.
- **Scrolling** turns a cylinder that holds more than 8 items, one chamber
  per 50 px of accumulated scroll. Trackpad inertia and high-resolution
  wheels therefore don't skip chambers.
- **Keyboard:**
  - 1–9 picks a chamber.
  - The arrows move between chambers, turning a full cylinder past either end.
  - Enter or Space runs or opens.
  - Backspace goes up a level, and Esc closes.

### Asking for the master password

A hub is too small for a text field: 90 px across on the root, 67 px on a
sub-wheel. When a locked password is chosen, the wheel holds still and a
steel plate appears beside the cylinder that holds it:
- under it if there's room,
- else over it,
- else to its right or left.

The first position that's on screen and clear of every other open cylinder
wins (`src/wheel/unlock.ts`). Enter unlocks the vault and copies the
password; Esc or a click elsewhere puts the plate away. Without a vault, the
plate offers **Set up the vault**, which opens Settings on the Vault tab.

### Icons

A chamber shows, first to last: the glyph picked in Settings, the item's
own icon, a glyph chosen by its kind, or the first letter of its name.

- **Apps.** `app_icon(path)` asks the platform for the app's icon, rendered
  at 96 px, drawn over the brass head.
- **Websites.** `site_icon(address)` returns the site's `/favicon.ico`,
  drawn inside the primer like a glyph, since favicons are made for 16–32 px
  (`core/site_icon.rs`):
  - Rust asks only about sites that a saved website item is on. An address
    still being typed in Settings, or one the webview names on its own,
    gets nothing, and Settings asks again after each save.
  - The answer must start like a PNG, ICO, GIF, JPEG or WebP image and be at
    most 256 KB, whatever the server says it is. A page sent instead (a site
    that answers every address with HTML) counts as no icon.
  - It's kept in the cache folder (`site-icons/`, named by port and host),
    and fetched again once it's 30 days old. When the site can't be reached
    or has dropped its icon, the kept one stays.
  - A site that couldn't be reached and has no kept icon is asked again the
    next time a page asks; one that answered without an icon isn't, until
    vrrl restarts.
  - With Settings → General → Website icons off, no site is contacted and
    websites show their first letter.

## Running items

`core/executor.rs` turns an item into platform calls. It runs on a thread
of its own after the wheel has closed and focus has gone back, so a snippet
pastes into the app the user was in.

| Item | What happens |
|---|---|
| Website | `Launcher.open_url`, in the default browser or the one named |
| App | `Launcher.launch_app` with its arguments and start folder (a full `.exe` path starts in its own folder) |
| File or folder | `Launcher.open_path`: a folder in the file manager, a file in its app |
| Script | `Launcher.run_script`: a command or a file, in the chosen shell, hidden or in a window |
| Snippet | Pasted (see below) or only copied |
| System action | `System.run`, if this system supports it |
| Password | Not through `execute`: the wheel calls `copy_secret` (see [The vault](#the-vault)) |

`~`, `~/…` and `~\…` expand to the home folder in every path.

### Snippets

```mermaid
sequenceDiagram
    participant X as Executor
    participant C as Clipboard
    participant I as Input
    X->>C: read the current text (to put back later)
    X->>C: write the snippet
    X->>X: remember the clipboard's change counter (or the text's hash)
    X->>X: wait 60 ms for focus to settle
    X->>I: paste
    alt the system can only copy (Wayland)
        X-->>X: notify Copied, press Ctrl+V to paste it
    else pasted
        X->>X: wait 500 ms for the app to read it
        X->>C: still what vrrl wrote?
        C-->>X: yes
        X->>C: put the earlier text back
    end
```

Something copied in the meantime is never overwritten. Where the OS keeps
a clipboard change counter (Windows, macOS), any later write counts as the
user's. Elsewhere, vrrl compares a hash of the text, keyed per run. Only
text comes back: a copied picture or file is replaced by the snippet.
Putting text back can be turned off in Settings → General.

### Scripts

- **Windows PowerShell and pwsh.**
  - A command is passed as `-EncodedCommand` (base64 of UTF-16LE), so it
    reaches PowerShell exactly as written, quotes and all. A file is passed
    as `-File`.
  - vrrl never adds `-ExecutionPolicy Bypass`: the user's own execution
    policy applies, and a `.ps1` it blocks doesn't run.
  - When the policy blocks a script, the notification explains how to allow
    local scripts. vrrl never changes the policy itself.
- **cmd.** `/d /s /c "…"` (or `/k` to keep the window), with the command
  as written.
- **sh, bash and zsh.** `-c` for a command, or the file. A script in a window
  opens in a terminal: Terminal.app on macOS; on Linux `$TERMINAL`, else
  the first installed of x-terminal-emulator, gnome-terminal, konsole and
  xterm.
- **Hidden scripts** are waited for. If one fails, the first line of its
  error output becomes the notification. Windows PowerShell's CLIXML error
  stream is decoded too.

### System actions

| Action | Windows | macOS | Linux |
|---|---|---|---|
| Lock | `LockWorkStation` | ⌃⌘Q | `loginctl lock-session` |
| Sleep * | `SetSuspendState` | `pmset sleepnow` | `systemctl suspend` |
| Restart *, Shut down * | `ExitWindowsEx` (apps may ask to save) | System Events | `systemctl reboot`, `poweroff` |
| Media and volume | media keys via `SendInput` | system-defined key events | MPRIS over D-Bus; volume via `wpctl` or `pactl` |
| Screenshot | `ms-screenclip:` | Screenshot app | Screenshot portal |
| Show desktop | Shell `ToggleDesktop` | Mission Control | `_NET_SHOWING_DESKTOP` (X11 only) |
| Task manager | Task Manager | Activity Monitor | the first installed system monitor |
| Empty trash * | `SHEmptyRecycleBinW`, with Windows' own question | Finder | `gio trash --empty` |
| Dark mode | `Personalize` registry values + `WM_SETTINGCHANGE` | System Events appearance | GNOME `gsettings`, KDE `plasma-apply-colorscheme` |

\* The wheel asks for a second click first.

An action a system doesn't support is left out of the first-run tree,
flagged in Settings, and refused if run.

## Config

### Where things are kept

vrrl's identifier is `com.vrrl.launcher`. Its files live in Tauri's app
config folder:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\com.vrrl.launcher\` |
| macOS | `~/Library/Application Support/com.vrrl.launcher/` |
| Linux | `~/.config/com.vrrl.launcher/` |

| File | What it is |
|---|---|
| `config.json` | The item tree and the settings |
| `config.broken.json` | A config that couldn't be read, kept aside instead of overwritten |
| `vault.bin` | The encrypted passwords |
| `vault.old.bin`, `vault.old-2.bin`, … | Earlier vaults, kept when you start a new one |

Websites' icons are kept apart, in Tauri's app cache folder
(`%LOCALAPPDATA%\com.vrrl.launcher\site-icons\` on Windows), and can be
deleted at any time.

Writes are atomic: vrrl writes a temp file, syncs it, then renames it over
the old one. On Unix the files are created owner-only (0600) and the folder
is synced too.

### Layout

```json
{
  "version": 1,
  "settings": {
    "hotkey": null,
    "restoreClipboard": true,
    "clipboardClearSeconds": 20,
    "vaultLockMinutes": 15,
    "mouseButton": null,
    "holdMilliseconds": 250,
    "pauseInFullscreen": true,
    "siteIcons": true,
    "clickSound": false
  },
  "root": {
    "id": "root",
    "label": "vrrl",
    "type": "group",
    "children": [
      {
        "id": "passwords",
        "label": "Passwords",
        "icon": "key",
        "type": "group",
        "children": [
          { "id": "item-3f9a0c12", "label": "Bank", "type": "password", "username": "ada", "secretRef": "secret-8c1d07e2a95b4f30" }
        ]
      },
      { "id": "websites/github", "label": "GitHub", "type": "website", "url": "https://github.com" },
      { "id": "apps/notepad", "label": "Notepad", "type": "app", "path": "%SystemRoot%\\System32\\notepad.exe" },
      { "id": "files/downloads", "label": "Downloads", "type": "path", "path": "~/Downloads", "platforms": ["windows", "linux"] },
      { "id": "item-0b77d1e4", "label": "Backup", "type": "script", "shell": "pwsh", "file": "~/scripts/backup.ps1", "showWindow": false },
      { "id": "snippets/shrug", "label": "Shrug", "type": "snippet", "text": "¯\\_(ツ)_/¯", "mode": "paste" },
      { "id": "system/power/lock", "label": "Lock", "type": "system", "action": "lock" }
    ]
  }
}
```

| Item `type` | Fields besides `id`, `label`, `icon?`, `platforms?` |
|---|---|
| `group` | `children` |
| `website` | `url`, `browser?` |
| `app` | `path`, `args?`, `cwd?` |
| `path` | `path` (a file or a folder) |
| `script` | `shell` (`powershell`, `pwsh`, `cmd`, `sh`, `bash`, `zsh`), `command` or `file`, `showWindow` |
| `snippet` | `text`, `mode` (`paste` or `copy`) |
| `system` | `action` (one of the 15) |
| `password` | `username?`, `secretRef` (points into the vault; the password itself is never in this file) |

- **`platforms`.** An empty `platforms` list means every system. An item
  meant for other systems stays in the file but never reaches this system's
  wheel. A group left out takes its contents with it. The same config can
  therefore be copied between machines.
- **`hotkey`.** It is stored as a Tauri accelerator (`Ctrl+Alt+Space`). `null`
  means the platform's default, so a copied config still gets the right
  one on another OS.
- **`mouseButton`.** `middle`, `back`, `forward`, or `null` for none. It is
  ignored where the system can't watch the mouse (Wayland), so a copied
  config is fine there too.
- **New settings.** A newly added setting gets a serde default, so older
  files keep loading without a layout version bump.
- **App paths:**
  - Windows: an `.exe`, a `.lnk`, or `shell:AppsFolder\…`
  - macOS: an `.app` bundle
  - Linux: a `.desktop` file or a binary

### Loading

```mermaid
flowchart TD
    S["startup"] --> R{"read config.json"}
    R -- "missing (first run)" --> D["build the defaults for this machine"] --> WD["write them"] --> U["use them"]
    R -- "readable" --> P{"parse: version, layout, unique ids"}
    P -- "ok" --> U2["use it"]
    P -- "newer layout, bad JSON, wrong shape" --> B["rename to config.broken.json"] --> D2["write and use the defaults"] --> BN["Settings shows a banner saying why"]
    R -- "can't be opened" --> D3["use the defaults, leave the file alone"] --> BN
```

The first run's tree has six groups:
- **Passwords**, empty.
- **Websites.**
- **Apps:** the file manager, a text editor and a terminal, from
  `Launcher::default_apps`.
- **Snippets.**
- **System:** only the actions this system supports.
- **Files:** home, Documents and Downloads, from Tauri's path API, written
  `~`-relative when inside home.

The file is read once, at startup. Edits made to it by hand while vrrl runs
apply at the next start.

### Validation

The same rules run twice: as you type (`src/settings/validate.ts`) and
again on save (`core::config::validate`). They check:
- every item has a name
- a website has a scheme (`https:`, `mailto:`, `vscode:`…)
- an app or path is set
- a script runs a command or a file, not both, in a shell this system has
- a snippet has text
- a system action is available
- the shortcut has a modifier other than Shift
- the vault timers are in range
- the hold time is in range (150 to 1500 ms), when a mouse button is chosen
- with the vault unlocked, every password item has a password

Items for other systems are checked on those systems.

## The vault

The vault keeps the passwords that password items copy. It's one encrypted
file, `vault.bin`, next to config.json, opened with a master password that
vrrl never stores anywhere. This section explains, in order:
- where each piece of data lives
- exactly how the file is built and opened
- what sits in memory and when
- every operation, and how the vault locks
- how a password travels to the clipboard and off it again
- who may ask for what
- what all of this protects against and what it doesn't, with the reasons
  behind each choice

| Part | File | Job |
|---|---|---|
| The file and its cryptography | `src-tauri/src/core/vault.rs` | Layout, key derivation, sealing and opening, states, every operation. Pure logic, tested against fake storage. |
| The clipboard guard | `src-tauri/src/core/clipboard.rs` (`SecretClip`) | Copy a password, then clear it later only if it's still the one vrrl put there |
| The vault in the running app | `src-tauri/src/passwords.rs` | The idle timer, locking on session events, telling the windows and the tray, clearing on quit |
| The commands | `src-tauri/src/commands.rs` | `vault_*`, `copy_secret`, `copy_username`, and the passwords in `save_config` |
| Who may call them | `src-tauri/capabilities/{wheel,settings}.json` | Per-window permissions |
| The OS parts | `platform/*/clipboard.rs`, `platform/*/session.rs` | The "don't keep this" clipboard markers, and session lock and sleep events |
| The wheel's prompt | `src/wheel/UnlockPlate.svelte`, `src/wheel/unlock.ts` | Asks for the master password beside the cylinder |
| Settings | `src/settings/VaultPanel.svelte`, `ItemForm.svelte`, `Settings.svelte` | Set up, unlock, lock, re-key, start over; type and reveal passwords |

### The pieces and how they talk

```mermaid
flowchart LR
    subgraph Wheel["Wheel webview"]
        PL["UnlockPlate<br/>(master password field)"]
        CH["password chamber"]
    end
    subgraph Set["Settings webview"]
        VP["Vault tab"]
        IF["password item form"]
    end
    subgraph Rust["Rust process"]
        CMD["commands.rs<br/>checked against each window's capabilities"]
        PW["passwords.rs<br/>idle timer, session events, tray, events"]
        V["core::vault::Vault<br/>key + sealed bytes, in a Mutex"]
        SC["core::clipboard::SecretClip"]
    end
    subgraph OS["Operating system"]
        F[("vault.bin")]
        CB[("clipboard")]
        SE["session lock and sleep events"]
    end

    CH -- "copy_secret(id)" --> CMD
    PL -- "vault_unlock(master)" --> CMD
    VP -- "vault_create, vault_unlock,<br/>vault_change_password, vault_lock" --> CMD
    IF -- "vault_reveal(ref),<br/>save_config(..., secrets)" --> CMD
    CMD --> V
    CMD --> PW
    CMD --> SC
    PW --> V
    PW --> SC
    V <--> F
    SC --> CB
    SE --> PW
    PW -- "vault://status" --> Wheel
    PW -- "vault://status" --> Set
```

The wheel never receives a password: `copy_secret` answers only "done" or
an error. Settings receives one only when you press **Show** on a password
item.

### Where each piece of data lives

```mermaid
flowchart LR
    subgraph CFG["config.json (plain JSON, readable)"]
        I["password item<br/>id, label: Bank<br/>username: ada<br/>secretRef: secret-8c1d07e2a95b4f30"]
    end
    subgraph VLT["vault.bin (encrypted)"]
        E["secret-8c1d07e2a95b4f30 → hunter2<br/>secret-1f0e9a7c55d2b310 → …"]
    end
    I -- "secretRef" --> E
```

- **config.json** holds what's needed to show an item: its name, its user
  name, and the *ref* of its password.
  - It can be read, backed up, edited by hand and copied to another machine
    without exposing a password.
  - User names count as not secret: right-click copies them as ordinary
    text, without the clipboard markers or the timed clear.
- **vault.bin** holds only a map from ref to password. Nothing in it says
  which site a password is for; that link lives in config.json.
- **Refs are random:** `secret-` followed by 64 random bits in hex, made by
  Settings with `crypto.getRandomValues` when you add a password item.
  - They aren't derived from the name, so renaming an item keeps its
    password.
  - A config copied to another machine can't point at an unrelated password
    in that machine's vault.

### The file, byte by byte

```
┌──────────┬────────┬────────────────────────┬──────────────────┬───────────────┬──────────────────────────────┐
│ vrrlvalt │   1    │ memory, passes, lanes  │       salt       │     nonce     │ ciphertext + 16-byte tag     │
└──────────┴────────┴────────────────────────┴──────────────────┴───────────────┴──────────────────────────────┘
 0–7        8–9      10–21                    22–37              38–49           50–end
 magic      layout   Argon2id cost: 3 × u32   random salt        fresh per save  AES-256-GCM over the JSON
└──────────────── header (0–49), the AES-GCM associated data ──────────────────┘
```

| Bytes | Field | Value |
|---|---|---|
| 0–7 | Magic | ASCII `vrrlvalt`. Anything else is "not a vrrl vault". |
| 8–9 | Layout version | `1` (u16, little-endian). A higher number is "written by a newer version of vrrl" and is refused rather than misread. |
| 10–13 | Argon2id memory | In KiB. New vaults use 65 536 (64 MiB). |
| 14–17 | Argon2id passes | New vaults use 3. |
| 18–21 | Argon2id lanes | New vaults use 1. |
| 22–37 | Salt | 16 random bytes, made when the vault is created or its master password changes |
| 38–49 | Nonce | 12 random bytes, made fresh on every save |
| 50–end | Ciphertext and tag | The JSON below, padded and encrypted with AES-256-GCM, followed by the 16-byte authentication tag |

Inside, once decrypted:

```json
{ "secrets": { "secret-8c1d07e2a95b4f30": "hunter2", "secret-1f0e9a7c55d2b310": "correct horse battery staple" } }
```

followed by spaces up to the padded size.

**Padding.** AES-GCM doesn't hide length: the ciphertext is exactly as
long as what it encrypts. Unpadded, a vault holding one password would
give away that password's length in its file size. So before encrypting,
the JSON is padded with spaces to the next power of two, and to at least
1 KiB:

| JSON length | Encrypted as | `vault.bin` size |
|---|---|---|
| up to 1024 bytes (an empty vault, one password of any likely length, about twenty ordinary ones) | 1024 bytes | 1090 bytes |
| 1025 to 2048 | 2048 | 2114 |
| 2049 to 4096 | 4096 | 4162 |

- The file's size then says only roughly how much is stored, never how
  long one password is.
- The spaces are inside the encryption, so they're authenticated like the
  rest. JSON allows trailing whitespace, so the parser reads padded and
  unpadded contents alike; vaults saved before padding open unchanged and
  are padded the next time they're saved.
- The buffer is sized once, before the JSON is written into it. One that
  grew would leave copies of the passwords behind in freed memory.

The key-derivation settings are stored in the file, not hard-coded at
unlock. A later vrrl can raise the cost for new vaults, and older vaults
keep opening with theirs until their master password is changed, which
re-keys them at the current cost.

### From master password to key

```mermaid
flowchart LR
    MP["master password<br/>(UTF-8 bytes)"] --> A["Argon2id v1.3<br/>memory 64 MiB, 3 passes, 1 lane<br/>output 32 bytes"]
    SALT["salt<br/>16 random bytes, from the file"] --> A
    A --> K["256-bit key<br/>kept only in memory, in a Zeroizing buffer"]
```

- **Why Argon2id.**
  - It's *memory-hard*: every guess has to fill and re-read 64 MiB.
  - That makes the GPUs and custom chips that make guessing cheap far less
    effective than they are against a plain hash.
  - It's the winner of the Password Hashing Competition and the variant
    RFC 9106 recommends.
  - It sits above the OWASP minimum (19 MiB, 2 passes).
- **The cost.** Three passes over 64 MiB take a few hundred milliseconds on
  a current computer. That's barely noticeable once per unlock, but it's
  the price of *every* guess for someone who has a copy of the file.
- **Why a salt.**
  - The salt makes the key unique to this vault. The same master password
    on two vaults gives two different keys.
  - No precomputed table can be reused across vaults.
- **No password check stored.** No password hash or "verifier" is kept. The
  only way to test a guess is to run Argon2id on it and try to decrypt,
  which is the full cost every time.
- **The key** never touches the disk. It lives in a
  `Box<Zeroizing<[u8; 32]>>`, which overwrites itself with zeros when
  dropped (on lock, on quit). The box is made on the heap first and Argon2
  writes the key straight into it, so passing the key around moves only a
  pointer. Its bytes aren't copied, so no stale copy is left behind on the
  stack.
- **Debug builds.** Unoptimized, Argon2 takes seconds. `Cargo.toml` builds
  `argon2` and `blake2` with `opt-level = 3` in the dev profile. The tests
  use Argon2's smallest cost so they stay fast; the real cost is only in the
  app.

### Sealing (every save)

```mermaid
flowchart TB
    C["passwords as JSON, padded with spaces<br/>(in a Zeroizing buffer)"] --> G
    N["nonce: 12 fresh random bytes"] --> H
    H["header: magic, layout, cost, salt, nonce"] --> G["AES-256-GCM encrypt<br/>key, nonce, associated data = the header"]
    K["key"] --> G
    G --> O["header + ciphertext + 16-byte tag"]
    O --> W["atomic write: temp file, sync, rename over vault.bin"]
```

1. The passwords are serialized to JSON in a `Zeroizing` buffer, then
   padded with spaces to the next power of two, at least 1 KiB.
2. A fresh 12-byte nonce comes from the operating system's secure random
   generator (through the `getrandom` crate).
3. AES-256-GCM encrypts the JSON. The **whole header**, nonce included, is
   passed as associated data: it isn't encrypted, but it's authenticated.
   Changing a single bit of it breaks the tag.
4. The file is written atomically: a temp file is written and synced, then
   renamed over `vault.bin`. A crash leaves the old vault or the new one,
   never half of each. On Unix the file is created owner-only (0600) and
   the folder is synced too. On Windows it sits in the user's own
   `%APPDATA%`, which only that user (and administrators) can read.

**Nonces.** GCM is safe only if a key never encrypts twice with the same
nonce.
- vrrl draws a new random 96-bit nonce for every save and never reuses one
  on purpose.
- NIST SP 800-38D allows about 2³² random-nonce encryptions under one key.
  A vault is saved a handful of times a day.
- The salt, and so the key, stays the same between saves until the master
  password changes.

**Cipher.** The AES implementation (RustCrypto's `aes`) uses the CPU's AES
instructions when they're present and a constant-time software version
otherwise, so timing doesn't leak the key.

### Opening (every unlock)

```mermaid
flowchart TB
    R["read vault.bin"] --> M{"starts with vrrlvalt?"}
    M -- no --> X1["unreadable: it isn't a vrrl vault"]
    M -- yes --> L{"at least 66 bytes?<br/>(50-byte header + 16-byte tag)"}
    L -- no --> X2["unreadable: it's cut short"]
    L -- yes --> V{"layout version 1?"}
    V -- "higher" --> X3["unreadable: written by a newer version of vrrl"]
    V -- "other" --> X4["unreadable: its layout isn't one vrrl knows"]
    V -- yes --> P{"memory 1 KiB to 1 GiB,<br/>passes 1 to 64, lanes 1 to 16?"}
    P -- no --> X5["unreadable: its key settings are out of range"]
    P -- yes --> D["Argon2id(master password, salt, cost) gives a key"]
    D --> G{"AES-GCM tag checks out<br/>over the header and ciphertext?"}
    G -- no --> X6["Wrong master password. Try again."]
    G -- yes --> J{"valid JSON?"}
    J -- no --> X7["unreadable: its contents are damaged"]
    J -- yes --> OK["unlocked"]
```

- **Cheap checks first.** Everything before the key derivation costs
  nothing. A file that isn't a vault, is cut short or comes from a newer
  vrrl is turned away without running Argon2.
- **66 bytes, not 1090.** 66 is the 50-byte header plus the 16-byte tag,
  the smallest file that can be split into its parts. It isn't the
  smallest vault vrrl writes (1090 bytes, see Padding above): vaults saved
  before padding are smaller (an empty one is 80 bytes) and must still
  open. Any other file under 1090 bytes fails the tag check like any other
  changed file.
- **Cost limits.** The cost read from the file is checked before it's used.
  A damaged or hostile file asking for 4 GiB of memory or a million passes
  is refused, rather than freezing or exhausting the computer.
- **A wrong password and a tampered file look the same.** GCM gives one
  answer for both, "this doesn't authenticate", and vrrl doesn't pretend
  otherwise. Either way, nothing is decrypted and nothing changes.
- **Unlocking off the main thread.** Unlocking runs on a blocking worker
  thread (`spawn_blocking`), so the UI and the tray stay responsive. The
  derivation happens *outside* the vault's lock, so the other windows can
  still ask for the status meanwhile.
- **Startup.** vrrl reads only the header to tell "locked" from
  "unreadable". The master password isn't asked for until it's needed.

### What's in memory, and when

| State | In vrrl's memory |
|---|---|
| Missing, locked, unreadable | Nothing secret. Only the state, and why the file is unreadable when it is. |
| Unlocked | The 32-byte key (`Zeroizing`, on the heap), the file's sealed bytes (encrypted, as on disk), the list of refs that have a password (not secret: config.json has them too), when it was last used, and the unlock's number |
| While copying or revealing one password | The decrypted JSON, for a moment, in `Zeroizing` buffers: it's parsed, the one password is cloned out, and everything else is wiped as it's dropped |
| While saving | The same, while the changed passwords are merged in and sealed again |

The decrypted passwords are never kept between operations. Each copy,
reveal or save decrypts the sealed bytes again; AES is fast, so this costs
microseconds. Locking replaces the unlocked state with `Locked`, which
drops the key, and the drop zeroes it.

`zeroize` is best effort, and these are the honest limits:
- **Copies beyond vrrl's reach.** The master password you type, and a
  password Settings shows, also exist in the webview's JavaScript engine
  and in the IPC message that carried them. vrrl clears the fields at once,
  but it can't wipe the engine's copies.
- **Parser copies.** The JSON parser may make short-lived copies while
  reading strings.
- **Library internals.** Argon2 and AES keep their own working state while
  they run (Argon2's intermediate hashes, AES's expanded round keys).
  Where those crates zero it is up to them.
- **Swap.** Memory isn't locked against swapping, so the OS could page it
  to disk under pressure.

### Its states

```mermaid
stateDiagram-v2
    [*] --> Missing: no vault.bin at startup
    [*] --> Locked: a valid header at startup
    [*] --> Unreadable: bad magic, cut short, newer layout, cost out of range

    Missing --> Unlocked: Create vault (Settings)
    Locked --> Unlocked: right master password (wheel or Settings)
    Locked --> Locked: wrong master password
    Unlocked --> Locked: idle timeout
    Unlocked --> Locked: session locked or computer sleeping
    Unlocked --> Locked: Lock now (Settings) or Lock vault (tray)
    Locked --> Unlocked: Start a new vault (old file kept aside)
    Unreadable --> Unlocked: Start a new vault (old file kept aside)
```

Each unlock gets a number of its own, the *session*. The idle timer
started by one unlock never locks a later one: after you lock and unlock
again, the old timer finds a different session and stops.

### Every operation

| Operation | Needs | What it does | Can fail with |
|---|---|---|---|
| `create(password)` | No vault | New salt; derives the key; seals an empty map; writes it; leaves the vault unlocked. Refuses if a `vault.bin` has appeared on disk since startup, so it never writes over one. | `exists`, `failed` (write) |
| `unlock(password)` | A vault file | Reads the file fresh from disk, checks its header, derives the key, decrypts. Nothing is kept from a failed attempt. | `missing`, `unreadable`, `wrongPassword`, `failed` (read) |
| `lock()` | — | Drops the key | — |
| `secret(ref)` | Unlocked | Decrypts, returns that one password; counts as use | `locked`, `missing`, `unreadable`, `notStored` |
| `update(set, remove)` | Unlocked | Decrypts; removes the refs in `remove`; sets those in `set`; seals with a fresh nonce; writes once; counts as use. If the write fails, the in-memory vault stays as it was. | `locked`, `failed` |
| `change_password(current, new)` | Unlocked | Derives a key from `current` with the file's salt and **proves it** by decrypting. Then a new salt and the current default cost, derives the new key, re-seals, writes, swaps the key in memory. Both derivations run outside the lock; if the vault was locked meanwhile, it gives up. | `wrongPassword`, `locked`, `failed` |
| `replace(password)` | — | **Start a new vault.** Renames the existing file to the first free name of `vault.old.bin`, `vault.old-2.bin`, … (never deletes or overwrites one), then `create`s a fresh vault | `failed` |
| `lock_if_idle(session, now, timeout)` | — | Locks if that unlock has gone unused for `timeout`; otherwise says how long is left | — |

`VaultError` reaches the frontend as `{ "kind": "...", "message": "..." }`.
The kinds are `missing`, `locked`, `wrongPassword`, `notStored`, `exists`,
`unreadable` and `failed`. The frontend branches on the kind and shows the
message as written:
- "Wrong master password. Try again."
- "There's no vault yet. Set it up in Settings."

### Copying a password from the wheel

```mermaid
sequenceDiagram
    actor U as User
    participant WV as Wheel webview
    participant R as copy_secret (Rust)
    participant V as Vault
    participant SC as SecretClip
    participant CB as Clipboard

    U->>WV: clicks a password chamber
    WV->>R: copy_secret(id)
    R->>R: is id a password item on this system's wheel?
    R->>V: secret(secretRef)
    alt unlocked
        V-->>R: the password, decrypted just now
        R->>R: hide the wheel, give focus back
        R->>SC: copy(password)
        SC->>CB: set_secret (with the no-history markers)
        SC->>SC: note the change counter or a keyed hash, copy number n
        R->>R: thread: after 20 s, expire(n)
        R-->>WV: ok
    else locked or no vault
        V-->>R: locked / missing
        R-->>WV: that error, and the wheel stays open
        WV->>U: master-password plate (or Set up the vault)
        U->>WV: types the master password, Enter
        WV->>WV: empty the field
        WV->>R: vault_unlock(master password)
        R->>V: unlock (worker thread, outside the lock)
        V-->>R: ok, or wrongPassword shown on the plate
        R-->>WV: vault://status unlocked
        WV->>R: copy_secret(id) again
    else any other problem (no password stored, unreadable file, clipboard busy)
        R->>R: hide the wheel
        R-->>U: notification, e.g. Couldn't copy Bank
    end
```

- **Only real password items.** `copy_secret` looks the id up in *this
  system's* wheel tree and accepts it only if it's a password item. The
  wheel can't ask for an arbitrary ref.
- **Focus first.** The wheel is hidden and focus returned *before* the
  clipboard is written. The password is then ready in the app you came
  from.
- **The plate.** The master-password field's value lives only in the DOM
  field, never in component state. It's emptied the moment Enter is
  pressed, before the request goes out. A wrong password empties it again
  and keeps the focus there. Esc or a click elsewhere closes the plate
  without unlocking.
- **No lockout counter.** There's no "three wrong tries" rule. Each attempt
  already costs a full Argon2 derivation, and someone with a copy of the
  file wouldn't be using vrrl's UI anyway: the key derivation is what
  slows guessing, wherever it happens.

### On the clipboard

#### Marked so it isn't kept

A password goes onto the clipboard with every marker the system has for
"this is a secret, don't keep or share it":

| System | How | Effect |
|---|---|---|
| Windows | In the same clipboard session as the text: `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` = 0, `CanUploadToCloudClipboard` = 0 | Not in clipboard history (Win+V), not synced to your other devices, skipped by monitors that honour it. If a marker can't be set, vrrl **empties the clipboard** and reports the failure, rather than leave the password there unmarked. |
| Linux (X11 and Wayland) | `x-kde-passwordManagerHint: secret` (arboard's `exclude_from_history`); the CLIPBOARD selection only, never PRIMARY | Klipper and other managers that honour the hint don't keep it; middle-click paste never gets it |
| macOS | `prepareForNewContentsWithOptions(.currentHostOnly)` and the nspasteboard.org `ConcealedType` and `TransientType` markers | No Universal Clipboard to your other Apple devices; managers that honour the markers skip it |

#### Cleared again, without touching your own copies

```mermaid
sequenceDiagram
    participant SC as SecretClip
    participant CB as Clipboard
    SC->>CB: password, copy number n
    Note over SC: remember the change counter (Windows, macOS)<br/>or a hash of the text keyed per run (Linux)
    SC->>SC: wait clipboardClearSeconds (20 by default, 5 to 600)
    SC->>SC: is n still the last password copied?
    alt no, a newer password was copied
        SC->>SC: leave it, the newer copy's timer handles it
    else yes
        SC->>CB: unchanged since vrrl wrote it?
        alt yes
            SC->>CB: clear
        else you copied something else
            SC->>SC: leave your copy alone
        end
    end
```

- **Telling vrrl's copy from yours.**
  - Windows and macOS count every clipboard change, so "unchanged" means
    "nothing at all has been copied since". Even copying the same text
    again counts as yours.
  - Linux has no such counter. vrrl compares a hash of the clipboard's text,
    using a hasher whose keys are random for each run.
  - The hash kept for those 20 seconds therefore can't be looked up in a
    precomputed table.
- **Clearing early.** The password also leaves the clipboard the moment the
  vault locks, for whatever reason, and when vrrl quits
  (`RunEvent::Exit`), as long as it's still the one vrrl put there.
- **A crash.** If vrrl crashes, nothing is left to clear it. That's one of
  the limits listed below.

### When it locks

```mermaid
flowchart LR
    I["idle timer<br/>unused for vaultLockMinutes"] --> L
    S["session watcher<br/>session locked"] --> L
    Z["session watcher<br/>going to sleep or hibernate"] --> L
    T["tray: Lock vault"] --> L
    N["Settings: Lock now"] --> L
    L["passwords::lock"] --> K["drop the key (zeroized)"]
    L --> C["take a copied password off the clipboard,<br/>if it's still there"]
    L --> E["vault://status to both windows"]
    L --> TR["tray: disable Lock vault"]
    E --> F["Settings forgets any password it was showing"]
```

| Trigger | Windows | macOS | Linux |
|---|---|---|---|
| Idle | Unused for `vaultLockMinutes` (15 by default, 1–1440). An unlock, a copy, a reveal and a save each count as use. One thread per unlock wakes at least once a minute, so a shorter time set in Settings soon applies. | same | same |
| Session locked | `WM_WTSSESSION_CHANGE` / `WTS_SESSION_LOCK`, via `WTSRegisterSessionNotification` on a hidden window on its own thread. This covers Win+L, and switching user, which locks the session first. | `com.apple.screenIsLocked` | logind's `Lock` signal (`loginctl lock-session`), and its `LockedHint` turning true (screen lockers set it) |
| Sleep or hibernate | `WM_POWERBROADCAST` / `PBT_APMSUSPEND` | `NSWorkspaceWillSleepNotification` | logind's `PrepareForSleep(true)` |
| By hand | Tray **Lock vault** (enabled only while unlocked), Settings **Lock now** | same | same |

- **Hibernation.** Locking before hibernation means the key is already gone
  before Windows writes memory to the hibernation file.
- **Why the Windows watcher isn't message-only.** It's a hidden *top-level*
  window: a message-only window never receives the power broadcast.
- **Modern Standby.** On laptops that use it, turning the screen off doesn't
  send the suspend message. There, the session lock on wake is what locks
  the vault, if Windows is set to ask for sign-in.

### Settings and the vault

**Setting up.** The Vault tab asks for the master password twice. Settings
refuses one shorter than 8 characters, counted as characters, not UTF-16
units. It says plainly that a forgotten master password can't be
recovered. Creating also unlocks.

**How guessable it is.** Wherever a new master password is typed
(setting up, changing it, starting a new vault), a line under the field
rates it as you type. The estimator is
[zxcvbn-ts](https://github.com/zxcvbn-ts/zxcvbn), a TypeScript port of
Dropbox's zxcvbn. It estimates how many guesses an attacker would need,
knowing common passwords, English words and names, keyboard patterns,
dates, repeats, sequences and l33t swaps, plus near misses of common
passwords and the word "vrrl". Its score is read for a stolen `vault.bin`,
where every guess costs a full Argon2id run (zxcvbn's "offline, slow hash"
case):

| zxcvbn score | Estimated guesses | Settings says | Allowed? |
|---|---|---|---|
| 0–1 | under about 10⁶ | "Too easy to guess." with zxcvbn's reason and a hint, in oxide | No |
| 2 | under about 10⁸ | "Weak. Someone with a copy of the vault file could guess it." with the reason | Yes, warned |
| 3 | under about 10¹⁰ | "Fair. Another word or two would make it strong." | Yes |
| 4 | more | "Strong." | Yes |

- **NIST's advice** (SP 800-63B) is to refuse common and easily guessed
  passwords rather than demand symbols and digits, and that's what the
  refusal does. `password123`, `qwertyuiop` and `passw0rd1!` are refused;
  a few uncommon random words are rated strong.
- **Only the rating is kept.** The password stays in the field; the line
  under it never quotes it.
- **The dictionaries load on demand.** They're about 1.7 MB of JavaScript,
  so they load when a new-master-password field first gets focus, not
  with the page.
- **Settings checks, Rust doesn't.** The length and strength rules protect
  you from yourself, so they live in Settings only, as the 8-character
  rule always did. If the estimator ever failed to load, only the length
  rule would apply.

**Typing a password for an item.**

```mermaid
sequenceDiagram
    actor U as User
    participant IF as Item form
    participant S as Settings (draft)
    participant R as save_config (Rust)
    participant CF as config.json
    participant V as vault.bin

    U->>IF: types a password for Bank
    IF->>S: keep it under its secretRef (in memory, not in the draft JSON)
    U->>S: Save changes
    S->>R: settings, tree, autostart, secrets = only refs still in the tree
    R->>R: drop empty passwords and refs that aren't in the tree
    R->>R: validate (a password item needs one while the vault can tell)
    R->>R: typed passwords need the vault unlocked, else stop here
    R->>CF: write the items (atomic)
    R->>V: update: set the typed passwords, remove deleted items' passwords (one write)
    R-->>S: saved
    S->>S: forget the typed passwords
```

- **Typed passwords wait.** They stay in Settings' memory until **Save
  changes**, like every other edit. **Discard changes** forgets them, and so
  does closing without saving (after the usual question).
- **Items first, then the vault.** If the vault write then fails, no item is
  lost: Settings says "vrrl saved your items but not their passwords" and
  keeps the typed ones, and saving again retries.
- **What gets removed.** Only the passwords of items deleted *in this save*
  (refs in the previous config that aren't in the new one), never
  "everything not in the tree".
  - If config.json had been reset to the defaults, saving would otherwise
    wipe every password.
  - A password left behind (deleted while the vault was locked) is
    harmless, and simply unused.
- **Missing passwords.** While the vault is unlocked, validation knows which
  refs have a password. A password item without one, stored or typed, is a
  problem to fix before saving ("Enter the password."). While it's locked,
  that can't be known, so it isn't checked.

**Showing a stored password.**
- The form shows "Stored in the vault" and a **Show** button, never the
  password itself.
- **Show** calls `vault_reveal(ref)`, the only command that returns a
  password, which only the Settings window may call.
- The shown value is forgotten when you press **Hide**, when you start
  typing a replacement, or the moment the vault locks.

**Changing the master password** proves the current one first, then
re-keys:

```mermaid
sequenceDiagram
    participant S as Settings
    participant R as Rust
    participant V as Vault
    S->>R: vault_change_password(current, new)
    R->>V: copy the sealed bytes and the session number
    V->>V: derive from current with the file's salt and cost, decrypt (proves it)
    V->>V: new random salt, derive from new at the current default cost
    V->>V: seal with a fresh nonce
    V->>V: still the same unlock? write, then swap the key in memory
    R-->>S: done, or Wrong master password
```

Backups and `vault.old*.bin` files made earlier are separate copies. They
still open with the master password they had.

**Starting over** is the way out of a forgotten master password or an
unreadable file:
1. Choose **Start a new vault…** and enter a new master password twice.
2. The old file is renamed beside the new one, never deleted.
3. The password items keep their refs but have no passwords now.
   Validation asks for them on the next save.
4. If you remember the old master password, put the old file back as
   `vault.bin` while vrrl isn't running.

### Who may do what

Every command is checked against the calling window's capability file. A
window calling a command its file doesn't list is refused by Tauri.

| Command | Wheel | Settings | Returns a password? |
|---|---|---|---|
| `vault_status` | ✓ | ✓ | No: state, refs with a password, the problem, the path |
| `vault_unlock(password)` | ✓ | ✓ | No |
| `copy_secret(id)` | ✓ | | No: the password goes from the vault to the clipboard inside Rust |
| `copy_username(id)` | ✓ | | No |
| `vault_create(password, replace)` | | ✓ | No |
| `vault_change_password(current, new)` | | ✓ | No |
| `vault_lock` | | ✓ | No |
| `vault_reveal(ref)` | | ✓ | **Yes**, the one that does, for **Show** |
| `save_config(…, secrets)` | | ✓ | No (passwords go in, not out) |

Both pages run under a strict content security policy:
- scripts and fonts from vrrl's own bundle only
- no remote content, and no network connections except Tauri's IPC

Even script injected into the wheel would find no command that hands it a
password.

The master password and typed passwords travel from the webview to Rust
over Tauri's local IPC, between the webview's processes and vrrl's own, on
the same machine. Nothing goes over the network.

### How it's secure: threats and defences

| If someone… | What protects you |
|---|---|
| copies `vault.bin` (a stolen laptop, a backup, a synced folder) | AES-256-GCM. Without the master password the file is noise. Every guess costs a full Argon2id derivation (64 MiB, 3 passes) and there's no shortcut such as a stored hash. Only a weak master password is at risk; use a passphrase. |
| also has config.json | They learn your item names, user names and which refs exist. The passwords stay encrypted. |
| tries to tell a password's length from the file's size | The contents are padded to 1 KiB, 2 KiB, 4 KiB, …, so the size says roughly how much is stored, never how long one password is. |
| edits `vault.bin` to make vrrl misbehave | Every byte is authenticated, the header included: an edited file refuses to open and nothing changes. Cost settings are range-checked before use, so a file can't demand gigabytes or hours. |
| looks for your password in clipboard history or on your phone | The password is marked out of Win+V history and cloud sync on Windows, out of Universal Clipboard on macOS, and out of clipboard managers that honour the hints. |
| pastes later, after you've moved on | It's cleared after 20 s, when the vault locks, and when vrrl quits. Never your own later copies, though. |
| sits down at your computer after you've walked away | The vault locks after 15 minutes unused, at once when you lock the computer, and when it sleeps. |
| runs script inside the wheel's page | No command available to the wheel returns a password, and the CSP blocks remote scripts and connections. |
| hopes vrrl writes a half-finished vault on a crash | Writes are atomic: the old file or the new one, never a mix. |
| hopes starting over destroys your old vault | Old files are only renamed aside, never deleted or overwritten. |

#### What it doesn't protect against

- **Malware running as you while the vault is unlocked.** It can read
  vrrl's memory, capture the master password as you type it, or watch the
  clipboard during the seconds a password sits there. No password manager
  that runs as you can stop that.
- **Someone at your unlocked computer within the idle time.** While the vault
  is unlocked, the wheel copies passwords without asking again. That's the
  point of unlocking; a shorter **Lock after** time narrows the window.
- **A weak master password.** Argon2id makes each guess expensive, not
  impossible. Settings refuses the most guessable ones and warns about
  weak ones, but a "weak" password is still allowed. An estimate is only
  an estimate: a password that means something to you, such as a name or
  date from your own life, can be easier to guess than zxcvbn thinks.
- **A forgotten master password.** Nothing can recover the passwords, by
  design. **Start a new vault** keeps the old file in case you remember it.
- **Software that ignores the clipboard markers**, and a crash while a
  password is on the clipboard (nothing is left to clear it).
- **Memory hygiene beyond vrrl's reach:**
  - copies the webview's JavaScript engine makes of what you type or reveal
  - short-lived parser copies
  - the crypto libraries' own working state while they run
  - memory the OS pages to disk (it isn't locked against swapping)
- **What the file reveals.** Padding keeps a password's length out of the
  file's size, but the size still gives a rough idea of how much is stored
  (1 KiB, 2 KiB, 4 KiB, …). Copies of the file saved at different times
  can show that it grew. Its header (cost, salt, nonce) is public by
  design; none of it helps an attacker.
- **Old copies of the file.** Changing the master password re-encrypts
  `vault.bin` only. Backups and `vault.old*.bin` files keep their old
  master password; delete them if that matters.

### Libraries

| Crate | Used for |
|---|---|
| [`argon2`](https://crates.io/crates/argon2) 0.6 | Argon2id key derivation |
| [`aes-gcm`](https://crates.io/crates/aes-gcm) 0.11 | AES-256-GCM sealing and opening |
| [`getrandom`](https://crates.io/crates/getrandom) 0.4 | Salts and nonces, from the OS's secure random generator |
| [`zeroize`](https://crates.io/crates/zeroize) 1.9 | Wiping the key, decrypted passwords and typed passwords when dropped |

All four are from the RustCrypto and rust-random projects, are pure Rust,
and are used through their documented APIs only. vrrl has no
cryptography of its own beyond assembling the file.

Settings rates new master passwords with
[`@zxcvbn-ts/core`](https://www.npmjs.com/package/@zxcvbn-ts/core) 4.3
and its `language-common` and `language-en` dictionaries (MIT). It has no
part in the cryptography.

### How it's tested

`core/vault.rs` and `core/clipboard.rs` are tested against an in-memory
fake disk and clipboard:
- **Round trip:** a password stored, the vault reopened from the file and
  unlocked, the password back.
- **No plaintext:** the file never contains the password or the ref in the
  clear.
- **Padding:** a 1-character, an 11-character and a 900-character password
  give the same file size, as does an empty vault; contents one byte past
  1 KiB pad to 2 KiB; a long password full of characters JSON escapes
  comes back intact; a file saved before padding still opens and is padded
  at its next save.
- **Wrong password:** a wrong master password is refused, and the vault
  stays locked.
- **Tampering:** a changed byte in the salt, the nonce or the tag makes the
  file refuse to open.
- **Header problems:** a file that isn't a vault, a cut-short file, a newer
  layout, and cost settings out of range (`u32::MAX` KiB of memory) are
  each refused with their own reason.
- **Nonces:** every save gets a new nonce, with the same salt.
- **Locked means nothing given away:** a locked vault returns nothing,
  lists nothing, and changes nothing.
- **Updates:** passwords are set and removed in one write, and a failed
  write leaves the vault as it was.
- **Changing the master password:** the wrong current password is refused,
  the passwords survive, and the old password stops working.
- **Starting over:** it keeps `vault.old.bin` and then `vault.old-2.bin`,
  and replaces an unreadable file.
- **No overwriting:** `create` refuses to write over a vault that appeared
  on disk.
- **The idle lock:**
  - it counts from the last use
  - a timer from an earlier unlock never locks a later one
- **The clipboard:**
  - it clears after the timeout, with and without a change counter
  - it never clears something the user copied since
  - an older copy's timer leaves a newer password to its own timer
  - clearing on lock happens once
- **Errors** reach the frontend as `{kind, message}`.

## Settings

Three tabs:

- **Wheel.**
  - The tree, with each row numbered by its chamber: where it sits on the
    wheel and the number key that picks it there.
  - The form for the selected item.
  - A live preview of the group's cylinder at real size. Selecting an item
    lights its chamber, and clicking a chamber selects its item.
  - Drag rows to reorder them, or onto a group to put them inside; Alt+↑/↓
    also moves the selected row. Dropping files onto the window makes items:
    programs and shortcuts become apps, runnable script files become
    scripts, anything else a file or folder.
- **Vault.**
  - Set the vault up (the master password twice, at least 8 characters,
    rated for how guessable it is as you type).
  - Unlock it, lock it now, change the master password, or start a new
    vault.
  - The two timers, and where the file is.
- **General.**
  - The shortcut (recorded by pressing it). With the portal, it's set in the
    desktop's settings; without one, Settings explains how to bind
    `vrrl --open`.
  - The mouse button that opens the wheel, how long to hold it, and
    whether to leave it alone while a full-screen app is in front. Shown
    only where the system lets apps watch the mouse.
  - Website icons on or off, and the wheel's clicks (the lock plays once
    as you turn them on).
  - Putting the clipboard back after a snippet, starting at sign-in, and
    where config.json is.

The window opens at 1120×720, or at 90% of the main screen's free area
when that's smaller (a 1080p screen at 150–200%).

Editing works on a draft:
- **Save changes** (Ctrl+S) checks it and applies it.
- **Discard changes** goes back to what was saved.
- Closing with unsaved changes asks first.
- Problems show under a field once you leave it, and everywhere after a
  save attempt.
- Vault actions (create, unlock, lock, change or replace the master
  password) take effect at once; the timers are saved like any setting.

Saving does, in order:
1. Validate.
2. Rebind the shortcut if it changed.
3. Write config.json.
4. Send the wheel its new tree.
5. Watch the mouse button chosen, with its hold time.
6. Turn starting at sign-in on or off.
7. Update the vault.

A shortcut another app holds fails the save only when the shortcut itself
was changed.

## Process, tray and command line

- **One instance.** `tauri-plugin-single-instance` hands a second launch's
  arguments to the running vrrl:

  | Command | Does |
  |---|---|
  | `vrrl --open` | Opens the wheel (how a desktop shortcut opens it on Wayland) |
  | `vrrl --settings` | Opens Settings |
  | `vrrl` again, no arguments | Opens Settings (the way in when the tray icon isn't visible) |

- **Tray menu:**
  - Open wheel, Settings
  - Lock vault
  - Pause triggers (the shortcut and the mouse button do nothing while
    checked)
  - Quit
- **Closing windows.** Closing the last window doesn't quit; only **Quit**
  does.
- **Start at sign-in** goes through `tauri-plugin-autostart`: the Run key on
  Windows, a LaunchAgent on macOS, XDG autostart on Linux. Turning it on
  from a debug build registers the debug executable.
- **Logs.** In development they go to the terminal. `tauri-plugin-log` also
  writes them to the app's log folder (Windows
  `%LOCALAPPDATA%\com.vrrl.launcher\logs`).
- **Settings window.** It's created when opened and destroyed when closed,
  to free its webview's memory. On macOS, vrrl shows a Dock icon and the
  Edit menu while Settings is open.

## Security model

The vault's security is covered in full under
[The vault → How it's secure](#how-its-secure-threats-and-defences). Beyond
the vault:

- **Per-window permissions.** Each window may call only the commands its
  capability file lists (`src-tauri/capabilities/`). The app's commands are
  declared in `src-tauri/build.rs`, so none is open to a window by default.
- **The pages.**
  - The content security policy allows only vrrl's own scripts, styles and
    fonts, with no remote content and no network connections except Tauri's
    IPC.
  - The frontend is bundled; nothing is loaded from the internet.
- **The network.** vrrl's only requests are for websites' icons. Rust makes
  them, never the pages, and only for sites a saved website item is on, so
  a page can't use them to reach an address of its choosing. An answer is
  checked to start like an image and capped at 256 KB, then reaches the
  page as a `data:` URL, so the content security policy stays closed.
  Settings → General → Website icons turns them off.
- **Starting programs.** External programs are started with fixed argument
  lists (`Command`, `ShellExecuteExW`). User text goes into a shell only in
  script items the user wrote.
- **PowerShell** runs under the user's execution policy. vrrl never bypasses
  it and never changes it.
- **Files.** Config and vault files are written atomically, and are
  owner-only on Unix. A file vrrl can't read is kept aside, never
  overwritten.

## Frontend

- **Two pages.** A Vite multi-page build: `index.html` → `src/wheel/` and
  `settings.html` → `src/settings/`.
- **Svelte 5 runes, no UI library.** Icons are inline SVG. The font is Encode
  Sans (variable width and weight), bundled from
  `@fontsource-variable/encode-sans`.
- **Two engines.** It must render the same in Chromium (WebView2 on Windows)
  and WebKit (WKWebView, WebKitGTK). `vite.config.ts` builds for
  `chrome105` or `safari15` per engine.
- **One Tauri caller.** `src/shared/api.ts` is the only module that touches
  `@tauri-apps/api`. Outside Tauri (checked through `__TAURI_INTERNALS__`,
  never the OS) it answers from `src/shared/fixtures.ts`, with a pretend
  vault.
- **Mirrored types.** `src/shared/types.ts` mirrors the Rust types by hand:
  the item model, `PlatformInfo`, settings, vault status and errors. Keep
  the two in sync.

| Module | Role |
|---|---|
| `wheel/Wheel.svelte` | Feeds input to `intent.ts`, carries out its effects, talks to Rust |
| `wheel/Cylinder.svelte` | Draws one cylinder (also used read-only by Settings' preview) |
| `wheel/intent.ts` | The interaction state machine |
| `wheel/geometry.ts` | Angles, chamber layout, sub-wheel placement, edge turning, paging |
| `wheel/placement.ts` | Where the root goes when the cursor is or isn't known |
| `wheel/unlock.ts`, `UnlockPlate.svelte` | The master-password plate and where it goes |
| `wheel/icons.ts` | Glyphs, which one an item gets, and where its own icon comes from (an app, or a website's site) |
| `shared/appIcons.svelte.ts` | App and website icons, fetched once and kept while the page lives |
| `shared/sound.ts`, `wheel/sounds.ts` | The clicks, made with Web Audio, and which one a change on the wheel makes |
| `wheel/reel.ts` | The easter egg's spin: its timing and where each tick falls |
| `settings/Settings.svelte` | The draft, the typed passwords and the save flow |
| `settings/TreeEditor.svelte`, `ItemForm.svelte`, `AppPicker.svelte`, `IconPicker.svelte`, `Preview.svelte` | The Wheel tab |
| `settings/VaultPanel.svelte`, `vault.ts`, `strength.ts` | The Vault tab, its rules, and the master-password strength rating |
| `settings/GeneralPanel.svelte`, `hotkey.ts` | The General tab and shortcut recording |
| `settings/tree.ts`, `validate.ts` | Tree edits and validation, both pure and tested |

### Browser preview

`npm run dev` serves both pages with fixture data. URL parameters set up a
state to look at or screenshot.

| Page | Parameters |
|---|---|
| Wheel `/` | `at=640,400` (open position), `moves=553,450;400,478` (pointer moves, each followed by enough time for sub-wheels), `keys=1,1` (keys pressed), `bg=%23e8e8e8` (background), `vault=missing\|locked\|unlocked\|unreadable` |
| Settings `/settings.html` | `tab=wheel\|vault\|general`, `select=<item id>`, `add=<type>`, `rename=<text>`, `attempt=1` (try to save), `problem=1` (pretend config.json was broken), `mode=portal\|external`, `pick=<search>` (open the app picker), `vault=…`, `master=<text>` (type a new master password, to see its rating), `mouse=middle\|back\|forward` (choose the mouse button) |

Examples:
- `/?at=640,460&keys=1,1` chooses the first password and shows the
  master-password plate.
- `/settings.html?select=passwords/bank&vault=unlocked` shows a password
  item with the vault open.

In the preview vault, any master password but `wrong` unlocks it.

## Design

The subject is a revolver cylinder, so the visual language comes from
gunsmithing: blued steel, brass and nickel cartridge heads, and the
cylinder locking into place. Materials carry meaning: brass runs
something, nickel holds a secret, and a bare bore is an empty chamber.

| Token | Hex | Role |
|---|---|---|
| Blued steel | `#263445` | the cylinder |
| Steel highlight | `#5B7184` | rims, bore edges, the hub's ring |
| Bore | `#000000` | chamber mouths, and the master-password field |
| Brass | `#C29A48` | items that run something |
| Nickel | `#C8CCD0` | passwords |
| Straw | `#E4CB8A` | hub text, the aim ring, keyboard focus |

- **Motion.** There's one signature motion: the cylinder spins in (260 ms,
  200 ms for sub-wheels) and overshoots by 2.5° before settling. Reduced
  motion makes it a fade, keeps paged cylinders from turning, and the
  password plate and dragged tree rows from sliding. Nothing moves on its
  own.
- **Sound.** Off by default: metal clicks as a cylinder locks in or turns,
  and the hammer as an item is chosen, made in Web Audio rather than sound
  files.
- **Legibility.** A tight shadow past the rim keeps the wheel legible over
  any wallpaper.
- **Settings** is quiet steel grey that follows the system's light or dark
  theme. Brass is rationed to the Save button and the selected row, and the
  cylinder preview is the one bold thing.

The full token tables, decisions and screenshot critiques are in
[`docs/wheel-design.md`](docs/wheel-design.md) and
[`docs/settings-design.md`](docs/settings-design.md).

## Testing and checks

| What | Command |
|---|---|
| Frontend unit tests (Vitest) | `npm test` |
| One test | `npx vitest run src/wheel/placement.test.ts -t "uses the cursor"` |
| Frontend type check | `npm run check` |
| Frontend build | `npm run build` |
| Rust tests (Windows host) | `cargo test --manifest-path ./src-tauri/Cargo.toml` |
| Rust lints (must be clean) | `cargo clippy --manifest-path ./src-tauri/Cargo.toml --all-targets -- -D warnings` |
| Linux build and tests (WSL Ubuntu with Rust and Tauri's Linux libraries) | `wsl -d Ubuntu --shell-type login -- cargo clippy --manifest-path ./src-tauri/Cargo.toml --target-dir ./src-tauri/target/linux --all-targets -- -D warnings`, and the same with `cargo test` |
| Platform boundary | the two `rg` checks under [Architecture](#architecture) |

What the tests cover:
- **Rust core logic**, against `platform/fake.rs`:
  - config parsing, migration, validation and atomic saving
  - the first-run tree
  - the executor for every item type, and the snippet flow with and
    without a change counter
  - the clipboard guard
  - telling a quick click of the mouse button from a hold
  - website icons: which sites are asked, what counts as an image, keeping
    and refreshing them, an unreachable site
  - fitting the Settings window to a crowded screen
  - the vault: round trips, wrong passwords, a changed byte anywhere,
    header parsing, key-setting limits, fresh nonces, idle locking,
    changing the master password, starting over
- **Rust platform helpers** that need no OS:
  - script command lines and PowerShell's CLIXML
  - `.desktop` `Exec` parsing, POSIX quoting, the Linux terminal order
  - which mouse button a Windows hook message is about, the X button
    numbers and the grab's modifier states
  - splitting an address for WinHTTP, and curl's arguments
- **Frontend pure modules:**
  - the intent state machine, geometry, placement, plate placement
  - tree edits, validation, shortcut recording
  - the preview parameters and the vault rules
  - where an item's icon comes from, which sound a change on the wheel
    makes, and when each sound plays (against a fake audio context)

The design is checked by screenshots of the browser preview in light and
dark themes, then in the real app.

Measured on Windows ([`docs/performance.md`](docs/performance.md)): the
release `vrrl.exe` is 5.1 MB; idle in the tray, vrrl and its WebView2
processes use 0.07% CPU on average and 46 MB of private memory together.

## Known limits

- **Windows.** Pasting and the mouse button don't reach windows running as
  administrator (UIPI) unless vrrl runs elevated too.
- **The mouse button.** Apps no longer get drags with the button chosen: a
  middle-button autoscroll or pan opens the wheel instead. A quick click
  still reaches them, a moment later than before.
- **Website icons.** Only `/favicon.ico` is asked for: a site that declares
  its icon only in its page's `<link rel="icon">` shows its first letter.
  Favicons are small, so some look soft at 200%. On Linux and macOS they
  need `curl`, which doesn't follow the desktop's proxy settings (only the
  `https_proxy` variables).
- **macOS:**
  - Needs Accessibility (paste, media keys, the lock shortcut, the mouse
    button) and Automation (System Events, Finder).
  - Transparency uses a private API, so vrrl can't go in the Mac App
    Store.
  - Ad-hoc signed builds lose their permissions on every rebuild.
  - Untested until milestone 9.
- **Linux X11.** Transparency needs a compositing window manager, and the
  tray needs AppIndicator support (GNOME needs the extension).
- **Linux Wayland** (best effort; features the compositor forbids degrade
  openly):
  - Snippets are copied, not pasted.
  - No mouse button opens the wheel: apps can't watch other apps' mouse.
  - The wheel opens where the pointer first moves.
  - There's no always-on-top (a full-screen overlay is used instead).
  - Focus return is up to the compositor.
  - Show desktop isn't available.
  - The shortcut needs the GlobalShortcuts portal or a desktop shortcut to
    `vrrl --open`.
- **WebKitGTK.** Transparency can fail on some NVIDIA setups; try
  `WEBKIT_DISABLE_DMABUF_RENDERER=1`.

## Contributing

- **OS code.** Keep it in `src-tauri/src/platform/<os>/`, behind a trait.
  If the rest of the app needs to know something about the system, add it
  to `Platform` and `PlatformInfo` rather than checking the OS.
- **New commands.** Add a command to `src-tauri/build.rs`
  (`AppManifest::commands`) and to the capability file of each window that
  may call it, or the call is denied.
- **Mirrored types.** Keep `src/shared/types.ts` in step with the Rust
  types, and `validate.ts` with `core::config::validate`.
- **Windows.** Never build a window on the main thread from a sync command
  or an event handler. On Windows that deadlocks, and with the overlay up,
  the desktop freezes. Build from a background task, as
  `settings_window::open` does.
- **Linux code** doesn't compile on Windows. After touching
  `platform/linux/`, build it in WSL with the commands above.
- **Before a change is done:**
  - `npm test`, `npm run check` and `npm run build`
  - Rust tests and clippy
  - the boundary checks

More working notes, gotchas and pinned versions are in
[`CLAUDE.md`](CLAUDE.md). The Linux overlay findings are in
[`docs/linux-overlay-spike.md`](docs/linux-overlay-spike.md).

## License

MIT, as declared in `package.json`.
