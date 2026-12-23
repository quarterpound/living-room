#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod gamepad;
mod menu;
#[cfg(windows)]
mod platform;
mod switcher;
mod updates;
mod view;
#[cfg(any(windows, test))]
mod xbox;

use eframe::egui::{self, Context, Event, Key, ViewportCommand};
use menu::{Action, Effect, Menu, Setting};
use std::time::{Duration, Instant};
use view::Artwork;

#[cfg(not(windows))]
mod platform {
    use crate::menu::{App, Setting};
    pub fn read(setting: Setting) -> bool {
        matches!(setting, Setting::BigPicture)
    }
    pub fn game_bar_settings() -> bool {
        false
    }
    pub fn shortcuts_off() -> bool {
        false
    }
    pub fn disable_shortcuts() -> bool {
        false
    }
    pub fn needs_guide() -> bool {
        false
    }
    pub fn guide_seen() {}
    pub fn save(setting: Setting, _: bool) -> Result<(), &'static str> {
        if setting == Setting::Startup {
            Err("Start at sign-in is available on Windows.")
        } else {
            Ok(())
        }
    }
    pub fn launch(_: App, _: bool) -> Result<(), &'static str> {
        Err("Preview only. Open this launcher on Windows to launch apps.")
    }
}

fn viewport(fullscreen: bool) -> egui::ViewportBuilder {
    let viewport = egui::ViewportBuilder::default().with_fullscreen(fullscreen);
    // egui-winit reapplies an explicit inner size after creating the fullscreen window.
    if fullscreen {
        viewport
    } else {
        viewport
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([800.0, 450.0])
    }
}

fn main() -> eframe::Result {
    let fullscreen = cfg!(windows) && !std::env::args_os().any(|a| a == "--windowed");
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/icon.png")))
            .unwrap();
    let viewport = viewport(fullscreen).with_icon(icon);
    eframe::run_native(
        "Living Room",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| {
            let mut app = Launcher::new(&cc.egui_ctx);
            if updates::finish_restart() && !app.guide {
                app.notice = Some((
                    concat!("Updated to v", env!("CARGO_PKG_VERSION")).into(),
                    Instant::now() + Duration::from_secs(5),
                ));
            }
            #[cfg(windows)]
            let app = Launcher {
                pads: Some(gamepad::listen(cc)),
                ..app
            };
            Ok(Box::new(app))
        }),
    )
}

struct Launcher {
    art: Artwork,
    menu: Menu,
    switcher: Option<switcher::Switcher>,
    guide: bool,
    shortcuts_off: bool,
    focus_retry: Option<Instant>,
    updates: updates::Updates,
    options: [bool; Setting::ALL.len()],
    notice: Option<(String, Instant)>,
    controller: bool,
    hotkey: bool,
    #[cfg(windows)]
    pads: Option<gamepad::Receiver>,
    #[cfg(windows)]
    xbox_pending: Option<Instant>,
    mouse_moved: Instant,
}

impl Launcher {
    fn new(ctx: &Context) -> Self {
        Self {
            art: Artwork::load(ctx),
            menu: Menu::default(),
            switcher: None,
            guide: !cfg!(test) && platform::needs_guide(),
            shortcuts_off: platform::shortcuts_off(),
            focus_retry: None,
            options: Setting::ALL.map(|setting| setting.is_toggle() && platform::read(setting)),
            updates: updates::Updates::default(),
            notice: None,
            controller: false,
            hotkey: !cfg!(windows),
            #[cfg(windows)]
            pads: None,
            #[cfg(windows)]
            xbox_pending: None,
            mouse_moved: Instant::now(),
        }
    }

