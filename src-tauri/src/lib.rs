mod actions;
mod commands;
mod core;
mod mouse_hold;
mod passwords;
mod platform;
mod settings_window;
mod tray;
mod wheel;

use tauri::{AppHandle, Manager, RunEvent};

use crate::core::cli::{self, CliAction};
use crate::core::config::{self, ConfigState};
use crate::core::defaults::{self, Machine};
use crate::core::triggers::TriggerState;
use crate::passwords::Passwords;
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
        ))
        // Settings' Browse… buttons.
        .plugin(tauri_plugin_dialog::init());
    if native_hotkey {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }

    let app = builder
        .manage(platform)
        .manage(wheel::WheelState::default())
        .manage(TriggerState::default())
        .manage(actions::IconCache::default())
        .manage(actions::SiteIconCache::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_platform_info,
            commands::get_tree,
            commands::execute,
            commands::hide_wheel,
            commands::open_settings,
            commands::get_config,
            commands::save_config,
            commands::app_icon,
            commands::site_icon,
            commands::list_installed_apps,
            commands::copy_secret,
            commands::copy_username,
            commands::vault_status,
            commands::vault_unlock,
            commands::vault_create,
            commands::vault_change_password,
            commands::vault_lock,
            commands::vault_reveal
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            log::info!("vrrl starting on {}", handle.state::<Platform>().describe());
            handle.manage(load_config(&handle)?);
            handle.manage(Passwords::load(&handle)?);
            handle.state::<Platform>().overlay.setup(&handle)?;
            wheel::create(&handle)?;
            tray::create(&handle)?;
            register_hotkey(&handle);
            mouse_hold::start(&handle);
            passwords::watch_session(&handle);

            let args: Vec<String> = std::env::args_os()
                .skip(1)
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            run_cli_action(&handle, cli::parse(&args), false);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building vrrl");

    app.run(|app, event| match event {
        // vrrl lives in the tray: closing its last visible window must not
        // quit it. Only "Quit" (an explicit exit code) does.
        RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        RunEvent::Exit => passwords::on_exit(app),
        _ => {}
    });
}

fn run_cli_action(app: &AppHandle, action: CliAction, from_second_launch: bool) {
    match action {
        CliAction::OpenWheel => wheel::open(app),
        CliAction::OpenSettings => settings_window::open(app, None),
        // Launching vrrl again opens Settings: the way in when the tray
        // icon isn't visible (e.g. GNOME without AppIndicator support).
        CliAction::None if from_second_launch => settings_window::open(app, None),
        CliAction::None => {}
    }
}

fn load_config(app: &AppHandle) -> anyhow::Result<ConfigState> {
    let platform = app.state::<Platform>();
    let paths = app.path();
    let path = paths.app_config_dir()?.join(config::FILE_NAME);
    let state = ConfigState::load(&*platform.storage, path, platform.os, || {
        defaults::default_config(&Machine {
            system_actions: platform.system_actions,
            apps: platform.launcher.default_apps(),
            home: paths.home_dir().ok(),
            documents: paths.document_dir().ok(),
            downloads: paths.download_dir().ok(),
        })
    });
    log::info!("Using {}", state.path().display());
    Ok(state)
}

fn register_hotkey(app: &AppHandle) {
    let platform = app.state::<Platform>();
    let saved = app.state::<ConfigState>().config().settings.hotkey;
    let accelerator = saved.as_deref().unwrap_or(platform.default_hotkey);
    let result = platform.hotkey.register(app, accelerator, wheel::hotkey_trigger(app));
    match (result, platform.hotkey.mode()) {
        (Err(e), _) => {
            log::warn!("Couldn't register the wheel shortcut {accelerator}: {e:#}");
            settings_window::open(app, None);
        }
        (Ok(()), HotkeyMode::Native) => {
            log::info!("vrrl is running in the tray. Press {accelerator} to open the wheel.");
        }
        (Ok(()), _) => {
            log::info!("vrrl is running in the tray. Asking the desktop to bind the wheel shortcut.");
        }
    }
}
