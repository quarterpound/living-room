use crate::{
    Launcher,
    menu::{Action, App, Setting},
};
use chrono::{Local, Timelike};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, FontId, Id,
    Painter, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
    epaint::{RectShape, Shadow},
    pos2, vec2,
};
use std::time::Duration;

const WHITE: Color32 = Color32::WHITE;
const UV: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));

pub struct Artwork {
    backdrop: TextureHandle,
    tiles: [TextureHandle; App::ALL.len()],
    couch: TextureHandle,
    settings: TextureHandle,
}

impl Artwork {
    pub fn load(ctx: &Context) -> Self {
        let mut fonts = FontDefinitions::empty();
        fonts.font_data.insert(
            "Manrope".into(),
            FontData::from_static(include_bytes!("../assets/Manrope-SemiBold.ttf")).into(),
        );
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.insert(family, vec!["Manrope".into()]);
        }
        ctx.set_fonts(fonts);

        let texture = |name: &str, bytes: &[u8]| {
            let img = image::load_from_memory(bytes).unwrap().into_rgba8();
            let pixels =
                ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], &img);
            let filter =
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
            ctx.load_texture(name, pixels, filter)
        };
        macro_rules! asset {
            ($name:literal) => {
                texture(
                    $name,
                    include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".png")),
                )
            };
        }
        Self {
            backdrop: texture("twilight", include_bytes!("../assets/twilight.png")),
            tiles: [asset!("steam"), asset!("xbox")],
            couch: asset!("couch"),
            settings: asset!("settings"),
        }
    }
}

fn backdrop(p: &Painter, screen: Rect, texture: &TextureHandle) {
    let ratios = screen.size() / texture.size_vec2();
    let crop = ratios / ratios.max_elem();
    p.image(
        texture.id(),
        screen,
        Rect::from_center_size(UV.center(), crop),
        WHITE,
    );
    let mut shade = egui::Mesh::default();
    for (i, (fraction, alpha)) in [(0.0, 104), (0.32, 16), (0.65, 46), (1.0, 196)]
        .into_iter()
        .enumerate()
    {
        let y = screen.top() + fraction * screen.height();
        let color = Color32::from_rgba_unmultiplied(2, 7, 18, alpha);
        shade.colored_vertex(pos2(screen.left(), y), color);
        shade.colored_vertex(pos2(screen.right(), y), color);
        if i > 0 {
            let n = i as u32 * 2;
            shade.add_triangle(n - 2, n - 1, n);
            shade.add_triangle(n, n - 1, n + 1);
        }
    }
    p.add(shade);
}