    fn handle(&mut self, ctx: &Context, action: Action) {
        if self.updates.busy() {
            if action == Action::Back {
                self.updates.cancel();
                ctx.request_repaint();
            }
            return;
        }
        let now = Instant::now();
        #[cfg(windows)]
        if self.xbox_pending.is_some() {
            // Don't send Win+F11 twice or start a delayed fallback after the user moves on.
            if matches!(action, Action::Open | Action::Fullscreen) {
                return;
            }
            self.xbox_pending = None;
        }
        self.notice = None;
        if self.guide {
            match action {
                Action::Back | Action::Settings => {
                    platform::guide_seen();
                    self.guide = false;
                }
                Action::Open if !self.shortcuts_off => {
                    self.shortcuts_off = platform::disable_shortcuts();
                    let message = if self.shortcuts_off {
                        platform::guide_seen();
                        "Shortcuts off. Sign out and back in if Windows still picks them up."
                    } else {
                        "Could not save. Open Game Bar settings to turn them off."
                    };
                    self.notice = Some((message.into(), now + Duration::from_secs(8)));
                }
                Action::Open => {
                    self.guide = false;
                }
                Action::Switch if !platform::game_bar_settings() => {
                    self.notice = Some((
                        "Open Windows Settings > Gaming > Game Bar.".into(),
                        now + Duration::from_secs(4),
                    ))
                }
                _ => {}
            }
            ctx.request_repaint();
            return;
        }
        if let Some(switcher) = self.switcher.as_mut() {
            match switcher.navigate(action) {
                switcher::Choice::Stay => {}
                switcher::Choice::Close => self.switcher = None,
                switcher::Choice::Activate(i) => {
                    if !switcher.activate(i) {
                        self.notice = Some((
                            "Cannot switch to that window. Try View + LB.".into(),
                            now + Duration::from_secs(4),
                        ));
                    }
                    self.switcher = None;
                }
            }
            ctx.request_repaint();
            return;
        }
        match self.menu.navigate(action) {
            Some(Effect::Controls) => {
                self.shortcuts_off = platform::shortcuts_off();
                self.guide = true;
            }
            Some(Effect::Switch) => self.switcher = Some(switcher::Switcher::open(None)),
            Some(Effect::Launch(app)) => {
                #[cfg(windows)]
                if app == menu::App::Xbox
                    && self.options[Setting::XboxMode as usize]
                    && xbox::enter()
                {
                    let delay = Duration::from_secs(4);
                    self.xbox_pending = Some(now + delay);
                    self.notice = Some(("Opening Xbox mode…".into(), now + delay));
                    ctx.request_repaint_after(delay);
                    return;
                }
                let result = platform::launch(app, self.options[Setting::BigPicture as usize]);
                self.notice = Some(match result {
                    Ok(()) => (
                        format!("Opening {}…", app.name()),
                        now + Duration::from_secs(2),
                    ),
                    Err(e) => (e.into(), now + Duration::from_secs(5)),
                });
            }
            Some(Effect::Toggle(setting)) => {
                let option = &mut self.options[setting as usize];
                match platform::save(setting, !*option) {
                    Ok(()) => *option = !*option,
                    Err(e) => self.notice = Some((e.into(), now + Duration::from_secs(5))),
                }
            }
            Some(Effect::Minimize) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Some(Effect::Fullscreen) => {
                let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or_default());
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!fullscreen));
            }
            Some(Effect::Updates) => self.updates.select(ctx),
            Some(Effect::Quit) => ctx.send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
        ctx.request_repaint();
    }

    #[cfg(any(windows, test))]
    fn gamepad_input(&mut self, ctx: &Context, focused: bool, input: gamepad::Input) {
        match input {
            #[cfg(windows)]
            gamepad::Input::Hotkey(registered) => self.hotkey = registered,
            gamepad::Input::Home | gamepad::Input::Switcher(_) => {
                #[cfg(windows)]
                {
                    self.xbox_pending = None;
                }
                if !self.updates.busy() {
                    self.menu.settings_row = None;
                    self.guide = false;
                    self.switcher = match input {
                        gamepad::Input::Switcher(previous) => {
                            Some(switcher::Switcher::open(Some(previous)))
                        }
                        _ => None,
                    };
                }
                self.notice = None;
                // winit only focuses visible, non-minimized windows.
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                // The shell can briefly take focus again as Xbox mode closes.
                self.focus_retry = (!focused).then(|| Instant::now() + Duration::from_millis(450));
            }
            gamepad::Input::Desktop(gamepad::Desktop::Pointer)
                if focused && !self.updates.busy() =>
            {
                self.switcher = None;
                self.guide = !self.guide;
                self.shortcuts_off = platform::shortcuts_off();
                self.notice = None;
            }
            gamepad::Input::Navigate(action) if focused => self.handle(ctx, action),
            gamepad::Input::Navigate(_) | gamepad::Input::Desktop(_) => {}
        }
    }
}

