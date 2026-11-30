# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

vrrl is a revolver-style radial launcher, a "gun spin" wheel that opens at the cursor. It's built with Tauri 2 (Rust) and Svelte 5 on plain Vite: not SvelteKit, even though the Tauri template now generates SvelteKit. It targets Windows, macOS and Linux (X11 and Wayland). The app lives in the tray. No window appears until the wheel opens (default `Ctrl+Alt+Space`; `⌘⇧Space` on macOS).

## Commands

Frontend (repo root):
- `npm run tauri dev`: runs the app. Vite serves on `127.0.0.1:1420`, Rust logs go to the terminal, and Rust files rebuild on change.
- `npm test`: Vitest. Single test: `npx vitest run src/wheel/placement.test.ts -t "uses the cursor"`.
- `npm run check`: svelte-check (type-check).
- `npm run build`: builds the frontend into `dist/` (two pages, wheel and settings).
- `npm run tauri build`: the release build and its installer. On Windows that's NSIS only, per user (`src-tauri/tauri.windows.conf.json`, merged over `tauri.conf.json`); `src-tauri/installer-hooks.nsh` adds to its uninstaller. `npm run tauri bundle` packages an existing release build again. Tauri's generated script is `src-tauri/target/release/nsis/x64/installer.nsi`: read it to see what the installer already does.
- `npm run dev` alone: renders the UI in a normal browser using fixture data (see `src/shared/api.ts`). Use it for screenshots. Both pages set up a scripted state from the URL:
  - Wheel: `/?at=640,400&moves=553,450;400,478&keys=ArrowRight&bg=%23e8e8e8` (see `src/wheel/preview.ts`).
  - Settings: `/settings.html?select=websites/github&rename=Hub&attempt=1`, `?tab=general&mode=external&problem=1`, `?tab=general&mouse=middle` for the mouse-hold rows, or `?select=apps/code&pick=` for the app picker (see `src/settings/preview.ts`).
  - The pretend vault: `vault=missing|locked|unlocked|unreadable` on either page (locked by default; any master password but "wrong" unlocks it). `/?at=640,460&keys=1,1` chooses the first password, which shows the master-password plate; `/settings.html?tab=vault`. `/settings.html?tab=vault&vault=missing&master=password123` types a new master password to show its strength rating.
  - Fixture app and site icons (`fixtureIcons` by path, `fixtureSiteIcons` by origin) are SVG stand-ins, so preview screenshots show full-colour icons.

Rust (Windows host):
- `cargo test --manifest-path ./src-tauri/Cargo.toml`. Single test: append a name filter, e.g. `cli::tests::last_recognised_argument_wins`.
- `cargo clippy --manifest-path ./src-tauri/Cargo.toml --all-targets -- -D warnings`. Must be clean.

Linux code doesn't compile on Windows. After touching `src-tauri/src/platform/linux/` (or anything it uses), build it in WSL Ubuntu, which has Rust and Tauri's Linux libraries installed. `--shell-type login` puts cargo on PATH without a nested `bash -c`. Use a separate target dir:
- `wsl -d Ubuntu --shell-type login -- cargo clippy --manifest-path ./src-tauri/Cargo.toml --target-dir ./src-tauri/target/linux --all-targets -- -D warnings`
- Same form with `cargo test` for the Linux tests.
- To run under WSLg: run `npm run build` first, then `cargo build ... --target-dir ./src-tauri/target/linux --features tauri/custom-protocol`, then run `./src-tauri/target/linux/debug/vrrl`, and open the wheel with a second `vrrl --open`. WSLg isn't a real GNOME or KDE desktop, so don't treat its results as proof (see `docs/linux-overlay-spike.md`).

macOS code isn't compiled anywhere until it's built on a real Mac.

Boundary checks (both must return nothing):
- `rg "cfg\((windows|unix|target_os)" ./src-tauri/src --glob '!**/platform/**'`
- `rg "navigator\.(platform|userAgent)|plugin-os" ./src`

## Architecture

```
src/ (Svelte)  ──invoke / events──▶  commands.rs  ──▶  core/ (pure logic)
                                          │
                     wheel.rs, settings_window.rs, tray.rs, lib.rs
                                          │ traits
                              platform/{windows, macos, linux/x11, linux/wayland}
```

