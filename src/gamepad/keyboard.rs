use super::{Action, remote::*, stick};
use std::time::Instant;

const LETTERS: &[u8; 40] = b"1234567890qwertyuiopasdfghjkl'zxcvbnm,./";
const SYMBOLS: &[u8; 40] = b"!@#$%^&*()-_=+[]{}\\|;:'\",.<>/?~`12345678";
const TOOLS: [&str; 10] = [
    "Shift", "#+=", "Tab", "Left", "Right", "Space", "Del", "Bksp", "Enter", "Close",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Idle,
    Redraw,
    Send(Command),
    Close,
}

pub struct Keyboard {
    pub cursor: usize,
    pub caps: bool,
    pub symbols: bool,
    pub top: bool,
    press: Press,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            cursor: 10,
            caps: false,
            symbols: false,
            top: false,
            press: Press::default(),
        }
    }
}

impl Keyboard {
    fn character(&self, i: usize) -> u8 {
        if self.symbols {
            SYMBOLS[i]
        } else if self.caps {
            LETTERS[i].to_ascii_uppercase()
        } else {
            LETTERS[i]
        }
    }

    pub fn label(&self, i: usize) -> String {
        match i {
            0..=39 => (self.character(i) as char).to_string(),
            41 if self.symbols => "ABC".into(),
            _ => TOOLS[i - 40].into(),
        }
    }

    // No text buffer or clipboard. Send only the selected key to the active window.
    pub fn sample(&mut self, now: Instant, buttons: u16, x: i16, y: i16) -> Event {
        let button = if buttons != 0 {
            buttons
        } else {
            match stick(x, y) {
                Some(Action::Left) => LEFT,
                Some(Action::Right) => RIGHT,
                Some(Action::Up) => UP,
                Some(Action::Down) => DOWN,
                _ => 0,
            }
        };
        if !self
            .press
            .sample(now, button, matches!(button, LEFT | RIGHT | UP | DOWN | X))
        {
            return Event::Idle;
        }
        let row = self.cursor / 10;
        let col = self.cursor % 10;
        match button {
            LEFT => self.cursor = row * 10 + (col + 9) % 10,
            RIGHT => self.cursor = row * 10 + (col + 1) % 10,
            UP => self.cursor = (self.cursor + 40) % 50,
            DOWN => self.cursor = (self.cursor + 10) % 50,
            RS => self.top = !self.top,
            B => return Event::Close,
            A | LB | RB | X | Y => {
                let key = match button {
                    LB => 40,
                    Y => 41,
                    RB => 45,
                    X => 47,
                    _ => self.cursor,
                };
                match key {
                    40 => {
                        self.caps = !self.caps;
                        self.symbols = false;
                    }
                    41 => self.symbols = !self.symbols,
                    49 => return Event::Close,
                    _ => {
                        return Event::Send(match key {
                            42 => Command::Next,
                            43 => Command::Left,
                            44 => Command::Right,
                            45 => Command::Space,
                            46 => Command::Delete,
                            47 => Command::Backspace,
                            48 => Command::Enter,
                            _ => Command::Type(self.character(key)),
                        });
                    }
                }
            }
            _ => return Event::Idle,
        }
        Event::Redraw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_type_every_printable_ascii_character() {
        let mut k = Keyboard::default();
        let mut available = vec![b' '];
        for (caps, symbols) in [(false, false), (true, false), (false, true)] {
            k.caps = caps;
            k.symbols = symbols;
            available.extend((0..40).map(|i| k.character(i)));
        }
        for b in 32..=126 {
            assert!(available.contains(&b), "missing {}", b as char);
        }
    }

    #[test]
    fn waits_for_release_and_does_not_auto_submit() {
        let mut k = Keyboard::default();
        let t = Instant::now();
        assert_eq!(k.sample(t, A, 0, 0), Event::Idle);
        assert_eq!(k.sample(t, 0, 0, 0), Event::Idle);
        assert_eq!(k.sample(t, A, 0, 0), Event::Send(Command::Type(b'q')));
        assert_eq!(
            k.sample(t + std::time::Duration::from_secs(2), A, 0, 0),
            Event::Idle
        );
        k.cursor = 48;
        assert_eq!(k.sample(t, 0, 0, 0), Event::Idle);
        assert_eq!(k.sample(t, A, 0, 0), Event::Send(Command::Enter));
        assert_eq!(
            k.sample(t + std::time::Duration::from_secs(2), A, 0, 0),
            Event::Idle
        );
    }

    #[test]
    fn controller_navigates_edits_repositions_and_closes() {
        let mut k = Keyboard::default();
        let t = Instant::now();
        let tap = |k: &mut Keyboard, b| {
            k.sample(t, 0, 0, 0);
            k.sample(t, b, 0, 0)
        };
        tap(&mut k, LEFT);
        assert_eq!(k.label(k.cursor), "p");
        tap(&mut k, RIGHT);
        tap(&mut k, LB);
        assert_eq!(tap(&mut k, A), Event::Send(Command::Type(b'Q')));
        tap(&mut k, Y);
        assert_eq!(k.label(41), "ABC");
        tap(&mut k, UP);
        tap(&mut k, RIGHT);
        assert_eq!(tap(&mut k, A), Event::Send(Command::Type(b'@')));
        assert_eq!(tap(&mut k, X), Event::Send(Command::Backspace));
        assert_eq!(tap(&mut k, RB), Event::Send(Command::Space));
        tap(&mut k, RS);
        assert!(k.top);
        assert_eq!(tap(&mut k, B), Event::Close);
    }
}
