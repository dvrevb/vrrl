//! System and media actions on Windows.

use std::ffi::c_void;

use ::windows::Win32::Foundation::{CloseHandle, E_ABORT, ERROR_CANCELLED, HANDLE, LPARAM, LUID, WPARAM};
use ::windows::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use ::windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use ::windows::Win32::System::Power::SetSuspendState;
use ::windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW};
use ::windows::Win32::System::Shutdown::{
    EWX_POWEROFF, EWX_REBOOT, EWX_SHUTDOWN, EXIT_WINDOWS_FLAGS, ExitWindowsEx, LockWorkStation,
    SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_OTHER, SHTDN_REASON_MINOR_OTHER,
};
use ::windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use ::windows::Win32::UI::Shell::{IShellDispatch4, SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW, Shell};
use ::windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE};
use ::windows::core::{HRESULT, PCWSTR, w};
use anyhow::bail;

use super::com::Com;
use super::keys::tap_media;
use super::shell::{open, os_error};
use crate::core::model::SystemAction;
use crate::platform::System;

const PERSONALIZE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

pub struct WindowsSystem;

impl System for WindowsSystem {
    fn run(&self, action: SystemAction) -> anyhow::Result<()> {
        use SystemAction::*;
        match action {
            // SAFETY (all `unsafe` below): plain calls without pointer
            // arguments, or with pointers to locals that outlive them.
            Lock => unsafe { LockWorkStation() }.map_err(os_error),
            Sleep => {
                if !unsafe { SetSuspendState(false, false, false) } {
                    return Err(os_error(::windows::core::Error::from_thread()));
                }
                Ok(())
            }
            Restart => exit_windows(EWX_REBOOT),
            Shutdown => exit_windows(EWX_SHUTDOWN | EWX_POWEROFF),
            PlayPause => tap_media(VK_MEDIA_PLAY_PAUSE),
            NextTrack => tap_media(VK_MEDIA_NEXT_TRACK),
            PreviousTrack => tap_media(VK_MEDIA_PREV_TRACK),
            Mute => tap_media(VK_VOLUME_MUTE),
            VolumeUp => tap_media(VK_VOLUME_UP),
            VolumeDown => tap_media(VK_VOLUME_DOWN),
            Screenshot => open("ms-screenclip:", None, None),
            ShowDesktop => show_desktop(),
            TaskManager => open("taskmgr.exe", None, None),
            EmptyTrash => empty_recycle_bin(),
            ToggleDarkMode => toggle_dark_mode(),
        }
    }
}

/// Restart or shut down the way Start does: apps may still ask to save work.
fn exit_windows(flags: EXIT_WINDOWS_FLAGS) -> anyhow::Result<()> {
    enable_shutdown_privilege()?;
    let reason = SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_MINOR_OTHER | SHTDN_REASON_FLAG_PLANNED;
    // SAFETY: no pointer arguments.
    unsafe { ExitWindowsEx(flags, reason) }.map_err(os_error)
}

fn enable_shutdown_privilege() -> anyhow::Result<()> {
    // SAFETY: the token handle is closed below; the structures are locals.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).map_err(os_error)?;
        let mut luid = LUID::default();
        let result = LookupPrivilegeValueW(PCWSTR::null(), SE_SHUTDOWN_NAME, &mut luid).and_then(|()| {
            let privileges = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES {
                    Luid: luid,
                    Attributes: SE_PRIVILEGE_ENABLED,
                }],
            };
            AdjustTokenPrivileges(token, false, Some(&privileges), 0, None, None)
        });
        let _ = CloseHandle(token);
        result.map_err(os_error)
    }
}

fn show_desktop() -> anyhow::Result<()> {
    let _com = Com::init();
    // SAFETY: COM is initialized; the object is released on drop.
    unsafe {
        let shell: IShellDispatch4 = CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER).map_err(os_error)?;
        shell.ToggleDesktop().map_err(os_error)
    }
}

/// Empty it after Windows' own question ("Are you sure…?", with the number
/// of items), on top of the wheel's second click: nothing brings the files
/// back afterwards.
fn empty_recycle_bin() -> anyhow::Result<()> {
    let _com = Com::init();
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a local of the size given.
    unsafe {
        SHQueryRecycleBinW(PCWSTR::null(), &mut info).map_err(os_error)?;
        if info.i64NumItems == 0 {
            // Windows reports an error for an empty bin; there's nothing to do.
            return Ok(());
        }
        match SHEmptyRecycleBinW(None, PCWSTR::null(), 0) {
            Err(e) if cancelled(e.code()) => Ok(()),
            result => result.map_err(os_error),
        }
    }
}

/// Answering No to Windows' question is a choice, not a failure.
fn cancelled(code: HRESULT) -> bool {
    /// `COPYENGINE_E_USER_CANCELLED`, from the shell's file operations.
    const USER_CANCELLED: HRESULT = HRESULT(0x8027_0000_u32 as i32);
    code == E_ABORT || code == USER_CANCELLED || code == HRESULT::from_win32(ERROR_CANCELLED.0)
}

/// Switch apps and Windows itself between light and dark, as Settings →
/// Personalization → Colors does.
fn toggle_dark_mode() -> anyhow::Result<()> {
    let mut light: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `light` and `size` are locals of the sizes given.
    unsafe {
        let read = RegGetValueW(
            HKEY_CURRENT_USER,
            PERSONALIZE,
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast::<c_void>()),
            Some(&mut size),
        );
        if read.is_err() {
            bail!("Windows didn't say whether it's in light or dark mode.");
        }
        let next: u32 = u32::from(light == 0);
        for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PERSONALIZE,
                name,
                REG_DWORD.0,
                Some((&raw const next).cast::<c_void>()),
                size_of::<u32>() as u32,
            )
            .ok()
            .map_err(os_error)?;
        }
        // Running apps and the taskbar repaint when told the colours changed.
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            100,
            None,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ::windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_FILE_NOT_FOUND};

    use super::*;

    #[test]
    fn saying_no_to_emptying_the_bin_is_not_a_failure() {
        assert!(cancelled(E_ABORT));
        assert!(cancelled(HRESULT::from_win32(ERROR_CANCELLED.0)));
        assert!(cancelled(HRESULT(0x8027_0000_u32 as i32)));
    }

    #[test]
    fn real_failures_still_count() {
        assert!(!cancelled(E_ACCESSDENIED));
        assert!(!cancelled(HRESULT::from_win32(ERROR_FILE_NOT_FOUND.0)));
    }
}
