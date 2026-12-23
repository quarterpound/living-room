use crate::menu::{App, Setting};
use std::path::PathBuf;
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
            .map_or(
                matches!(setting, Setting::BigPicture | Setting::XboxMode),
                |v| v != 0,
            ),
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

fn installed(paths: &[&str], args: &[&str]) -> bool {
    let roots = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    for path in paths {
        for root in &roots {
            let exe = root.join(path);
            if exe.is_file() && std::process::Command::new(&exe).args(args).spawn().is_ok() {
                return true;
            }
        }
    }
    false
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
        App::Netflix => {
            activate(w!("4DF9E0F8.Netflix_mcm4njqhnhss8!Netflix.App")).is_ok()
                || open(w!("https://www.netflix.com/browse"))
        }
        App::Plex => {
            installed(
                &[
                    r"Plex\Plex HTPC\Plex HTPC.exe",
                    r"Plex HTPC\Plex HTPC.exe",
                    r"Plex\Plex\Plex.exe",
                    r"Plex\Plex.exe",
                ],
                &[],
            ) || open(w!("https://app.plex.tv/desktop/"))
        }
        App::YouTubeTv => {
            installed(
                &[r"Google\Chrome\Application\chrome.exe"],
                &["--app=https://tv.youtube.com/", "--start-maximized"],
            ) || open(w!("https://tv.youtube.com/"))
        }
    };
    ok.then_some(())
        .ok_or("Could not open the app. Check your installed apps and browser.")
}
