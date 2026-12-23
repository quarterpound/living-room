use crate::menu::Action;
use std::time::{Duration, Instant};
#[cfg(windows)]
use {
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    std::sync::mpsc,
    windows::Win32::{
        Foundation::HWND,
        UI::{
            Input::{KeyboardAndMouse::*, XboxController::*},
            WindowsAndMessaging::*,
        },
    },
};

#[derive(Debug, PartialEq, Eq)]
pub enum Input {
    #[cfg(windows)]
    Hotkey(bool),
    Home,
    Navigate(Action),
}

#[derive(Default)]
enum Shortcut {
    #[default]
    WaitForRelease,
    Ready,
    Holding(Instant),
}

#[derive(Default)]
struct Pad {
    armed: bool,
    shortcut: Shortcut,
}

impl Pad {
    fn sample(
        &mut self,
        now: Instant,
        focused: bool,
        view: bool,
        menu: bool,
        action: Option<Action>,
    ) -> Option<Input> {
        // Both buttons must belong to this controller. After a shortcut or
        // reconnect, release both before starting another hold.
        if view || menu {
            self.armed = false;
            match self.shortcut {
                Shortcut::WaitForRelease => {}
                _ if !view || !menu => self.shortcut = Shortcut::Ready,
                Shortcut::Ready => self.shortcut = Shortcut::Holding(now),
                Shortcut::Holding(start) if now.duration_since(start) >= Duration::from_secs(1) => {
                    self.shortcut = Shortcut::WaitForRelease;
                    return Some(Input::Home);
                }
                Shortcut::Holding(_) => {}
            }
            return None;
        }
        self.shortcut = Shortcut::Ready;
        // Don't carry a held button or stick from a game into the launcher.
        let send = focused && self.armed;
        self.armed = focused && action.is_none();
        action.filter(|_| send).map(Input::Navigate)
    }
}

fn stick(x: i16, y: i16) -> Option<Action> {
    let (x, y) = (i32::from(x), i32::from(y));
    if x.abs().max(y.abs()) < 16_000 {
        None
    } else if x.abs() > y.abs() {
        Some(if x < 0 { Action::Left } else { Action::Right })
    } else {
        Some(if y < 0 { Action::Down } else { Action::Up })
    }
}

#[cfg(windows)]
fn action(pad: XINPUT_GAMEPAD) -> Option<Action> {
    [
        (XINPUT_GAMEPAD_B, Action::Back),
        (XINPUT_GAMEPAD_Y, Action::Settings),
        (XINPUT_GAMEPAD_A, Action::Open),
        (XINPUT_GAMEPAD_DPAD_LEFT, Action::Left),
        (XINPUT_GAMEPAD_DPAD_RIGHT, Action::Right),
        (XINPUT_GAMEPAD_DPAD_UP, Action::Up),
        (XINPUT_GAMEPAD_DPAD_DOWN, Action::Down),
    ]
    .into_iter()
    .find(|(key, _)| pad.wButtons.contains(*key))
    .map(|(_, action)| action)
    .or_else(|| stick(pad.sThumbLX, pad.sThumbLY))
}

#[cfg(windows)]
pub type Receiver = mpsc::Receiver<(bool, Option<Input>)>;

