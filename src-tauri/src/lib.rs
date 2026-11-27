mod commands;
mod core;
mod platform;
mod settings_window;
mod tray;
mod wheel;

use std::sync::RwLock;

use tauri::{AppHandle, Manager, RunEvent};

use crate::core::cli::{self, CliAction};
use crate::core::defaults;
use crate::core::triggers::TriggerState;
use crate::platform::{HotkeyMode, Platform};

pub fn run() {
    let platform = platform::detect();
    let native_hotkey = platform.hotkey.mode() == HotkeyMode::Native;

    let mut builder = tauri::Builder::default()
        // Registered first: a second launch hands its arguments to the
        // running instance and exits before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            run_cli_action(app, cli::parse(argv.iter().skip(1)), true);
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ));
    if native_hotkey {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }

    let app = builder
        .manage(platform)
        .manage(wheel::WheelState::default())
        .manage(TriggerState::default())
        .manage(commands::TreeState(RwLock::new(defaults::default_tree())))
        .invoke_handler(tauri::generate_handler![
            commands::get_platform_info,
            commands::get_tree,
            commands::execute,
            commands::hide_wheel,
            commands::open_settings
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            log::info!("vrrl starting on {}", handle.state::<Platform>().describe());
            handle.state::<Platform>().overlay.setup(&handle)?;
            wheel::create(&handle)?;
            tray::create(&handle)?;
            register_hotkey(&handle);

            let args: Vec<String> = std::env::args_os()
                .skip(1)
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            run_cli_action(&handle, cli::parse(&args), false);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building vrrl");

    app.run(|_app, event| {
        // vrrl lives in the tray: closing its last visible window must not
        // quit it. Only "Quit" (an explicit exit code) does.
        if let RunEvent::ExitRequested { api, code: None, .. } = event {
            api.prevent_exit();
        }
    });
}

fn run_cli_action(app: &AppHandle, action: CliAction, from_second_launch: bool) {
    match action {
        CliAction::OpenWheel => wheel::open(app),
        CliAction::OpenSettings => settings_window::open(app),
        // Launching vrrl again opens Settings: the way in when the tray
        // icon isn't visible (e.g. GNOME without AppIndicator support).
        CliAction::None if from_second_launch => settings_window::open(app),
        CliAction::None => {}
    }
}

fn register_hotkey(app: &AppHandle) {
    let platform = app.state::<Platform>();
    // Until Settings exist (milestone 3), the platform default is used.
    let accelerator = platform.default_hotkey;
    let handle = app.clone();
    let result = platform.hotkey.register(
        app,
        accelerator,
        Box::new(move || {
            if !handle.state::<TriggerState>().is_paused() {
                wheel::toggle(&handle);
            }
        }),
    );
    match (result, platform.hotkey.mode()) {
        (Err(e), _) => {
            log::warn!("Couldn't register the wheel shortcut {accelerator}: {e:#}");
            settings_window::open(app);
        }
        (Ok(()), HotkeyMode::Native) => {
            log::info!("vrrl is running in the tray. Press {accelerator} to open the wheel.");
        }
        (Ok(()), _) => {
            log::info!("vrrl is running in the tray. Asking the desktop to bind the wheel shortcut.");
        }
    }
}
