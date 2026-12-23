// XINPUT_GAMEPAD.wButtons flags. The Guide button is deliberately not mapped.
pub const VIEW: u16 = 0x20;
pub const MENU: u16 = 0x10;
pub const LB: u16 = 0x100;
pub const RB: u16 = 0x200;
pub const A: u16 = 0x1000;
pub const B: u16 = 0x2000;
pub const X: u16 = 0x4000;
pub const Y: u16 = 0x8000;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Command {
    Click,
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
    #[cfg(windows)]
    AltTab,
}

pub fn is_plex(name: &str) -> bool {
    ["Plex.exe", "Plex Desktop.exe", "Plex for Windows.exe"]
        .iter()
        .any(|exe| exe.eq_ignore_ascii_case(name))
}

#[derive(Default)]
pub struct Remote {
    target: Option<(isize, u32)>,
    pub enabled: bool,
    pub pointers: [Pointer; 4],
}

impl Remote {
    pub fn focus(&mut self, target: (isize, u32), process_name: impl FnOnce() -> String) {
        if self.target != Some(target) {
            self.target = Some(target);
            self.enabled = is_plex(&process_name());
            self.pointers = Default::default();
        }
    }
    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
        self.pointers = Default::default();
    }
}

#[derive(Default)]
pub struct Pointer {
    armed: bool,
    scroll_ticks: u8,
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
    pub fn sample(&mut self, buttons: u16, x: i16, y: i16, scroll: i16) -> Option<Command> {
        if buttons & (VIEW | MENU) != 0 {
            self.armed = false;
            return None;
        }
        // Require neutral input on focus changes, disconnects and shortcut release.
        let (dx, dy) = (velocity(x), -velocity(y));
        let wheel = i32::from(scroll);
        if !self.armed {
            self.armed = buttons == 0 && dx == 0 && dy == 0 && wheel.abs() < 16000;
            return None;
        }
        if buttons != 0 {
            self.armed = false;
            return match buttons {
                A => Some(Command::Click),
                B => Some(Command::Escape),
                X => Some(Command::Space),
                Y => Some(Command::Enter),
                LB => Some(Command::Previous),
                RB => Some(Command::Next),
                1 => Some(Command::Up),
                2 => Some(Command::Down),
                4 => Some(Command::Left),
                8 => Some(Command::Right),
                _ => None,
            };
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
    fn pointer_follows_only_plex_or_the_explicit_foreground_window() {
        let mut remote = Remote::default();
        remote.focus((1, 5), || "PLEX.EXE".into());
        assert!(remote.enabled);
        remote.toggle();
        remote.focus((1, 5), || panic!("same target"));
        assert!(!remote.enabled);
        remote.focus((2, 5), || "Plex HTPC.exe".into());
        assert!(!remote.enabled);
        remote.toggle();
        assert!(remote.enabled);
        remote.focus((2, 6), || "other.exe".into());
        assert!(!remote.enabled);
        assert!(!is_plex("Plex Media Server.exe"));
    }

    #[test]
    fn no_click_on_focus_change_hold_or_shortcut_release() {
        let mut p = Pointer::default();
        let mut sample = |b| p.sample(b, 0, 0, 0);
        assert_eq!(sample(A), None);
        sample(0);
        assert_eq!(sample(A), Some(Command::Click));
        assert_eq!(sample(A), None);
        sample(0);
        assert_eq!(sample(VIEW | Y), None);
        assert_eq!(sample(Y), None);
        sample(0);
        assert_eq!(sample(RB), Some(Command::Next));
        sample(0);
        assert_eq!(sample(LB), Some(Command::Previous));
        sample(0);
        assert_eq!(sample(X), Some(Command::Space));
    }

    #[test]
    fn pointer_has_dead_zone_and_bounded_scroll() {
        let mut p = Pointer::default();
        p.sample(0, 0, 0, 0);
        assert_eq!(p.sample(0, 8000, -8000, 0), None);
        assert!(
            matches!(p.sample(0,i16::MIN,i16::MAX,0),Some(Command::Move(x,y)) if x < 0 && y < 0)
        );
        assert_eq!(p.sample(0, 0, 0, i16::MIN), Some(Command::Scroll(-120)));
        assert_eq!(p.sample(0, 0, 0, i16::MIN), None);
    }
}