fn button(ui: &Ui, rect: Rect, id: &str) -> egui::Response {
    // The menu handles Enter/Space. Don't also trigger the last clicked widget.
    let mouse = Sense::click() - Sense::focusable_noninteractive();
    ui.interact(rect, Id::new(id), mouse)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn sheet(p: &Painter, screen: Rect, size: Vec2, s: f32) -> Rect {
    let panel = Rect::from_center_size(screen.center(), size);
    p.rect_filled(screen, 0.0, Color32::from_black_alpha(168));
    p.rect_filled(panel, 34.0 * s, Color32::from_rgb(16, 27, 47));
    p.rect_stroke(
        panel,
        34.0 * s,
        Stroke::new(1.5 * s, Color32::from_white_alpha(45)),
        StrokeKind::Inside,
    );
    panel
}

impl Launcher {
    pub fn draw(&mut self, ui: &Ui, moved: bool) -> Option<Action> {
        let screen = ui.max_rect();
        let s = (screen.width() / 1920.0).min(screen.height() / 1080.0);
        let center = screen.center();
        let p = ui.painter();
        let settings = self.menu.settings_row.is_some();
        let mut action = None;
        backdrop(p, screen, &self.art.backdrop);

        if self.switcher.is_some() {
            return self.switch_dialog(ui, screen, s, moved);
        }
        if self.guide {
            return self.controller_guide(ui, screen, s);
        }

        let header_y = screen.top() + 93.0 * s;
        let left = screen.left() + 112.0 * s;
        let gear = pos2(screen.right() - 142.0 * s, header_y);
        let sofa = Rect::from_center_size(pos2(left + 23.0 * s, header_y), vec2(46.0, 41.0) * s);
        p.image(self.art.couch.id(), sofa, UV, WHITE);
        p.text(
            pos2(left + 64.0 * s, header_y),
            Align2::LEFT_CENTER,
            "Living Room",
            FontId::proportional(36.0 * s),
            WHITE,
        );

        let now = Local::now();
        let clock = if self.options[Setting::Clock24 as usize] {
            "%H:%M"
        } else {
            "%-I:%M %p"
        };
        p.text(
            gear - vec2(63.0 * s, 0.0),
            Align2::RIGHT_CENTER,
            now.format(clock).to_string(),
            FontId::proportional(32.0 * s),
            WHITE,
        );
        ui.ctx()
            .request_repaint_after(Duration::from_secs((60 - now.second()).into()));
        let mut light = 28;
        if !settings {
            let response = button(
                ui,
                Rect::from_center_size(gear, Vec2::splat(70.0 * s)),
                "settings",
            );
            if response.hovered() {
                light = 68;
            }
            if response.clicked() {
                action = Some(Action::Settings);
            }
        }
        p.circle_filled(gear, 32.0 * s, Color32::from_white_alpha(light));
        p.image(
            self.art.settings.id(),
            Rect::from_center_size(gear, Vec2::splat(34.0 * s)),
            UV,
            WHITE,
        );

        let tile_size = vec2(340.0, 244.0) * (1.42 * s);
        let stride = tile_size.x + 64.0 * s;
        let midpoint = (App::ALL.len() - 1) as f32 / 2.0;
        let tiles = std::array::from_fn::<_, { App::ALL.len() }, _>(|i| {
            Rect::from_center_size(
                center + vec2((i as f32 - midpoint) * stride, 0.0),
                tile_size,
            )
        });
        if !settings {
            for (i, rect) in tiles.iter().enumerate() {
                let res = button(ui, *rect, App::ALL[i].name());
                if (res.hovered() && moved) || res.clicked() {
                    self.menu.selected = i;
                }
                if res.clicked() {
                    action = Some(Action::Open);
                }
            }
        }
        for (i, base) in tiles.into_iter().enumerate() {
            let selected = self.menu.selected == i;
            let t = ui
                .ctx()
                .animate_bool_with_time(Id::new(("focus", i)), selected, 0.14);
            let rect = Rect::from_center_size(base.center(), tile_size * (1.0 + 0.055 * t));
            let radius = 31.0 * s;
            let shadow = Shadow {
                offset: [0, (14.0 * s) as i8],
                blur: (40.0 * s) as u8,
                spread: 0,
                color: Color32::from_black_alpha(112),
            };
            p.add(shadow.as_shape(rect, radius));
            p.add(RectShape::filled(rect, radius, WHITE).with_texture(self.art.tiles[i].id(), UV));
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(1.5 * s, Color32::from_white_alpha(45)),
                StrokeKind::Inside,
            );
            if t > 0.0 {
                p.rect_stroke(
                    rect.expand(9.0 * s),
                    radius + 9.0 * s,
                    Stroke::new(5.0 * s, Color32::from_white_alpha((255.0 * t) as u8)),
                    StrokeKind::Middle,
                );
            }
            if selected {
                let label = base.center_bottom() + vec2(0.0, 67.0 * s);
                let font = FontId::proportional(36.0 * s);
                p.text(
                    label + vec2(0.0, 2.0 * s),
                    Align2::CENTER_CENTER,
                    App::ALL[i].name(),
                    font.clone(),
                    Color32::from_black_alpha(110),
                );
                p.text(
                    label,
                    Align2::CENTER_CENTER,
                    App::ALL[i].name(),
                    font,
                    WHITE,
                );
            }
        }

        if settings {
            if self.updates.busy() {
                return self.update_dialog(ui, screen, s);
            }
            action = self.settings_dialog(ui, screen, s, moved);
        }
        let hints = pos2(center.x, screen.bottom() - 87.0 * s);
        controls(p, hints, s, self.controller, settings);
        if !settings && self.notice.is_none() {
            home_guide(p, hints - vec2(0.0, 112.0 * s), s, self.hotkey);
        }
        if let Some((message, _)) = &self.notice {
            let text = p.layout_no_wrap(message.clone(), FontId::proportional(26.0 * s), WHITE);
            let rect = Rect::from_center_size(hints - vec2(0.0, 116.0 * s), text.size());
            p.rect_filled(
                rect.expand2(vec2(32.0, 16.0) * s),
                35.0 * s,
                Color32::from_rgb(16, 26, 45),
            );
            p.galley(rect.min, text, WHITE);
        }
        action
    }

    fn switch_dialog(&mut self, ui: &Ui, screen: Rect, s: f32, moved: bool) -> Option<Action> {
        let switcher = self.switcher.as_mut()?;
        let p = ui.painter();
        let panel = sheet(p, screen, vec2(1072.0, 786.0) * s, s);
        let origin = panel.min + vec2(54.0, 72.0) * s;
        let muted = Color32::from_rgb(182, 205, 232);
        let count = switcher.windows.len();
        p.text(
            origin,
            Align2::LEFT_CENTER,
            "Switch apps",
            FontId::proportional(44.0 * s),
            WHITE,
        );
        if count == 0 {
            p.text(
                panel.center(),
                Align2::CENTER_CENTER,
                "No other windows are open",
                FontId::proportional(32.0 * s),
                muted,
            );
        } else {
            p.text(
                panel.right_top() + vec2(-54.0, 72.0) * s,
                Align2::RIGHT_CENTER,
                format!("{} of {}", switcher.selected + 1, count),
                FontId::proportional(26.0 * s),
                muted,
            );
        }
        let first = switcher
            .selected
            .saturating_sub(2)
            .min(count.saturating_sub(5));
        for (offset, window) in switcher.windows.iter().skip(first).take(5).enumerate() {
            let i = first + offset;
            let row = Rect::from_center_size(
                panel.center_top() + vec2(0.0, 192.0 + 108.0 * offset as f32) * s,
                vec2(982.0, 94.0) * s,
            );
            let res = button(ui, row, &format!("window-{}", window.id));
            if (res.hovered() && moved) || res.clicked() {
                switcher.selected = i;
            }
            if res.clicked() {
                return Some(Action::Open);
            }
            let selected = switcher.selected == i;
            p.rect_filled(
                row,
                18.0 * s,
                Color32::from_white_alpha(if selected { 35 } else { 11 }),
            );
            if selected {
                p.rect_stroke(
                    row,
                    18.0 * s,
                    Stroke::new(3.0 * s, WHITE),
                    StrokeKind::Inside,
                );
            }
            p.text(
                row.left_center() + vec2(49.0 * s, 0.0),
                Align2::CENTER_CENTER,
                format!("{:02}", i + 1),
                FontId::proportional(26.0 * s),
                muted,
            );
            let clip = Rect::from_min_max(row.min, row.max - vec2(28.0 * s, 0.0));
            p.with_clip_rect(clip).text(
                row.left_center() + vec2(96.0 * s, 0.0),
                Align2::LEFT_CENTER,
                &window.title,
                FontId::proportional(31.0 * s),
                WHITE,
            );
        }
        let cancel = panel.center_bottom() - vec2(0.0, 67.0 * s);
        let help = if self.controller {
            "D-pad  Move         A  Switch         B  Back"
        } else {
            "Arrows  Move         Enter  Switch         Esc  Back"
        };
        p.text(
            cancel,
            Align2::CENTER_CENTER,
            help,
            FontId::proportional(27.0 * s),
            muted,
        );
        if button(
            ui,
            Rect::from_center_size(
                cancel + vec2(if self.controller { 188.0 } else { 236.0 }, 0.0) * s,
                vec2(145.0, 68.0) * s,
            ),
            "switch-back",
        )
        .clicked()
            || ui.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|pt| !panel.contains(pt))
            })
        {
            return Some(Action::Back);
        }
        None
    }

    fn controller_guide(&self, ui: &Ui, screen: Rect, s: f32) -> Option<Action> {
        let p = ui.painter();
        let panel = sheet(p, screen, vec2(1290.0, 960.0) * s, s);
        let muted = Color32::from_rgb(187, 207, 235);
        let accent = Color32::from_rgb(121, 205, 255);
        let at = |x, y| panel.min + vec2(x, y) * s;
        let text = |x, y, value: &str, size, ink| {
            p.text(
                at(x, y),
                Align2::LEFT_CENTER,
                value,
                FontId::proportional(size * s),
                ink,
            );
        };
        text(56.0, 68.0, "Controller guide", 44.0, WHITE);
        let back = Rect::from_center_size(at(1164.0, 68.0), vec2(156.0, 66.0) * s);
        text(
            1106.0,
            68.0,
            if self.controller {
                "B    Back"
            } else {
                "Esc   Back"
            },
            26.0,
            muted,
        );
        if button(ui, back, "guide-close").clicked()
            || ui.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|pt| !panel.contains(pt))
            })
        {
            return Some(Action::Back);
        }
        for (column, (heading, rows)) in [
            (
                "Shortcuts",
                [
                    ("View + Menu", "Home · hold 1 second"),
                    ("Menu + LB + RB", "Home · hold 1 second"),
                    ("View + Y", "Switch apps"),
                    ("View + LB", "Quick Alt+Tab"),
                    ("View + B", "Start menu"),
                    ("View + LS", "Search and type"),
                    ("View + RS", "Show desktop"),
                    ("View + RB", "File Explorer"),
                    ("View + X", "Toggle pointer in an app"),
                    ("View + A", "Type in the focused field"),
                ],
            ),
            (
                "Windows controls",
                [
                    ("Left stick", "Move pointer"),
                    ("Hold RT", "Drag with left stick"),
                    ("A  /  Press RS", "Click  /  Right-click"),
                    ("Right stick", "Scroll"),
                    ("D-pad", "Arrow keys"),
                    ("LB  /  RB", "Previous  /  Next control"),
                    ("X  /  Y", "Space  /  Enter"),
                    ("B", "Escape"),
                    ("Press LS", "Backspace"),
                    ("View + X", "Controls on home"),
                ],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 56.0 + column as f32 * 608.0;
            text(x, 151.0, heading, 30.0, accent);
            for (i, (key, desc)) in rows.into_iter().enumerate() {
                let y = 203.0 + 45.5 * i as f32;
                text(x, y, key, 25.5, WHITE);
                text(x + 229.0, y, desc, 25.5, muted);
            }
        }
        p.line_segment(
            [at(56.0, 658.0), at(1234.0, 658.0)],
            Stroke::new(1.5 * s, Color32::from_white_alpha(40)),
        );
        text(
            56.0,
            715.0,
            if self.shortcuts_off {
                "Game Bar controller shortcuts are off"
            } else {
                "Keep the Xbox button with your app"
            },
            33.0,
            WHITE,
        );
        text(56.0,775.0,self.notice.as_ref().map_or(if self.shortcuts_off {
            "Windows controls start automatically in Explorer, Start and Settings."
        } else {
            "Turn off Game Bar’s Xbox button and View + Menu shortcuts for this Windows account."
        }, |(v,_)| v.as_str()),25.0,muted);
        let mut result = None;
        for (index, (pad, pc, label, action)) in [
            (
                "A",
                "Enter",
                if self.shortcuts_off {
                    "Done"
                } else {
                    "Turn off shortcuts"
                },
                if self.shortcuts_off {
                    Action::Back
                } else {
                    Action::Open
                },
            ),
            ("X", "F2", "Open Game Bar settings", Action::Switch),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = Rect::from_center_size(
                at(341.0 + index as f32 * 608.0, 872.0),
                vec2(570.0, 82.0) * s,
            );
            let res = button(ui, rect, label);
            let color = if index == 0 {
                Color32::from_rgb(33, 111, 201)
            } else {
                Color32::from_white_alpha(25)
            };
            p.rect_filled(rect, 18.0 * s, color);
            if index == 0 || res.hovered() {
                p.rect_stroke(
                    rect,
                    18.0 * s,
                    Stroke::new(2.5 * s, WHITE),
                    StrokeKind::Inside,
                );
            }
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                format!("{}    {label}", if self.controller { pad } else { pc }),
                FontId::proportional(28.0 * s),
                WHITE,
            );
            if res.clicked() {
                result = Some(action);
            }
        }
        result
    }

    fn update_dialog(&self, ui: &Ui, screen: Rect, s: f32) -> Option<Action> {
        let p = ui.painter();
        let center = screen.center();
        let panel = Rect::from_center_size(center, vec2(738.0, 318.0) * s);
        p.rect_filled(screen, 0.0, Color32::from_black_alpha(168));
        p.rect_filled(panel, 34.0 * s, Color32::from_rgb(16, 27, 47));
        p.rect_stroke(
            panel,
            34.0 * s,
            Stroke::new(1.5 * s, Color32::from_white_alpha(45)),
            StrokeKind::Inside,
        );
        let (label, percent) = self.updates.row();
        let track = Rect::from_center_size(center - vec2(0.0, 14.0 * s), vec2(626.0, 14.0) * s);
        p.text(
            track.left_center() - vec2(0.0, 66.0 * s),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(38.0 * s),
            WHITE,
        );
        p.text(
            track.right_center() - vec2(0.0, 66.0 * s),
            Align2::RIGHT_CENTER,
            percent,
            FontId::proportional(30.0 * s),
            WHITE,
        );
        p.rect_filled(track, 7.0 * s, Color32::from_white_alpha(36));
        let mut fill = track;
        fill.set_width(track.width() * self.updates.progress());
        p.rect_filled(fill, 7.0 * s, Color32::from_rgb(67, 167, 255));
        let button_pos = center + vec2(0.0, 76.0 * s);
        if self.updates.can_cancel() {
            let cancel = Rect::from_center_size(button_pos, vec2(275.0, 68.0) * s);
            let response = button(ui, cancel, "cancel-download");
            p.rect_filled(
                cancel,
                16.0 * s,
                Color32::from_white_alpha(if response.hovered() { 55 } else { 24 }),
            );
            let label = if self.controller {
                "B   Cancel"
            } else {
                "Esc   Cancel"
            };
            p.text(
                button_pos,
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(28.0 * s),
                WHITE,
            );
            if response.clicked() {
                return Some(Action::Back);
            }
        } else {
            p.text(
                button_pos,
                Align2::CENTER_CENTER,
                "Living Room will reopen automatically.",
                FontId::proportional(26.0 * s),
                Color32::from_rgb(175, 198, 228),
            );
        }
        None
    }

    fn settings_dialog(&mut self, ui: &Ui, screen: Rect, s: f32, moved: bool) -> Option<Action> {
        let p = ui.painter();
        let mut action = None;
        let panel = Rect::from_center_size(
            screen.center(),
            vec2(738.0, 167.0 + 97.0 * Setting::ALL.len() as f32) * s,
        );
        p.rect_filled(screen, 0.0, Color32::from_black_alpha(168));
        p.rect_filled(panel, 34.0 * s, Color32::from_rgb(16, 27, 47));
        p.rect_stroke(
            panel,
            34.0 * s,
            Stroke::new(1.5 * s, Color32::from_white_alpha(45)),
            StrokeKind::Inside,
        );
        p.text(
            panel.min + vec2(56.0, 75.0) * s,
            Align2::LEFT_CENTER,
            "Settings",
            FontId::proportional(42.0 * s),
            WHITE,
        );
        let muted = Color32::from_rgb(175, 198, 228);
        p.text(
            panel.min + vec2(255.0, 78.0) * s,
            Align2::LEFT_CENTER,
            concat!("v", env!("CARGO_PKG_VERSION")),
            FontId::proportional(24.0 * s),
            muted,
        );
        let close = panel.right_top() + vec2(-64.0, 75.0) * s;
        for sign in [-1.0, 1.0] {
            let offset = vec2(11.0, sign * 11.0) * s;
            p.line_segment(
                [close - offset, close + offset],
                Stroke::new(3.0 * s, WHITE),
            );
        }
        if button(
            ui,
            Rect::from_center_size(close, Vec2::splat(60.0 * s)),
            "close",
        )
        .clicked()
            || ui.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|pt| !panel.contains(pt))
            })
        {
            action = Some(Action::Back);
        }
        for (i, setting) in Setting::ALL.into_iter().enumerate() {
            let row = Rect::from_center_size(
                panel.center_top() + vec2(0.0, 183.0 + 97.0 * i as f32) * s,
                vec2(666.0, 85.0) * s,
            );
            let res = button(ui, row, setting.label());
            if (res.hovered() && moved) || res.clicked() {
                self.menu.settings_row = Some(i);
            }
            if res.clicked() {
                action = Some(Action::Open);
            }
            if self.menu.settings_row == Some(i) {
                p.rect_filled(row, 18.0 * s, Color32::from_white_alpha(27));
                p.rect_stroke(
                    row,
                    18.0 * s,
                    Stroke::new(2.5 * s, WHITE),
                    StrokeKind::Inside,
                );
            }
            let label = if setting == Setting::Updates {
                let (label, status) = self.updates.row();
                p.text(
                    row.right_center() - vec2(24.0 * s, 0.0),
                    Align2::RIGHT_CENTER,
                    status,
                    FontId::proportional(24.0 * s),
                    muted,
                );
                label
            } else {
                setting.label()
            };
            p.text(
                row.left_center() + vec2(24.0 * s, 0.0),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(30.0 * s),
                WHITE,
            );
            if setting.is_toggle() {
                let on = self.options[i];
                let mid = row.right_center() - vec2(62.0 * s, 0.0);
                let color = if on {
                    Color32::from_rgb(42, 146, 243)
                } else {
                    Color32::from_white_alpha(60)
                };
                p.rect_filled(
                    Rect::from_center_size(mid, vec2(68.0, 38.0) * s),
                    19.0 * s,
                    color,
                );
                p.circle_filled(
                    mid + vec2(if on { 15.0 } else { -15.0 }, 0.0) * s,
                    14.0 * s,
                    WHITE,
                );
            }
        }
        action
    }
}

