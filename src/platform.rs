use crate::menu::{App, Setting};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoAllowSetForegroundWindow,
            CoCreateInstance, CoInitializeEx, CoUninitialize,
        },
        UI::{
            Shell::{
                AO_NOERRORUI, ApplicationActivationManager, IApplicationActivationManager,
                ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{PCWSTR, w},
};
use windows_registry::{CLASSES_ROOT, CURRENT_USER};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP: &str = "LivingRoomLauncher";
const OPTIONS: &str = r"Software\LivingRoomLauncher";

fn startup_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.to_str()?))
}

pub fn read(setting: Setting) -> bool {
    match setting {
        Setting::Startup => CURRENT_USER
            .open(RUN)
            .and_then(|key| key.get_string(STARTUP))
            .is_ok_and(|cmd| Some(cmd) == startup_command()),
        _ => CURRENT_USER
            .open(OPTIONS)
            .and_then(|key| key.get_u32(setting.label()))
            .map_or(matches!(setting, Setting::BigPicture), |v| v != 0),
    }
}

pub fn save(setting: Setting, enabled: bool) -> Result<(), &'static str> {
    let error = "Could not save this setting for your Windows account.";
    if setting == Setting::Startup {
        let key = CURRENT_USER.create(RUN).map_err(|_| error)?;
        if enabled {
            let command = startup_command().ok_or("Could not locate the launcher.")?;
            if command.encode_utf16().count() >= 260 {
                return Err("Move the launcher to a shorter path first.");
            }
            key.set_string(STARTUP, command).map_err(|_| error)
        } else {
            key.remove_value(STARTUP).map_err(|_| error)
        }
    } else {
        CURRENT_USER
            .create(OPTIONS)
            .and_then(|key| key.set_u32(setting.label(), enabled.into()))
            .map_err(|_| error)
    }
}

// All callers use constant, NUL-terminated strings. Only balance successful COM
// initialization calls, including when the UI thread already owns an STA.
fn activate(id: PCWSTR) -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let manager: windows::core::Result<IApplicationActivationManager> =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER);
        let result = manager.and_then(|manager| {
            let _ = CoAllowSetForegroundWindow(&manager, None);
            manager.ActivateApplication(id, None, AO_NOERRORUI)
        });
        CoUninitialize();
        result.map(|_| ())
    }
}

fn open(uri: PCWSTR) -> bool {
    // ShellExecute returns an integer greater than 32 on successful handoff.
    unsafe { ShellExecuteW(None, w!("open"), uri, None, None, SW_SHOWNORMAL).0 as isize > 32 }
}

pub fn game_bar_settings() -> bool {
    open(w!("ms-settings:gaming-gamebar"))
}

const GAME_BAR: &str = r"Software\Microsoft\GameBar";
const SHORTCUTS: [&str; 2] = ["UseNexusForGameBarEnabled", "GamepadNexusChordEnabled"];

pub fn shortcuts_off() -> bool {
    CURRENT_USER.open(GAME_BAR).is_ok_and(|key| {
        SHORTCUTS
            .iter()
            .all(|name| key.get_u32(name).is_ok_and(|value| value == 0))
    })
}

pub fn needs_guide() -> bool {
    !shortcuts_off()
        && !CURRENT_USER
            .open(OPTIONS)
            .and_then(|key| key.get_u32("ControllerGuideSeen"))
            .is_ok_and(|v| v == 1)
}

pub fn guide_seen() {
    let _ = CURRENT_USER
        .create(OPTIONS)
        .and_then(|k| k.set_u32("ControllerGuideSeen", 1));
}

// Only after an explicit selection in the guide. Leave recording, overlays,
// Steam Input, and all other users' preferences alone.
pub fn disable_shortcuts() -> bool {
    disable_for_user(GAME_BAR).is_ok() && shortcuts_off()
}

fn disable_for_user(path: &str) -> windows_registry::Result<()> {
    let tx = windows_registry::Transaction::new()?;
    let key = CURRENT_USER
        .options()
        .transaction(&tx)
        .create()
        .write()
        .open(path)?;
    for name in SHORTCUTS {
        key.set_u32(name, 0)?;
    }
    drop(key);
    tx.commit()
}

pub fn launch(app: App, big_picture: bool) -> Result<(), &'static str> {
    let ok = match app {
        App::Steam => {
            if CLASSES_ROOT.open("steam").is_err() {
                return Err("Install Steam on this PC, then try again.");
            }
            open(if big_picture {
                w!("steam://open/bigpicture")
            } else {
                w!("steam://open/main")
            })
        }
        App::Xbox => {
            return activate(w!("Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App"))
                .map_err(|_| "Could not open Xbox. Check the Xbox app in Microsoft Store.");
        }
    };
    ok.then_some(())
        .ok_or("Could not open Steam. Check your installation.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_controller_shortcuts_are_changed_in_a_temporary_user_key() {
        let path = format!(
            r"Software\LivingRoomTest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let key = CURRENT_USER.create(&path).unwrap();
        key.set_u32("Keep", 42).unwrap();
        key.set_u32(SHORTCUTS[0], 1).unwrap();
        let result = disable_for_user(&path);
        let values = SHORTCUTS.map(|name| key.get_u32(name).ok());
        let untouched = key.get_u32("Keep").ok();
        drop(key);
        CURRENT_USER.remove_tree(&path).unwrap();
        result.unwrap();
        assert_eq!(values, [Some(0); 2]);
        assert_eq!(untouched, Some(42));
    }
}
