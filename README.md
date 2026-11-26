# vrrl

A revolver-style radial launcher for Windows, macOS and Linux, built with Tauri 2 and Svelte 5.

## Develop

```
npm install
npm run tauri dev
```

- `npm test` runs the frontend unit tests (Vitest).
- `npm run check` type-checks the frontend (svelte-check).
- `cargo test --manifest-path ./src-tauri/Cargo.toml` runs the Rust tests.

## Command line

- `vrrl --open` opens the wheel. Bind this to a desktop shortcut where the global hotkey isn't available (Linux Wayland without the GlobalShortcuts portal).
- `vrrl --settings` opens Settings. Starting `vrrl` while it's already running also opens Settings.
