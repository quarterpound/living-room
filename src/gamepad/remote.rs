use std::time::{Duration, Instant};

// XINPUT_GAMEPAD.wButtons flags. Guide is intentionally absent.
pub const VIEW: u16 = 0x20;
pub const MENU: u16 = 0x10;
pub const LS: u16 = 0x40;
pub const RS: u16 = 0x80;
pub const LB: u16 = 0x100;
pub const RB: u16 = 0x200;
pub const A: u16 = 0x1000;
pub const B: u16 = 0x2000;
pub const X: u16 = 0x4000;
pub const Y: u16 = 0x8000;
pub const UP: u16 = 1;
pub const DOWN: u16 = 2;
pub const LEFT: u16 = 4;
pub const RIGHT: u16 = 8;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Command {
    Click,
    RightClick,
    BeginDrag,
    Escape,
    Space,
    Enter,
    Next,
    Previous,
    Up,
    Down,
    Left,
    Right,
    Move(i32, i32),
    Scroll(i32),
    Backspace,
    Delete,
    Type(u8),
    #[cfg(windows)]
    AltTab,
    #[cfg(windows)]
    Start,
    #[cfg(windows)]
    Explorer,
    #[cfg(windows)]
    Search,
    #[cfg(windows)]
    ShowDesk,
}

// Opt in known desktop windows only. Steam, Xbox and games retain native input.
// ApplicationFrameHost also hosts games, so don't enable every UWP frame.
pub fn search_app(name: &str) -> bool {
    ["SearchHost.exe", "SearchApp.exe", "SearchUI.exe"]
        .iter()
        .any(|exe| exe.eq_ignore_ascii_case(name))
}

pub fn desktop_app(name: &str) -> bool {
    search_app(name)
        || [
            "explorer.exe",
            "StartMenuExperienceHost.exe",
            "ShellExperienceHost.exe",
            "SystemSettings.exe",
            "control.exe",
            "notepad.exe",
            "msedge.exe",
            "firefox.exe",
            "chrome.exe",
        ]
        .iter()
        .any(|exe| exe.eq_ignore_ascii_case(name))
}

#[derive(Default)]
pub struct Remote {
    target: Option<(isize, u32)>,
    pub enabled: bool,
    pub pointers: [Pointer; 4],
    pub keyboard: Option<(usize, super::keyboard::Keyboard)>,
}

impl Remote {
    pub fn focus(&mut self, target: (isize, u32), auto: impl FnOnce() -> bool) {
        if self.target != Some(target) {
            self.target = Some(target);
            self.enabled = target.0 != 0 && target.1 != 0 && auto();
            self.keyboard = None;
            self.reset();
        }
    }
    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
        self.reset();
    }
    pub fn reset(&mut self) {
        self.pointers = Default::default();
    }
    pub fn toggle_keyboard(&mut self, owner: usize) {
        self.reset();
        self.keyboard = if self.keyboard.is_some() {
            None
        } else {
            Some((owner, Default::default()))
        };
    }
    pub fn disconnect(&mut self, index: usize) {
        self.pointers[index] = Default::default();
        if self
            .keyboard
            .as_ref()
            .is_some_and(|(owner, _)| *owner == index)
        {
            self.keyboard = None;
            self.reset();
        }
    }
}

// A neutral sample is required at startup and between unrelated button presses.
// Only navigation and backspace repeat. Timings are independent of frame rate.
#[derive(Default)]
pub struct Press {
    armed: bool,
    held: Option<(u16, Instant)>,
}

impl Press {
    pub fn sample(&mut self, now: Instant, button: u16, repeat: bool) -> bool {
        if button == 0 {
            self.armed = true;
            self.held = None;
            false
        } else if self.armed {
            self.armed = false;
            self.held = repeat.then(|| (button, now + Duration::from_millis(400)));
            true
        } else if let Some((held, next)) = self.held {
            if held != button {
                self.held = None;
            } else if now >= next {
                self.held = Some((held, now + Duration::from_millis(100)));
                return true;
            }
            false
        } else {
            false
        }
    }
}

#[derive(Default)]
pub struct Pointer {
    armed: bool,
    press: Press,
    scroll_ticks: u8,
    pub dragging: bool,
}

fn velocity(raw: i16) -> i32 {
    let axis = i32::from(raw);
    let speed = (axis.abs() - 8500).max(0);
    if speed == 0 {
        0
    } else {
        axis.signum() * (1 + speed * speed / 32_000_000)
    }
}

