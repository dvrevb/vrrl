fn main() {
    // Declaring the app's commands makes them subject to per-window
    // capabilities (see `capabilities/*.json`) instead of open to every window.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_platform_info",
            "get_tree",
            "execute",
            "hide_wheel",
            "open_settings",
            "get_config",
            "save_config",
            "app_icon",
            "list_installed_apps",
        ]),
    ))
    .expect("failed to run tauri-build");
}
