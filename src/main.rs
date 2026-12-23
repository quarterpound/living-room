#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod gamepad;
mod menu;
#[cfg(windows)]
mod platform;
mod updates;
mod view;

use eframe::egui::{self, Context, Event, Key, ViewportCommand};
use menu::{Action, Effect, Menu, Setting};
use std::time::{Duration, Instant};
use view::Artwork;

#[cfg(not(windows))]
mod platform {
    use crate::menu::{App, Setting};
    pub fn read(setting: Setting) -> bool {
        setting == Setting::BigPicture
    }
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

fn main() -> eframe::Result {
    let fullscreen = cfg!(windows) && !std::env::args_os().any(|a| a == "--windowed");
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/icon.png")))
            .unwrap();
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 720.0])
        .with_min_inner_size([800.0, 450.0])
        .with_icon(icon)
        .with_fullscreen(fullscreen);
    eframe::run_native(
        "Living Room",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(Launcher::new(&cc.egui_ctx)))),
    )
}

struct Launcher {
    art: Artwork,
    menu: Menu,
    updates: updates::Updates,
    options: [bool; Setting::ALL.len()],
    notice: Option<(String, Instant)>,
    controller: bool,
    #[cfg(windows)]
    pads: std::sync::mpsc::Receiver<(bool, Option<gamepad::Input>)>,
    mouse_moved: Instant,
}

impl Launcher {
    fn new(ctx: &Context) -> Self {
        Self {
            art: Artwork::load(ctx),
            menu: Menu::default(),
            options: Setting::ALL.map(|setting| setting.is_toggle() && platform::read(setting)),
            updates: updates::Updates::default(),
            notice: None,
            controller: false,
            #[cfg(windows)]
            pads: gamepad::listen(ctx.clone()),
            mouse_moved: Instant::now(),
        }
    }

    fn handle(&mut self, ctx: &Context, action: Action) {
        let now = Instant::now();
        self.notice = None;
        match self.menu.navigate(action) {
            Some(Effect::Launch(app)) => {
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
            Some(Effect::Updates) => self.updates.select(ctx),
            Some(Effect::Quit) => ctx.send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
        ctx.request_repaint();
    }

    #[cfg(any(windows, test))]
    fn gamepad_input(&mut self, ctx: &Context, focused: bool, input: gamepad::Input) {
        match input {
            gamepad::Input::Home => {
                self.menu.settings_row = None;
                self.notice = None;
                // winit only focuses visible, non-minimized windows.
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            gamepad::Input::Navigate(action) if focused => self.handle(ctx, action),
            gamepad::Input::Navigate(_) => {}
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
        _ => None,
    }
}

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.updates.poll();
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
        #[cfg(windows)]
        while let Ok((connected, input)) = self.pads.try_recv() {
            self.controller = connected;
            if let Some(input) = input {
                self.gamepad_input(ctx, focused, input);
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
        assert_eq!(menu::App::ALL[app.menu.selected], menu::App::YouTubeTv);
        let commands = &frame.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(matches!(
            commands.as_slice(),
            [ViewportCommand::Minimized(false), ViewportCommand::Focus]
        ));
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
            frame(click(pos2(1080.0, 360.0))),
            [Effect::Launch(menu::App::YouTubeTv)]
        );
        frame(vec![key(Key::ArrowLeft, false)]);
        assert_eq!(
            frame(vec![key(Key::Enter, false)]),
            [Effect::Launch(menu::App::Plex)]
        );
        let mut release = key(Key::Enter, false);
        if let Event::Key { pressed, .. } = &mut release {
            *pressed = false;
        }
        frame(vec![release]);
        frame(click(pos2(1185.0, 62.0)));
        frame(vec![]);
        assert_eq!(
            frame(click(pos2(640.0, 265.0))),
            [Effect::Toggle(Setting::Startup)]
        );
        assert_eq!(frame(click(pos2(640.0, 459.0))), [Effect::Updates]);
        assert_eq!(frame(vec![key(Key::Enter, false)]), [Effect::Updates]);
        assert!(frame(click(pos2(1080.0, 360.0))).is_empty());
        assert_eq!(
            frame(vec![key(Key::Space, false)]),
            [Effect::Launch(menu::App::Plex)]
        );
    }
}