#[cfg(windows)]
fn restore(window: Option<isize>) {
    if crate::xbox::leave() {
        // Allow the shell to switch desktops before bringing the launcher forward.
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(75));
            if !crate::xbox::active() {
                break;
            }
        }
    }
    let Some(raw) = window else { return };
    // A minimized window may not repaint, so wake it from the input thread first.
    // Check ownership in case the window has been closed and its handle reused.
    unsafe {
        let hwnd = HWND(raw as *mut _);
        let mut owner = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut owner));
        if owner == std::process::id() {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

// Keep global input off the render thread, even when Steam covers the launcher.
#[cfg(windows)]
pub fn listen(cc: &eframe::CreationContext<'_>) -> Receiver {
    let ctx = cc.egui_ctx.clone();
    let window = match cc.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Some(handle.hwnd.get()),
        _ => None,
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        // A thread-owned hotkey doesn't depend on the window having focus.
        let registered = unsafe {
            RegisterHotKey(
                None,
                1,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_HOME.0.into(),
            )
            .is_ok()
        };
        let _ = tx.send((false, Some(Input::Hotkey(registered))));
        ctx.request_repaint();
        let mut pads: [Option<Pad>; 4] = Default::default();
        let mut scan_at = Instant::now();
        let mut connected = false;
        loop {
            let focused = ctx.input(|i| i.focused && i.viewport().minimized != Some(true));
            let now = Instant::now();
            let scan = now >= scan_at;
            if scan {
                scan_at = now + Duration::from_secs(1);
            }
            let mut message = MSG::default();
            let home = registered
                && unsafe {
                    PeekMessageW(&mut message, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool()
                }
                && message.message == WM_HOTKEY
                && message.wParam.0 == 1;
            let mut input = home.then_some(Input::Home);
            for (index, pad) in pads.iter_mut().enumerate() {
                if pad.is_none() && !scan {
                    continue;
                }
                let mut state = XINPUT_STATE::default();
                // XInput accepts user indices 0 through 3 and writes one state.
                if unsafe { XInputGetState(index as u32, &mut state) } == 0 {
                    let buttons = state.Gamepad.wButtons;
                    let event = pad.get_or_insert_default().sample(
                        now,
                        focused,
                        buttons.contains(XINPUT_GAMEPAD_BACK), // View
                        buttons.contains(XINPUT_GAMEPAD_START), // Menu
                        focused.then(|| action(state.Gamepad)).flatten(),
                    );
                    if input.is_none() || event == Some(Input::Home) {
                        input = event;
                    }
                } else {
                    *pad = None;
                }
            }
            let present = pads.iter().any(Option::is_some);
            if input == Some(Input::Home) {
                restore(window);
            }
            if input.is_some() || present != connected {
                connected = present;
                if tx.send((connected, input)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
            let interval = if !connected {
                80
            } else if focused {
                16
            } else {
                50
            };
            std::thread::sleep(Duration::from_millis(interval));
        }
        if registered {
            let _ = unsafe { UnregisterHotKey(None, 1) };
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_release_between_presses_and_on_refocus() {
        let mut pad = Pad::default();
        let mut sample =
            |focused, action| pad.sample(Instant::now(), focused, false, false, action);
        let press = Some(Action::Open);
        assert_eq!(sample(true, press), None);
        sample(true, None);
        assert_eq!(sample(true, press), Some(Input::Navigate(Action::Open)));
        assert_eq!(sample(true, press), None);
        sample(true, None);
        assert_eq!(sample(false, press), None);
        assert_eq!(sample(true, press), None);
        sample(true, None);
        assert_eq!(sample(true, press), Some(Input::Navigate(Action::Open)));
    }

    #[test]
    fn background_shortcut_fires_once_per_full_hold() {
        let mut pad = Pad::default();
        let start = Instant::now();
        let mut sample = |ms, focused, view, menu| {
            pad.sample(start + Duration::from_millis(ms), focused, view, menu, None)
        };
        sample(0, false, false, false);
        assert_eq!(sample(10, false, true, true), None);
        assert_eq!(sample(1009, false, true, true), None);
        assert_eq!(sample(1010, false, true, true), Some(Input::Home));
        assert_eq!(sample(3000, true, true, true), None);
        sample(3100, true, false, true);
        sample(3200, true, true, true);
        assert_eq!(sample(4500, true, true, true), None);
        sample(4600, true, false, false);
        sample(4700, true, true, true);
        assert_eq!(sample(5700, true, true, true), Some(Input::Home));
    }

    #[test]
    fn partial_holds_and_reconnecting_with_buttons_down_do_not_trigger_home() {
        let mut pad = Pad::default();
        let start = Instant::now();
        for (ms, view, menu) in [
            (0, true, true),
            (2000, true, true),
            (2100, false, false),
            (2200, true, false),
            (3300, true, false),
            (3400, true, true),
            (4200, false, true),
            (4300, true, true),
            (5000, true, true),
        ] {
            assert_eq!(
                pad.sample(start + Duration::from_millis(ms), false, view, menu, None),
                None
            );
        }
    }

    #[test]
    fn stick_ignores_drift_and_picks_the_dominant_axis() {
        assert_eq!(stick(8000, -3200), None);
        assert_eq!(stick(i16::MIN, 12000), Some(Action::Left));
        assert_eq!(stick(20000, 24500), Some(Action::Up));
        assert_eq!(stick(0, i16::MIN), Some(Action::Down));
    }
}
