// Win+F11 is a toggle. A second press while in Xbox mode goes back to the desktop.
#[derive(Debug, PartialEq, Eq)]
enum Mode {
    Unavailable,
    Desktop,
    Xbox,
}

impl Mode {
    fn detected(supported: Option<bool>, active: Option<bool>) -> Self {
        match (supported, active) {
            (_, Some(true)) => Self::Xbox,
            (Some(true), Some(false)) => Self::Desktop,
            _ => Self::Unavailable,
        }
    }

    fn needs_toggle(&self, enter: bool) -> bool {
        matches!((self, enter), (Self::Desktop, true) | (Self::Xbox, false))
    }
}

#[cfg(windows)]
pub use native::{active, enter, leave};

#[cfg(windows)]
mod native {
    use super::Mode;
    use windows::{
        Win32::{
            Foundation::FreeLibrary,
            System::{
                LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
                WindowsProgramming::IsApiSetImplemented,
            },
            UI::Input::KeyboardAndMouse::*,
        },
        core::{BOOL, s, w},
    };

    fn mode() -> Mode {
        // Query only. Loading the API set at runtime keeps older Windows installations working.
        unsafe {
            if !IsApiSetImplemented(s!("api-ms-win-gaming-experience-l1-1-0")).as_bool() {
                return Mode::Unavailable;
            }
            let Ok(module) = LoadLibraryExW(
                w!("api-ms-win-gaming-experience-l1-1-0.dll"),
                None,
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            ) else {
                return Mode::Unavailable;
            };
            let query = |name| {
                let address = GetProcAddress(module, name)?;
                // Both gamingexperience.h query functions have signature BOOL WINAPI fn(void).
                let call: unsafe extern "system" fn() -> BOOL = std::mem::transmute(address);
                Some(call().as_bool())
            };
            let result = Mode::detected(
                query(s!("IsGamingFullScreenExperienceSupported")),
                query(s!("IsGamingFullScreenExperienceActive")),
            );
            let _ = FreeLibrary(module);
            result
        }
    }

    pub fn active() -> bool {
        mode() == Mode::Xbox
    }

    fn keys_held() -> bool {
        [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_F11]
            .iter()
            .any(|key| unsafe { GetAsyncKeyState(key.0.into()) < 0 })
    }

    fn toggle() -> bool {
        // Don't combine the Windows shortcut with a held key or release the user's modifiers.
        if keys_held() {
            return false;
        }
        let key = |code, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: code,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let inputs = [
            key(VK_LWIN, KEYEVENTF_EXTENDEDKEY),
            key(VK_F11, KEYBD_EVENT_FLAGS::default()),
            key(VK_F11, KEYEVENTF_KEYUP),
            key(VK_LWIN, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
        ];
        // Send the documented Xbox mode shortcut as a single ordered batch.
        unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) == inputs.len() as u32 }
    }

    pub fn enter() -> bool {
        mode().needs_toggle(true) && toggle()
    }

    pub fn leave() -> bool {
        // Home also applies to sessions started by Windows or entered manually.
        // Always query the live state, including on retries.
        if !mode().needs_toggle(false) {
            return false;
        }
        // Ctrl+Alt+Home may still be held. Only the input worker waits for release.
        for _ in 0..40 {
            if !keys_held() {
                return active() && toggle();
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_can_leave_an_existing_xbox_session_and_retry() {
        for support in [None, Some(true), Some(false)] {
            for _ in 0..2 {
                assert!(Mode::detected(support, Some(true)).needs_toggle(false));
            }
            assert!(!Mode::detected(support, None).needs_toggle(false));
            assert!(!Mode::detected(support, Some(false)).needs_toggle(false));
        }
    }

    #[test]
    fn xbox_toggle_never_exits_on_open_or_enters_on_return() {
        assert!(Mode::Desktop.needs_toggle(true));
        assert!(Mode::Xbox.needs_toggle(false));
        assert!(!Mode::Xbox.needs_toggle(true));
        assert!(!Mode::Desktop.needs_toggle(false));
        assert!(!Mode::Unavailable.needs_toggle(true));
        assert!(!Mode::Unavailable.needs_toggle(false));
    }
}