### Platform isolation (the main rule)

- All OS-specific code lives under `src-tauri/src/platform/`. `#[cfg(windows | target_os = …)]` may appear only there and in `Cargo.toml` target dependency tables.
- `core/`, `commands.rs`, the window modules and the frontend never branch on the OS.
- `platform/mod.rs` defines the traits and the `Platform` struct that `detect()` builds once. The traits are `Overlay`, `Hotkey`, `Storage` (bytes, with text helpers), `Launcher` (URLs, paths, apps, scripts, the installed-app list, icons, first-run apps), `System`, `Clipboard` (text, a password copy kept out of clipboard history, clear), `Input` (paste → `Pasted | CopiedOnly`), `Notifier`, `Web` (fetch a small file from a site: its icon), `SessionWatcher` (session locked, going to sleep) and `MouseHook` (`Option`, `None` on Wayland: watch a button, hold back presses, pass a quick click on, full-screen check), with more added per milestone. Besides the trait objects, `Platform` carries per-OS data: modifier labels, the default shortcut, the shells scripts can use, and the system actions it supports. (`Platform.session` is the X11/Wayland enum; the watcher is `session_watcher`.)
- Trait methods return `anyhow::Result` with messages meant for the user ("The system cannot find the file specified"); callers say what was being done. On Windows, `shell::os_error` turns a `windows::core::Error` into its message without the code.
  - The OS is chosen at compile time.
  - Linux picks X11 or Wayland at runtime from `XDG_SESSION_TYPE` / `WAYLAND_DISPLAY`. The session type decides, not the GDK backend.
- `platform/common.rs` and `platform/native_hotkey.rs` are shared helpers built on Tauri's cross-platform API (no `cfg`). `native_hotkey` wraps the global-shortcut plugin and is used by Windows, macOS and X11. Registering again replaces the bound shortcut; if the new one can't be bound, the old one is restored.
- `platform/file_storage.rs` is the `Storage` every OS uses: write a temp file, sync, rename over the target. Its few Unix-only lines (0600 permissions, syncing the folder) sit behind `cfg` inside it.
  - Wayland uses the XDG GlobalShortcuts portal (`ashpd`). If the portal is missing, it falls back to "external" mode: the user binds `vrrl --open` in their desktop.
  - `lib.rs` registers the global-shortcut plugin only when the hotkey mode is `Native`.
