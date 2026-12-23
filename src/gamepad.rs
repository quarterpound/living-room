#[cfg(windows)]
mod desktop;
mod keyboard;
#[cfg(windows)]
mod overlay;
mod panel;
mod remote;
use crate::menu::Action;
use remote::{A, B, LB, LS, MENU, RB, RS, VIEW, X, Y};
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
    Switcher(isize),
    Navigate(Action),
    Desktop(Desktop),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Desktop {
    Pointer,
    QuickSwitch,
    Keyboard,
    Start,
    Explorer,
    Search,
    ShowDesk,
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
        buttons: u16,
        foreground: isize,
        action: Option<Action>,
    ) -> Option<Input> {
        // Each controller has its own chord latch. Ignore buttons already down
        // when a controller connects, and never navigate on shortcut release.
        let view = buttons & VIEW != 0;
        let menu = buttons & MENU != 0;
        if view || menu {
            self.armed = false;
            let home = menu && (view || buttons & (LB | RB) == (LB | RB));
            match self.shortcut {
                Shortcut::WaitForRelease => {}
                _ if !home => {
                    self.shortcut = Shortcut::Ready;
                    if view {
                        let input = match buttons & !VIEW {
                            Y => Input::Switcher(foreground),
                            X => Input::Desktop(Desktop::Pointer),
                            LB => Input::Desktop(Desktop::QuickSwitch),
                            RB => Input::Desktop(Desktop::Explorer),
                            LS => Input::Desktop(Desktop::Search),
                            RS => Input::Desktop(Desktop::ShowDesk),
                            B => Input::Desktop(Desktop::Start),
                            A => Input::Desktop(Desktop::Keyboard),
                            _ => return None,
                        };
                        self.shortcut = Shortcut::WaitForRelease;
                        return Some(input);
                    }
                }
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
        (XINPUT_GAMEPAD_X, Action::Switch),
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
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(75));
            if !crate::xbox::active() {
                std::thread::sleep(Duration::from_millis(200));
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
        let mut remote = remote::Remote::default();
        let mut overlay = overlay::Overlay::default();
        let mut drag: Option<desktop::Drag> = None;
        let mut search: Option<(usize, Instant)> = None;
        loop {
            let target = desktop::foreground();
            let focused = target.1 == std::process::id();
            if connected {
                remote.focus(target, || !focused && desktop::auto_pointer(target));
            }
            let now = Instant::now();
            let scan = now >= scan_at;
            if scan {
                scan_at = now + Duration::from_secs(1);
            }
            let mut message = MSG::default();
            let mut home = false;
            // Pump window messages for the non-activating keyboard, too.
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() } {
                if registered && message.message == WM_HOTKEY && message.wParam.0 == 1 {
                    home = true;
                } else {
                    unsafe {
                        DispatchMessageW(&message);
                    }
                }
            }
            let mut input = home.then_some(Input::Home);
            let mut source = 0;
            let mut typing = keyboard::Event::Idle;
            let mut pointer = None;
            for (index, pad) in pads.iter_mut().enumerate() {
                if pad.is_none() && !scan {
                    continue;
                }
                let mut state = XINPUT_STATE::default();
                // XInput accepts user indices 0 through 3 and writes one state.
                if unsafe { XInputGetState(index as u32, &mut state) } == 0 {
                    let gamepad = state.Gamepad;
                    let buttons = gamepad.wButtons.0;
                    let event = pad.get_or_insert_default().sample(
                        now,
                        focused,
                        buttons,
                        target.0,
                        focused.then(|| action(gamepad)).flatten(),
                    );
                    if let Some((owner, keyboard)) = &mut remote.keyboard {
                        if *owner == index {
                            typing =
                                keyboard.sample(now, buttons, gamepad.sThumbLX, gamepad.sThumbLY);
                        }
                    } else if remote.enabled && !focused {
                        let gesture = remote.pointers[index].sample(
                            now,
                            buttons,
                            gamepad.sThumbLX,
                            gamepad.sThumbLY,
                            gamepad.sThumbRY,
                            gamepad.bRightTrigger,
                        );
                        if drag.as_ref().is_none_or(|d| d.0 == index) {
                            pointer = pointer.or(gesture.map(|command| (index, command)));
                        }
                    }
                    if input.is_none() || event == Some(Input::Home) {
                        input = event;
                        source = index;
                    }
                } else {
                    *pad = None;
                    remote.disconnect(index);
                }
            }
            let present = pads.iter().any(Option::is_some);
            if input.is_some() {
                search = None;
                drag = None;
            }
            if input.is_some() && input != Some(Input::Desktop(Desktop::Keyboard)) {
                remote.keyboard = None;
                remote.reset();
            }
            if drag
                .as_ref()
                .is_some_and(|d| !remote.pointers[d.0].dragging)
            {
                drag = None;
            }
            if let Some((owner, deadline)) = search {
                if now >= deadline || pads[owner].is_none() {
                    search = None;
                } else if !focused && remote::search_app(&desktop::process_name(target.1)) {
                    search = None;
                    remote.toggle_keyboard(owner);
                    typing = keyboard::Event::Redraw;
                    pointer = None;
                }
            }
            overlay.tick(now, remote.keyboard.is_some());
            match input.as_ref() {
                Some(Input::Home | Input::Switcher(_)) => restore(window),
                Some(Input::Desktop(shortcut)) => {
                    input = match shortcut {
                        Desktop::Keyboard | Desktop::Pointer if focused => {
                            Some(Input::Desktop(Desktop::Pointer))
                        }
                        Desktop::Pointer => {
                            remote.toggle();
                            overlay.status(
                                target.0,
                                if remote.enabled {
                                    "Pointer on     ·     View + A   Keyboard"
                                } else {
                                    "Pointer off     ·     App controls active"
                                },
                            );
                            None
                        }
                        Desktop::Keyboard => {
                            if target.0 != 0 && target.1 != 0 {
                                remote.toggle_keyboard(source);
                                typing = keyboard::Event::Redraw;
                            }
                            None
                        }
                        other => {
                            let command = match other {
                                Desktop::Explorer => remote::Command::Explorer,
                                Desktop::ShowDesk => remote::Command::ShowDesk,
                                Desktop::Search => remote::Command::Search,
                                Desktop::Start => remote::Command::Start,
                                _ => remote::Command::AltTab,
                            };
                            if desktop::send(target, command) && command == remote::Command::Search
                            {
                                search = Some((source, now + Duration::from_secs(3)));
                            }
                            None
                        }
                    };
                }
                None if remote.keyboard.is_none() => {
                    if let Some((index, command)) = pointer
                        && desktop::send(target, command)
                        && command == remote::Command::BeginDrag
                    {
                        drag = Some(desktop::Drag(index));
                    }
                }
                _ => {}
            }
            if let Some((_, keyboard)) = &remote.keyboard {
                let keep = match typing {
                    keyboard::Event::Idle => true,
                    keyboard::Event::Close => false,
                    keyboard::Event::Redraw => overlay.keyboard(target.0, keyboard),
                    keyboard::Event::Send(command) => {
                        if desktop::send(target, command) {
                            command != remote::Command::Enter
                        } else {
                            overlay
                                .status(target.0, "Input blocked. Select the field and try again.");
                            false
                        }
                    }
                };
                if !keep {
                    remote.keyboard = None;
                    remote.reset();
                }
            }
            overlay.tick(now, remote.keyboard.is_some());
            if !present && connected {
                remote = Default::default();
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
            } else if focused || remote.enabled || remote.keyboard.is_some() {
                16
            } else {
                24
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

    fn flags(view: bool, menu: bool) -> u16 {
        (if view { VIEW } else { 0 }) | (if menu { MENU } else { 0 })
    }

    #[test]
    fn alternate_home_works_without_view_and_must_be_held() {
        let start = Instant::now();
        let mut p = Pad::default();
        let mut sample =
            |ms, buttons| p.sample(start + Duration::from_millis(ms), false, buttons, 0, None);
        sample(0, 0);
        let chord = LB | RB | MENU;
        assert_eq!(sample(10, chord), None);
        assert_eq!(sample(1010, chord), Some(Input::Home));
        assert_eq!(sample(2200, chord), None);
    }

    #[test]
    fn global_chords_latch_and_do_not_forward_buttons() {
        let mut p = Pad::default();
        let mut sample = |buttons| p.sample(Instant::now(), false, buttons, 42, None);
        assert_eq!(sample(VIEW | Y), None);
        for (combo, expected) in [
            (VIEW | Y, Input::Switcher(42)),
            (VIEW | X, Input::Desktop(Desktop::Pointer)),
            (VIEW | LB, Input::Desktop(Desktop::QuickSwitch)),
            (VIEW | A, Input::Desktop(Desktop::Keyboard)),
            (VIEW | B, Input::Desktop(Desktop::Start)),
            (VIEW | RB, Input::Desktop(Desktop::Explorer)),
            (VIEW | LS, Input::Desktop(Desktop::Search)),
            (VIEW | RS, Input::Desktop(Desktop::ShowDesk)),
        ] {
            sample(0);
            assert_eq!(sample(combo), Some(expected));
            assert_eq!(sample(combo), None);
            assert_eq!(sample(VIEW), None);
            assert_eq!(sample(combo), None);
        }
    }

    #[test]
    fn requires_release_between_presses_and_on_refocus() {
        let mut pad = Pad::default();
        let mut sample = |focused, action| pad.sample(Instant::now(), focused, 0, 0, action);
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
            pad.sample(
                start + Duration::from_millis(ms),
                focused,
                flags(view, menu),
                0,
                None,
            )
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
                pad.sample(
                    start + Duration::from_millis(ms),
                    false,
                    flags(view, menu),
                    0,
                    None
                ),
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
