//! System and media actions both Linux sessions share. Power goes through
//! logind (`loginctl`, `systemctl`), media through MPRIS on the session
//! bus, volume through PipeWire (`wpctl`) or PulseAudio (`pactl`).

use std::process::Command;

use anyhow::{Context, bail};
use ashpd::desktop::ResponseError;
use ashpd::desktop::screenshot::Screenshot;
use ashpd::zbus;

use super::xdg;
use crate::core::model::SystemAction;
use crate::platform::System;
use crate::platform::unix::{run_to_end, spawn_detached};

const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
const TASK_MANAGERS: &[&str] = &[
    "gnome-system-monitor",
    "plasma-systemmonitor",
    "ksysguard",
    "xfce4-taskmanager",
    "mate-system-monitor",
    "lxtask",
];

pub struct LinuxSystem;

impl System for LinuxSystem {
    fn run(&self, action: SystemAction) -> anyhow::Result<()> {
        run(action)
    }
}

pub fn run(action: SystemAction) -> anyhow::Result<()> {
    use SystemAction::*;
    match action {
        Lock => run_to_end(Command::new("loginctl").arg("lock-session")).map(drop),
        Sleep => systemctl("suspend"),
        Restart => systemctl("reboot"),
        Shutdown => systemctl("poweroff"),
        PlayPause => media("PlayPause"),
        NextTrack => media("Next"),
        PreviousTrack => media("Previous"),
        Mute => volume(Volume::Mute),
        VolumeUp => volume(Volume::Up),
        VolumeDown => volume(Volume::Down),
        Screenshot => tauri::async_runtime::block_on(screenshot()),
        ShowDesktop => bail!("This desktop has no way for apps to show the desktop."),
        TaskManager => {
            let program = xdg::find_program(TASK_MANAGERS).context("No system monitor app was found.")?;
            spawn_detached(&mut Command::new(program))
        }
        EmptyTrash => run_to_end(Command::new("gio").args(["trash", "--empty"])).map(drop),
        ToggleDarkMode => toggle_dark_mode(),
    }
}

/// logind may ask for a password (polkit) first.
fn systemctl(verb: &str) -> anyhow::Result<()> {
    run_to_end(Command::new("systemctl").arg(verb)).map(drop)
}

fn media(method: &str) -> anyhow::Result<()> {
    tauri::async_runtime::block_on(mpris(method))
}

/// Send `method` to the player that's playing, else to the first one.
async fn mpris(method: &str) -> anyhow::Result<()> {
    let connection = zbus::Connection::session().await?;
    let names = zbus::fdo::DBusProxy::new(&connection).await?.list_names().await?;
    let mut chosen = None;
    for name in names.iter().filter(|n| n.as_str().starts_with(MPRIS_PREFIX)) {
        let player = zbus::Proxy::new(
            &connection,
            name.as_str().to_owned(),
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
        )
        .await?;
        let playing = player.get_property::<String>("PlaybackStatus").await.is_ok_and(|s| s == "Playing");
        if playing {
            chosen = Some(player);
            break;
        }
        chosen.get_or_insert(player);
    }
    let Some(player) = chosen else {
        bail!("No media player is running.");
    };
    player.call_method(method, &()).await?;
    Ok(())
}

enum Volume {
    Up,
    Down,
    Mute,
}

fn volume(change: Volume) -> anyhow::Result<()> {
    if xdg::find_program(&["wpctl"]).is_some() {
        let args: &[&str] = match change {
            Volume::Up => &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"],
            Volume::Down => &["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"],
            Volume::Mute => &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"],
        };
        return run_to_end(Command::new("wpctl").args(args)).map(drop);
    }
    if xdg::find_program(&["pactl"]).is_some() {
        let args: &[&str] = match change {
            Volume::Up => &["set-sink-volume", "@DEFAULT_SINK@", "+5%"],
            Volume::Down => &["set-sink-volume", "@DEFAULT_SINK@", "-5%"],
            Volume::Mute => &["set-sink-mute", "@DEFAULT_SINK@", "toggle"],
        };
        return run_to_end(Command::new("pactl").args(args)).map(drop);
    }
    bail!("Neither wpctl (PipeWire) nor pactl (PulseAudio) was found.");
}

/// The desktop's own screenshot tool, through the Screenshot portal.
async fn screenshot() -> anyhow::Result<()> {
    let request = Screenshot::request().interactive(true).modal(false).send().await?;
    match request.response() {
        Ok(_) | Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

fn toggle_dark_mode() -> anyhow::Result<()> {
    if xdg::current_desktops().iter().any(|d| d == "KDE") {
        let current = ["kreadconfig6", "kreadconfig5"]
            .into_iter()
            .find_map(|program| {
                run_to_end(Command::new(program).args(["--file", "kdeglobals", "--group", "General", "--key", "ColorScheme"]))
                    .ok()
            })
            .unwrap_or_default();
        let next = if current.to_lowercase().contains("dark") { "BreezeLight" } else { "BreezeDark" };
        return run_to_end(Command::new("plasma-apply-colorscheme").arg(next)).map(drop);
    }
    if xdg::find_program(&["gsettings"]).is_some() {
        const SCHEMA: &str = "org.gnome.desktop.interface";
        let current = run_to_end(Command::new("gsettings").args(["get", SCHEMA, "color-scheme"]))?;
        let next = if current.contains("prefer-dark") { "default" } else { "prefer-dark" };
        return run_to_end(Command::new("gsettings").args(["set", SCHEMA, "color-scheme", next])).map(drop);
    }
    bail!("vrrl can switch dark mode on GNOME and KDE.");
}