- `platform/unix.rs` (`cfg(unix)`, Linux and macOS) holds detached spawning (own process group, reaped by a thread), `run_to_end`, shell argv per `Shell`, and POSIX quoting. Its tests run in WSL.
- Per OS, actions live in: Windows `windows/{shell,launch,apps,icons,system,clipboard,keys,notify,com}.rs` (`ShellExecuteExW`, AppsFolder, shell-item icons → PNG, WinRT toasts; `Com::init()` before shell/COM calls on any thread); Linux `linux/{xdg,desktop_entry,launch,icons,system,clipboard}.rs` shared by both sessions, plus `x11/input.rs` (XTest paste, `_NET_SHOWING_DESKTOP`); macOS `macos/{launch,system}.rs` (`open`, osascript, objc2; uncompiled until milestone 9).
- Mouse hold: Windows `windows/mouse_hook.rs` (`WH_MOUSE_LL` on its own thread, installed only while a button is chosen; replayed clicks carry `REPLAYED` in `dwExtraInfo`; `SHQueryUserNotificationState`); X11 `x11/mouse_hook.rs` (synchronous passive grab on the root with lock-key modifiers only, `REPLAY_POINTER` for presses left to apps, XTest clicks with the grab lifted, `ungrab_pointer` once the wheel opens and the release from XInput 2 raw events; needs x11rb's `xinput` feature); macOS `macos/mouse_hook.rs` (event tap on its own `CFRunLoop`, uncompiled until milestone 9).
- Website icons (`Web`): Windows `windows/web.rs` (WinHTTP, automatic proxy, so the system's proxy settings apply); Linux and macOS `unix.rs` `CurlWeb` (`curl --disable …`, http/https only). The webview never fetches anything: icons reach it as `data:` URLs, so the CSP stays closed.
- Session watching: Windows `windows/session.rs` (a hidden top-level window on its own thread: `WTSRegisterSessionNotification` + `WM_POWERBROADCAST`; a message-only window wouldn't get the power broadcast); Linux `linux/session.rs` (logind `Lock`, `LockedHint`, `PrepareForSleep`); macOS `macos/session.rs` (`com.apple.screenIsLocked`, `NSWorkspaceWillSleepNotification`, block2).
- A password copy: Windows adds the `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` = 0 and `CanUploadToCloudClipboard` = 0 formats (and empties the clipboard if it can't); Linux sets `x-kde-passwordManagerHint` (arboard `exclude_from_history`); macOS uses `CurrentHostOnly` plus the nspasteboard.org concealed/transient types.
- zbus on Linux (MPRIS, notifications) is `ashpd::zbus`, the same zbus 5 as Tauri's stack. That's why there's no `tauri-plugin-notification`: its notify-rust pulls zbus 6.
- The frontend learns what the OS supports only through `get_platform_info` → `PlatformInfo`: features, hotkey mode, modifier labels and so on.
  - `PlatformInfo` (serde, camelCase) is mirrored by hand in `src/shared/types.ts`. Keep the two in sync.

### Wheel lifecycle

- `wheel.rs` creates the `wheel` window hidden at startup: transparent, undecorated, always on top, no taskbar entry.
- **Open:**
  1. `Overlay::capture()` records the cursor, its monitor and the previously focused window.
  2. `Overlay::show_wheel()` sizes the window to that monitor and shows it.
  3. Rust emits `wheel://open` with the cursor converted to CSS pixels (`core::geometry::cursor_in_window`), or `null` when unknown (Wayland).
- **Frontend placement** (`src/wheel/placement.ts`): the cursor from Rust, else the first pointer event, else the center after 50 ms.
- **Closing:**
  - Esc or a click on empty space calls `hide_wheel(restoreFocus: true)`.
  - Losing focus hides the wheel without restoring focus.
  - Rust emits `wheel://close` so the frontend clears its state.
- **Running an item** (`execute`): hide the wheel and restore focus first, then `actions::run_in_background` runs it on its own thread through `core::executor::Runner` (`~` expansion, script folders, the snippet paste flow with `core::clipboard::Mark` deciding whether to put the old text back). Failures, and "copied, press Ctrl+V" where pasting isn't possible, become notifications via `Notifier`, since the wheel is gone by then.
- **Mouse hold** (`mouse_hold.rs`, `core/hold.rs`): the hook calls the `HoldSink` on its own thread for each press and release of the chosen button, and it must answer at once whether to hold the event back (Windows drops slow hooks). The sink asks `HoldDetector` and leaves the rest to the `mouse-hold` timer thread, asleep until a press: it opens the wheel when the hold time is up (then `MouseHook::holding`), passes quick clicks on (`MouseHook::click`), and emits `wheel://release` when a hold ends, which the page handles with `intent.ts` `release` (a chamber is chosen as by a click, a hub keeps the wheel open, outside closes it). A press while triggers are paused, while the wheel is shown (`wheel::is_shown`, an atomic, since asking the window waits for the main thread) or behind a full-screen app (`pauseInFullscreen`) is left to the app. `save_config` re-applies the settings (`mouse_hold::apply`).
- Sleep, Restart, Shut down and Empty trash need a second click in the wheel (`intent.ts` `armed`); Rust doesn't check this. On Windows, Empty trash also shows Windows' own question; answering No isn't reported as a failure.
- PowerShell scripts run under the user's execution policy (no `-ExecutionPolicy Bypass`): a `.ps1` file the policy blocks doesn't run. Commands (`-EncodedCommand`) aren't script files and aren't blocked.
- A hidden script is waited for (it's on the action's own thread); if it exits with an error, `platform/script_failure.rs` turns the first line of its error output (plain, or Windows PowerShell's CLIXML) into the notification. A script in a window is left to the user.
- When the execution policy blocked it (detected by `about_Execution_Policies` / `UnauthorizedAccess`, which stay English in every locale), Windows' notification explains how to allow local scripts instead (`windows/launch.rs` `POLICY_HELP`), and Settings shows the same under a Windows PowerShell script-file item (`src/settings/scripts.ts`). vrrl never changes the policy itself.
- App icons: `app_icon(path)` returns a `data:` URL (cached in `actions::IconCache` for the process's life). The frontend's `src/shared/appIcons.svelte.ts` keeps them reactive; the wheel preloads its tree's icons.
- Website icons: `site_icon(address)` returns the site's `/favicon.ico` as a `data:` URL (`core/site_icon.rs`): only for sites a saved website item is on (`is_listed`, so a half-typed address in Settings asks nothing), only when `siteIcons` is on, only bytes that start like PNG/ICO/GIF/JPEG/WebP, at most 256 KB. Kept in `app_cache_dir()/site-icons/` (8-byte fetch time + image) and fetched again after 30 days; `actions::SiteIconCache` keeps answers in memory except unreachable sites. The frontend keys them by origin (`icons.ts` `siteOf`), draws them inside the primer (apps cover the head), and calls `refreshSiteIcons` after each save (Settings) or tree change (wheel).
- Sound (`clickSound`, off by default): `wheel://open` carries `click`; `src/shared/sound.ts` `play(sound, delay)` makes `lock` (root, at `LOCK_MS`), `subLock` (`SUB_LOCK_MS`), `tick` (a turn) and `hammer` (an item chosen) with Web Audio (a richer modal version sounded like glass; see `docs/wheel-design.md`), the locks at `FADE_MS` under reduced motion, and suspends the context 300 ms after each. `src/wheel/sounds.ts` `listen` compares the open levels' keys and `spinSeq` with what it last heard; `Wheel.svelte` runs it in an `$effect` and plays the hammer on `execute`, `copyUsername` and a successful password copy.
- Easter egg: holding the left button on a cylinder's hub (`intent.ts` `hubAt` gives its depth) for `REEL_HOLD_MS` flicks that cylinder round (`src/wheel/reel.ts`: whole turns, steady slowing, caught still moving). `Wheel.svelte` bumps that `Cylinder`'s `reel` prop (counts kept by level key) and queues the ticks and the `reload` sound with `playAll`, whatever the Sound setting; it ignores input except Esc while it spins, and swallows the click that ends the hold so Settings doesn't open. Reduced motion: the sound only. The click relies on wry's default WebView2 arguments, which include `--autoplay-policy=no-user-gesture-required` (wry's `autoplay` defaults to true); passing `additional_browser_args` replaces them, so keep that flag if you ever do.
- On Windows, `Overlay::wheel_hidden` sets the wheel's WebView2 memory target to low and `show_wheel` sets it back to normal first (`webview2-com`, same version as Tauri's).
- Password items don't go through `execute`. Choosing one calls `copy_secret(id)`; right-click or Shift+Enter calls `copy_username(id)`. A locked or missing vault comes back as an error and the wheel stays open: `UnlockPlate.svelte` asks for the master password beside the cylinder holding the password (`unlock.ts` places it clear of the other open cylinders; a hub is too small for a field), then copies. Other failures close the wheel and become notifications.

### Vault

- `core/vault.rs`: `vault.bin` next to config.json. Header `vrrlvalt`, layout 1, Argon2id cost (64 MiB, 3 passes, 1 lane), 16-byte salt, 12-byte nonce (fresh every save), then AES-256-GCM over JSON `{secrets: {secretRef: password}}`, with the whole header as associated data. The JSON is padded with spaces to the next power of two, at least 1 KiB, so the file's size doesn't give away a password's length; JSON allows trailing whitespace, so unpadded files from before still open (`padded` sizes its buffer once, so no copy is left in freed memory). A file asking for more than `MAX_KDF` is refused as unreadable.
- While unlocked only the key and the sealed bytes stay in memory (`Zeroizing`; the key is a `Box` that Argon2 fills in place, so moving it copies only a pointer); a password is decrypted when needed. Status (`missing | locked | unlocked | unreadable`, plus the stored refs while unlocked) goes to the frontend; passwords never reach the wheel's webview. Settings may read one with `vault_reveal`.
- `VaultError` serializes as `{kind, message}`. Starting over (`vault_create` with `replace`) moves the old file aside as `vault.old.bin` (`vault.old-2.bin`, …), never deletes it. `create` never writes over a file that appeared since startup.
- `passwords.rs` runs it in the app: `vault://status` to every window and the tray's Lock vault item on every change; an idle thread per unlock (checks at least every 60 s, `lock_if_idle` with the unlock's session number); `SessionWatcher` events lock it.
- `core/clipboard.rs` `SecretClip`: a copied password is cleared after `clipboardClearSeconds` unless something else was copied since (the `Mark` logic, with a per-run keyed hash where there's no change counter); also when the vault locks and on `RunEvent::Exit`.
- Settings saves passwords with the config: `save_config` takes `secrets` (ref → password). It writes config.json first, then the vault (so a failed vault write loses no item), and removes the passwords of items deleted in that save only (never "everything not in the tree", which would wipe the vault after a config reset). Typed passwords need the vault unlocked; with it unlocked, a password item without a stored or typed password is a validation problem (`secret`), checked by both validators.
- Argon2 and blake2 build with `opt-level = 3` in the dev profile; unoptimized, unlocking takes seconds. Tests use Argon2's smallest cost.
- The `settings` window is created on demand and destroyed on close. It opens at 1120×720, capped at 90% of the primary monitor's work area (`core::geometry::fit_window`), so it fits a 1080p screen at 150–200%. On macOS, `Overlay::settings_opened` / `settings_closed` switch the activation policy (Regular while Settings is open).

### Config

- `config.json` lives in Tauri's `app_config_dir()`: `{version, settings, root}`. `core/config.rs` parses it (rejecting unknown or newer layout versions), validates it, and holds it in `ConfigState`, managed in `setup` before any window opens.
- First run writes the per-OS defaults (`core/defaults.rs`: apps from `Launcher::default_apps`; only supported system actions; Documents and Downloads from Tauri's path API, written `~`-relative when inside home).
- New settings get a serde default (`Settings`'s `Default`), so older files keep loading without a version bump.
- An unreadable file is renamed to `config.broken.json`, never overwritten. vrrl starts with the defaults and Settings shows a banner saying so.
- The file is read only at startup. Hand edits made while vrrl runs apply at the next start.
- Items whose `platforms` exclude this OS stay in the file but never reach the wheel: `get_tree` and `execute` use `ConfigState::wheel_tree()`.
- `save_config` (Settings): validate → rebind the shortcut if it changed → write → emit `wheel://tree` with the new tree to the wheel → set autostart. A shortcut taken by another app fails the save only when the shortcut itself was changed. Autostart is kept by the OS (autostart plugin), not in config.json.
- Validation runs twice: `src/settings/validate.ts` as the user types, and `core::config::validate` on save. Keep the two rule sets in step.

### Process and CLI

- `tauri-plugin-single-instance` forwards a second launch's arguments to the running app (`core/cli.rs`):
  - `--open` opens the wheel.
  - `--settings` opens Settings.
  - No arguments on a second launch also opens Settings.
- `RunEvent::ExitRequested` without an exit code is prevented. Only the tray's Quit exits.

### Permissions

- App commands are declared in `src-tauri/build.rs` (`AppManifest::commands`). Each window's allowed commands are listed in `src-tauri/capabilities/{wheel,settings}.json`.
- A new command must be added to both places, or the webview's call is denied.
- Settings also has `core:window:allow-destroy`: once JS listens for close requests, the window closes only when JS destroys it (after asking about unsaved changes). It has `dialog:allow-open` for the Browse… buttons (`tauri-plugin-dialog`).
- The wheel may copy passwords and unlock the vault, never read a password; only Settings has `vault_reveal`, `vault_create`, `vault_change_password` and `vault_lock`.
- `settings_window::open(app, Some(Tab::Vault))` opens Settings on a tab: a new window learns it from an initialization script (`window.vrrlOpeningTab`, read by `openingTab()`), an open one from `settings://show-tab`.
- The CSP is strict (`tauri.conf.json`). `devCsp` additionally allows Vite's HMR websocket.

### Frontend

- Vite multi-page: `index.html` → `src/wheel/`, `settings.html` → `src/settings/`.
- Wheel: `intent.ts` is the interaction state machine (pure functions over an `Intent`, returning effects; time is passed in). `geometry.ts` holds the layout math. `Wheel.svelte` feeds them events and runs the effects. `Cylinder.svelte` draws one cylinder. Design tokens and the reasons behind them are in `docs/wheel-design.md`.
- Settings: `Settings.svelte` holds a `$state` draft of the config, the typed passwords (a `SvelteMap` by `secretRef`, kept out of the draft) and the save flow. `TreeEditor`, `ItemForm` (with `AppPicker`), `Preview` (the wheel's `Cylinder`, read-only), `VaultPanel` and `GeneralPanel` edit it in place. Vault actions (create, unlock, lock, change or replace the master password) take effect at once; the two vault timers are draft settings. Master passwords stay in the DOM fields, not in component state. A new master password is rated as it's typed by `strength.ts` (zxcvbn-ts, its dictionaries loaded by dynamic `import()` on first focus, about 1.7 MB): score 0–1 is refused by `masterPasswordProblem`, 2 warned, 3 fair, 4 strong. Only the rating is kept, and this check (like the 8-character minimum) is Settings-only; Rust doesn't repeat it. The pure logic is in `tree.ts` (tree edits, dropped files → items), `validate.ts` and `hotkey.ts` (recording shortcuts as `KeyboardEvent.code` names, which `native_hotkey.rs`'s tests check the plugin parses). Design notes are in `docs/settings-design.md`.
- The item model (`Item`, a `type`-tagged union) lives in `src-tauri/src/core/model.rs` and is mirrored by hand in `src/shared/types.ts`.
- `src/shared/api.ts` is the only place that touches `@tauri-apps/api`. Outside Tauri (checked via `__TAURI_INTERNALS__`, never the OS) it serves `src/shared/fixtures.ts`.
- `vite.config.ts` picks the build target per webview engine (`chrome105` for WebView2, `safari15` for WebKit). The code must work in both Chromium and WebKit.

## Gotchas

- Never build a window (`WebviewWindowBuilder::build`) on the main thread from a sync command or an event handler. On Windows that deadlocks, and with the topmost wheel overlay still showing, the whole desktop freezes. Build from a background task, as `settings_window::open` does, or use an `async` command.
- The Rust module `core` shadows the `core` crate. Refer to it as `crate::core::…`.
- Inside `platform/windows/`, refer to the windows crate as `::windows::…`, because the module itself is named `windows`.
- Enum variants that only another OS constructs (`Os`, `Session`, `HotkeyMode`) carry `#[allow(dead_code, reason = …)]`. Expect the same for new cross-OS enums.
- Version pins:
  - `windows` 0.62 matches Tauri's version.
  - `ashpd` 0.13: 0.14 would pull in zbus 6 next to Tauri's zbus 5.
- PowerShell strips inner double quotes passed to native programs. `cargo add --target 'cfg(target_os = "linux")'` writes a broken manifest, so edit `Cargo.toml` target tables by hand.
- TypeScript 6 defaults `types` to `[]`. `tsconfig.json` lists `svelte`, `vite/client` and `node` explicitly.

## Project plan

Work follows a milestone plan:
1. shell + platform layer
2. wheel UI
3. config + Settings
4. actions
5. vault
6. mouse-hold trigger
7. polish
8. Linux bring-up
9. macOS bring-up

Rules for it:
- Milestones 2–7 are done when they work on Windows. Linux and macOS modules are written alongside, behind the same traits, and verified in milestones 8 and 9.
- Wayland is best-effort: features the compositor forbids degrade openly (copy instead of paste, no mouse-hold trigger, placement at the pointer) instead of being faked.
- UI design work (milestones 2, 3 and 7) starts by loading the `frontend-design` skill and following its process.
- `docs/linux-overlay-spike.md` records what's been verified on Linux so far and the questions still open for milestone 8.