fn home_guide(p: &Painter, center: Pos2, s: f32, hotkey: bool) {
    let shortcut = if hotkey {
        "Ctrl + Alt + Home"
    } else {
        "Alt + Tab"
    };
    let parts = [
        "Back to Living Room",
        "Hold",
        "View",
        "+",
        "Menu",
        "for 1s",
        "or",
        shortcut,
    ];
    let labels =
        parts.map(|part| p.layout_no_wrap(part.into(), FontId::proportional(26.0 * s), WHITE));
    let widths = [0.0, 0.0, 64.0, 0.0, 64.0, 0.0, 0.0, 32.0];
    let gaps = [35.0, 16.0, 12.0, 12.0, 16.0, 22.0, 22.0, 0.0];
    let total = labels
        .iter()
        .enumerate()
        .map(|(i, label)| label.size().x + (widths[i] + gaps[i]) * s)
        .sum::<f32>();
    let mut x = center.x - total * 0.5;
    let y = center.y;
    let stroke = Stroke::new(2.4 * s, WHITE);
    p.rect_filled(
        Rect::from_center_size(center, vec2(total + 64.0 * s, 80.0 * s)),
        40.0 * s,
        Color32::from_black_alpha(90),
    );
    for (i, label) in labels.into_iter().enumerate() {
        let width = label.size().x + widths[i] * s;
        if widths[i] != 0.0 {
            let cap = Rect::from_center_size(pos2(x + width * 0.5, y), vec2(width, 46.0 * s));
            p.rect_filled(cap, 12.0 * s, Color32::from_white_alpha(26));
            p.rect_stroke(
                cap,
                12.0 * s,
                Stroke::new(1.5 * s, Color32::from_white_alpha(175)),
                StrokeKind::Inside,
            );
        }
        let icon = pos2(x + 28.0 * s, y);
        if i == 2 {
            let back = Rect::from_center_size(icon + vec2(4.0, -4.0) * s, vec2(19.0, 14.0) * s);
            let front = back.translate(vec2(-8.0, 8.0) * s);
            p.rect_stroke(back, 1.0 * s, stroke, StrokeKind::Middle);
            p.rect_filled(front, 1.0 * s, Color32::from_rgb(37, 46, 62));
            p.rect_stroke(front, 1.0 * s, stroke, StrokeKind::Middle);
        } else if i == 4 {
            for offset in [-8.0, 0.0, 8.0] {
                p.line_segment(
                    [
                        icon + vec2(-12.0, offset) * s,
                        icon + vec2(12.0, offset) * s,
                    ],
                    stroke,
                );
            }
        }
        let inset = if matches!(i, 2 | 4) {
            48.0
        } else {
            widths[i] * 0.5
        };
        p.galley(pos2(x + inset * s, y - label.size().y * 0.5), label, WHITE);
        x += width + gaps[i] * s;
    }
}

