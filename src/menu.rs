#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Steam,
    Xbox,
    Netflix,
    Plex,
    YouTubeTv,
}

impl App {
    pub const ALL: [Self; 5] = [
        Self::Steam,
        Self::Xbox,
        Self::Netflix,
        Self::Plex,
        Self::YouTubeTv,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Xbox => "Xbox",
            Self::Netflix => "Netflix",
            Self::Plex => "Plex",
            Self::YouTubeTv => "YouTube TV",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Startup,
    BigPicture,
    XboxMode,
    Clock24,
    Controls,
    Updates,
    Quit,
}

impl Setting {
    pub const ALL: [Self; 7] = [
        Self::Startup,
        Self::BigPicture,
        Self::XboxMode,
        Self::Clock24,
        Self::Controls,
        Self::Updates,
        Self::Quit,
    ];

    pub fn is_toggle(self) -> bool {
        matches!(
            self,
            Self::Startup | Self::BigPicture | Self::XboxMode | Self::Clock24
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Startup => "Start at sign-in",
            Self::BigPicture => "Steam Big Picture",
            Self::XboxMode => "Launch in Xbox mode",
            Self::Controls => "Controller guide",
            Self::Clock24 => "24-hour clock",
            Self::Updates => "Check for updates",
            Self::Quit => "Quit launcher",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Switch,
    Left,
    Right,
    Up,
    Down,
    Open,
    Back,
    Settings,
    Fullscreen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Switch,
    Controls,
    Launch(App),
    Toggle(Setting),
    Updates,
    Minimize,
    Fullscreen,
    Quit,
}

#[derive(Default)]
pub struct Menu {
    pub selected: usize,
    pub settings_row: Option<usize>,
}

impl Menu {
    pub fn navigate(&mut self, action: Action) -> Option<Effect> {
        use Action::*;
        match (self.settings_row, action) {
            (_, Switch) => return Some(Effect::Switch),
            (_, Fullscreen) => return Some(Effect::Fullscreen),
            (None, Left | Up) => {
                self.selected = (self.selected + App::ALL.len() - 1) % App::ALL.len()
            }
            (None, Right | Down) => self.selected = (self.selected + 1) % App::ALL.len(),
            (None, Settings) => self.settings_row = Some(0),
            (None, Open) => return Some(Effect::Launch(App::ALL[self.selected])),
            (None, Back) => return Some(Effect::Minimize),
            (Some(_), Back | Settings) => self.settings_row = None,
            (Some(i), Up | Left) => self.settings_row = Some(i.saturating_sub(1)),
            (Some(i), Down | Right) => {
                self.settings_row = Some((i + 1).min(Setting::ALL.len() - 1))
            }
            (Some(i), Open) => {
                return Some(match Setting::ALL[i] {
                    Setting::Quit => Effect::Quit,
                    Setting::Updates => Effect::Updates,
                    Setting::Controls => Effect::Controls,
                    toggle => Effect::Toggle(toggle),
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Action::*, *};

    #[test]
    fn wraps_across_all_apps() {
        let mut menu = Menu::default();
        menu.navigate(Left);
        assert_eq!(menu.navigate(Open), Some(Effect::Launch(App::YouTubeTv)));
        for app in App::ALL {
            menu.navigate(Right);
            assert_eq!(menu.navigate(Open), Some(Effect::Launch(app)));
        }
    }

    #[test]
    fn settings_keep_selection_and_back_does_not_exit() {
        let mut menu = Menu::default();
        menu.navigate(Right);
        menu.navigate(Settings);
        menu.navigate(Up);
        assert_eq!(menu.navigate(Open), Some(Effect::Toggle(Setting::Startup)));
        menu.navigate(Down);
        assert_eq!(
            menu.navigate(Open),
            Some(Effect::Toggle(Setting::BigPicture))
        );
        assert_eq!(menu.navigate(Back), None);
        assert_eq!(menu.navigate(Open), Some(Effect::Launch(App::Xbox)));
        assert_eq!(menu.navigate(Back), Some(Effect::Minimize));
    }
}