fn keyboard(event: &Event) -> Option<Action> {
    let Event::Key {
        key,
        pressed: true,
        repeat,
        modifiers,
        ..
    } = event
    else {
        return None;
    };
    if modifiers.alt || modifiers.command || modifiers.ctrl {
        return None;
    }
    match key {
        Key::ArrowLeft => Some(Action::Left),
        Key::ArrowRight => Some(Action::Right),
        Key::ArrowUp => Some(Action::Up),
        Key::ArrowDown => Some(Action::Down),
        Key::Enter | Key::Space if !repeat => Some(Action::Open),
        Key::Escape if !repeat => Some(Action::Back),
        Key::F1 if !repeat => Some(Action::Settings),
        Key::F2 if !repeat => Some(Action::Switch),
        Key::F11 if !repeat && modifiers.is_none() => Some(Action::Fullscreen),
        _ => None,
    }
}

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.updates.poll(ctx);
        if self.updates.busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.updates.cancel();
        }
        let (focused, moved, key) = ctx.input(|i| {
            (
                i.focused && i.viewport().minimized != Some(true),
                i.pointer.delta() != egui::Vec2::ZERO,
                i.events.iter().find_map(keyboard),
            )
        });
        if moved {
            self.mouse_moved = Instant::now();
        }
        if let Some(retry) = self.focus_retry {
            if focused {
                self.focus_retry = None;
            } else if Instant::now() >= retry {
                self.focus_retry = None;
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
        #[cfg(windows)]
        while let Some((connected, input)) = self.pads.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.controller = connected;
            if let Some(input) = input {
                self.gamepad_input(ctx, focused, input);
            }
        }
        if let Some(retry) = self.focus_retry {
            ctx.request_repaint_after(retry.saturating_duration_since(Instant::now()));
        }
        #[cfg(windows)]
        if let Some(deadline) = self.xbox_pending {
            if !focused {
                self.xbox_pending = None;
            } else if Instant::now() >= deadline {
                self.xbox_pending = None;
                if !xbox::active() {
                    let message = match platform::launch(menu::App::Xbox, false) {
                        Ok(()) => "Enable Xbox mode in Windows Gaming settings.",
                        Err(e) => e,
                    };
                    self.notice = Some((message.into(), Instant::now() + Duration::from_secs(6)));
                }
            } else {
                ctx.request_repaint_after(deadline.saturating_duration_since(Instant::now()));
            }
        }
        if focused && let Some(action) = key {
            self.handle(ctx, action);
        }
        if let Some((_, expiry)) = self.notice {
            if !focused || Instant::now() >= expiry {
                self.notice = None;
            } else {
                ctx.request_repaint_after(expiry.saturating_duration_since(Instant::now()));
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if let Some(action) = self.draw(ui, moved) {
                    self.handle(ctx, action);
                }
            });
        let timeout = Duration::from_secs(3).saturating_sub(self.mouse_moved.elapsed());
        if timeout.is_zero() {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        } else {
            ctx.request_repaint_after(timeout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    #[test]
    fn fullscreen_leaves_the_monitor_in_control_of_window_size() {
        let tv = viewport(true);
        assert_eq!(tv.fullscreen, Some(true));
        assert_eq!(tv.inner_size, None);
        assert_eq!(tv.min_inner_size, None);
        let preview = viewport(false);
        assert_eq!(preview.fullscreen, Some(false));
        assert_eq!(preview.inner_size, Some(vec2(1280.0, 720.0)));
    }

    fn key(key: Key, repeat: bool) -> Event {
        Event::Key {
            key,
            repeat,
            pressed: true,
            physical_key: None,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn fullscreen_toggles_once_without_changing_the_selection() {
        let mut menu = Menu::default();
        menu.navigate(Action::Right);
        let toggle = keyboard(&key(Key::F11, false)).unwrap();
        assert_eq!(menu.navigate(toggle), Some(Effect::Fullscreen));
        assert_eq!(keyboard(&key(Key::F11, true)), None);
        assert_eq!(
            menu.navigate(Action::Open),
            Some(Effect::Launch(menu::App::Xbox))
        );
    }

    #[test]
    fn holding_enter_cannot_launch_twice() {
        assert_eq!(keyboard(&key(Key::Enter, false)), Some(Action::Open));
        assert_eq!(keyboard(&key(Key::Enter, true)), None);
        assert_eq!(keyboard(&key(Key::F1, true)), None);
        assert_eq!(keyboard(&key(Key::ArrowRight, true)), Some(Action::Right));
    }

    #[test]
    fn home_restores_then_focuses_the_tiles_without_changing_selection() {
        let ctx = Context::default();
        let mut app = Launcher::new(&ctx);
        app.menu.navigate(Action::Left);
        app.menu.navigate(Action::Settings);
        let frame = ctx.run(egui::RawInput::default(), |ctx| {
            app.gamepad_input(ctx, false, gamepad::Input::Home);
            app.gamepad_input(ctx, false, gamepad::Input::Navigate(Action::Right));
        });
        assert_eq!(app.menu.settings_row, None);
        assert_eq!(menu::App::ALL[app.menu.selected], menu::App::Xbox);
        let commands = &frame.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(matches!(
            commands.as_slice(),
            [ViewportCommand::Minimized(false), ViewportCommand::Focus]
        ));
    }

    #[test]
    fn pointer_shortcut_opens_help_at_home_and_home_exits_it() {
        let ctx = Context::default();
        let mut app = Launcher::new(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.gamepad_input(
                ctx,
                true,
                gamepad::Input::Desktop(gamepad::Desktop::Pointer),
            );
            assert!(app.guide);
            app.gamepad_input(ctx, false, gamepad::Input::Home);
            assert!(!app.guide);
            assert!(app.focus_retry.is_some());
        });
    }

    #[test]
    fn pointer_keyboard_and_modal_share_one_selection() {
        let ctx = Context::default();
        let mut app = Launcher::new(&ctx);
        // Dispatch only to Menu so the test never runs another program or writes settings.
        let mut frame = |events: Vec<Event>| {
            let mut effects = Vec::new();
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let (key, moved) = ctx.input(|i| {
                    (
                        i.events.iter().find_map(keyboard),
                        i.pointer.delta().length() > 0.0,
                    )
                });
                if let Some(action) = key {
                    effects.extend(app.menu.navigate(action));
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        if let Some(action) = app.draw(ui, moved) {
                            effects.extend(app.menu.navigate(action));
                        }
                    });
            });
            effects
        };
        let click = |pos| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ]
        };

        frame(vec![]);
        assert_eq!(
            frame(click(pos2(825.0, 360.0))),
            [Effect::Launch(menu::App::Xbox)]
        );
        frame(vec![key(Key::ArrowLeft, false)]);
        assert_eq!(
            frame(vec![key(Key::Enter, false)]),
            [Effect::Launch(menu::App::Steam)]
        );
        let mut release = key(Key::Enter, false);
        if let Event::Key { pressed, .. } = &mut release {
            *pressed = false;
        }
        frame(vec![release]);
        frame(click(pos2(1185.0, 62.0)));
        frame(vec![]);
        assert_eq!(
            frame(click(pos2(640.0, 201.0))),
            [Effect::Toggle(Setting::Startup)]
        );
        assert_eq!(frame(click(pos2(640.0, 524.0))), [Effect::Updates]);
        assert_eq!(frame(vec![key(Key::Enter, false)]), [Effect::Updates]);
        assert!(frame(click(pos2(970.0, 360.0))).is_empty());
        assert_eq!(
            frame(vec![key(Key::Space, false)]),
            [Effect::Launch(menu::App::Steam)]
        );
    }
}