impl Pointer {
    pub fn sample(
        &mut self,
        now: Instant,
        buttons: u16,
        x: i16,
        y: i16,
        scroll: i16,
        trigger: u8,
    ) -> Option<Command> {
        if buttons & (VIEW | MENU) != 0 {
            *self = Self::default();
            return None;
        }
        let (dx, dy) = (velocity(x), -velocity(y));
        let wheel = i32::from(scroll);
        if !self.armed {
            self.armed = buttons == 0 && dx == 0 && dy == 0 && wheel.abs() < 16000 && trigger < 45;
            if !self.armed {
                return None;
            }
        }
        if self.dragging {
            if trigger < 45 {
                *self = Self::default();
                return None;
            }
            return (dx != 0 || dy != 0).then_some(Command::Move(dx, dy));
        }
        if trigger > 120 && buttons == 0 {
            self.dragging = true;
            return Some(Command::BeginDrag);
        }
        let repeat = matches!(buttons, UP | DOWN | LEFT | RIGHT | LB | RB | LS);
        if self.press.sample(now, buttons, repeat) {
            return match buttons {
                A => Some(Command::Click),
                RS => Some(Command::RightClick),
                LS => Some(Command::Backspace),
                B => Some(Command::Escape),
                X => Some(Command::Space),
                Y => Some(Command::Enter),
                LB => Some(Command::Previous),
                RB => Some(Command::Next),
                UP => Some(Command::Up),
                DOWN => Some(Command::Down),
                LEFT => Some(Command::Left),
                RIGHT => Some(Command::Right),
                _ => None,
            };
        }
        if buttons != 0 {
            return None;
        }
        if wheel.abs() >= 16000 {
            if self.scroll_ticks == 0 {
                self.scroll_ticks = 7;
                return Some(Command::Scroll(wheel.signum() * 120));
            }
            self.scroll_ticks -= 1;
        } else {
            self.scroll_ticks = 0;
        }
        (dx != 0 || dy != 0).then_some(Command::Move(dx, dy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_cannot_follow_a_focus_change_or_a_disconnected_pad() {
        let mut remote = Remote::default();
        remote.focus((1, 1), || true);
        remote.toggle_keyboard(1);
        remote.disconnect(2);
        assert!(remote.keyboard.is_some());
        remote.disconnect(1);
        assert!(remote.keyboard.is_none());
        remote.toggle_keyboard(1);
        remote.focus((2, 1), || true);
        assert!(remote.keyboard.is_none());
        assert_eq!(
            remote.pointers[1].sample(Instant::now(), A, 0, 0, 0, 0),
            None
        );
    }

    #[test]
    fn manual_override_is_limited_to_the_foreground_window() {
        let mut remote = Remote::default();
        remote.focus((1, 5), || desktop_app("EXPLORER.EXE"));
        assert!(remote.enabled);
        remote.toggle();
        remote.focus((1, 5), || panic!("same target"));
        assert!(!remote.enabled);
        remote.focus((2, 5), || desktop_app("steam.exe"));
        assert!(!remote.enabled);
        remote.toggle();
        assert!(remote.enabled);
        remote.focus((2, 6), || desktop_app("game.exe"));
        assert!(!remote.enabled);
        for exe in [
            "XboxPcApp.exe",
            "steamwebhelper.exe",
            "GamingServicesUI.exe",
            "ApplicationFrameHost.exe",
        ] {
            assert!(!desktop_app(exe));
        }
        for exe in [
            "StartMenuExperienceHost.exe",
            "SystemSettings.exe",
            "SearchHost.exe",
            "firefox.exe",
        ] {
            assert!(desktop_app(exe));
        }
        remote.focus((0, 0), || panic!("no window"));
        assert!(!remote.enabled);
    }

    #[test]
    fn no_click_on_focus_change_hold_or_shortcut_release() {
        let mut p = Pointer::default();
        let mut sample = |b| p.sample(Instant::now(), b, 0, 0, 0, 0);
        assert_eq!(sample(A), None);
        sample(0);
        assert_eq!(sample(A), Some(Command::Click));
        assert_eq!(sample(A), None);
        sample(0);
        assert_eq!(sample(VIEW | Y), None);
        assert_eq!(sample(Y), None);
        for (key, expected) in [
            (LB, Command::Previous),
            (RB, Command::Next),
            (X, Command::Space),
            (RS, Command::RightClick),
            (LS, Command::Backspace),
            (B, Command::Escape),
            (Y, Command::Enter),
        ] {
            sample(0);
            assert_eq!(sample(key), Some(expected));
        }
    }

    #[test]
    fn navigation_repeats_but_confirmation_does_not() {
        let t = Instant::now();
        let mut p = Pointer::default();
        let mut sample = |ms, b| p.sample(t + Duration::from_millis(ms), b, 0, 0, 0, 0);
        sample(0, 0);
        assert_eq!(sample(1, DOWN), Some(Command::Down));
        assert_eq!(sample(200, DOWN), None);
        assert_eq!(sample(401, DOWN), Some(Command::Down));
        assert_eq!(sample(402, DOWN | A), None);
        assert_eq!(sample(403, A), None);
        sample(404, 0);
        assert_eq!(sample(405, Y), Some(Command::Enter));
        assert_eq!(sample(2000, Y), None);
    }

    #[test]
    fn dragging_requires_a_fresh_trigger_and_ends_on_release_or_focus_change() {
        let mut r = Remote::default();
        r.focus((7, 4), || true);
        let step =
            |r: &mut Remote, x, trigger| r.pointers[0].sample(Instant::now(), 0, x, 0, 0, trigger);
        assert_eq!(step(&mut r, 0, 240), None);
        step(&mut r, 0, 0);
        assert_eq!(step(&mut r, 0, 240), Some(Command::BeginDrag));
        assert!(matches!(
            step(&mut r, 25000, 200),
            Some(Command::Move(_, 0))
        ));
        step(&mut r, 0, 0);
        assert!(!r.pointers[0].dragging);
        step(&mut r, 0, 0);
        step(&mut r, 0, 240);
        r.focus((8, 4), || true);
        assert!(!r.pointers[0].dragging);
    }

    #[test]
    fn pointer_has_dead_zone_and_bounded_scroll() {
        let mut p = Pointer::default();
        let mut sample = |x, y, s| p.sample(Instant::now(), 0, x, y, s, 0);
        sample(0, 0, 0);
        assert_eq!(sample(8000, -8000, 0), None);
        assert!(matches!(sample(i16::MIN,i16::MAX,0),Some(Command::Move(x,y)) if x<0 && y<0));
        assert_eq!(sample(0, 0, i16::MIN), Some(Command::Scroll(-120)));
        assert_eq!(sample(0, 0, i16::MIN), None);
    }
}