fn controls(p: &Painter, center: Pos2, s: f32, pad: bool, settings: bool) {
    let bindings: &[(&str, &str)] = match (pad, settings) {
        (true, false) => &[
            ("A", "Open"),
            ("X", "Switch apps"),
            ("Y", "Settings"),
            ("B", "Desktop"),
            ("View + X", "Controls"),
        ],
        (true, true) => &[("A", "Select"), ("B", "Back")],
        (false, false) => &[
            ("Enter", "Open"),
            ("F1", "Settings"),
            ("F2", "Switch apps"),
            ("F11", "Fullscreen"),
            ("Esc", "Desktop"),
        ],
        (false, true) => &[("Enter", "Select"), ("Esc", "Back")],
    };
    let mut hints = Vec::new();
    let mut width = 0.0;
    for &(key, label) in bindings {
        let round_button = pad && key.len() == 1;
        let text = p.layout_no_wrap(label.into(), FontId::proportional(26.0 * s), WHITE);
        let key = p.layout_no_wrap(key.into(), FontId::proportional(22.0 * s), WHITE);
        let cap = if round_button {
            37.0 * s
        } else {
            key.size().x + 26.0 * s
        };
        let span = cap + 14.0 * s + text.size().x;
        hints.push((key, text, cap, span));
        width += span;
    }
    let gap = 56.0 * s;
    let mut x = center.x - (width + gap * (hints.len() - 1) as f32) / 2.0;
    for (key, text, cap, span) in hints {
        let pos = pos2(x + cap * 0.5, center.y);
        let rect = Rect::from_center_size(pos, vec2(cap, 37.0 * s));
        p.rect_filled(
            rect,
            if pad { 20.0 * s } else { 9.0 * s },
            Color32::from_white_alpha(21),
        );
        p.rect_stroke(
            rect,
            if pad { 20.0 * s } else { 9.0 * s },
            Stroke::new(1.6 * s, Color32::from_white_alpha(148)),
            StrokeKind::Inside,
        );
        p.galley(pos - key.size() * 0.5, key, WHITE);
        p.galley(
            pos2(rect.right() + 14.0 * s, center.y - text.size().y * 0.5),
            text,
            WHITE,
        );
        x += span + gap;
    }
}
