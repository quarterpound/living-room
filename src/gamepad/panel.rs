//! Render the same controller panel for the Windows overlay and layout tests.
use super::keyboard::Keyboard;
use ab_glyph::{Font, FontRef, ScaleFont, point};
use image::{Rgba, RgbaImage};

const BASE: [u8; 3] = [16, 27, 47];
const WHITE: [u8; 3] = [248, 251, 255];
const DIM: [u8; 3] = [186, 209, 236];

struct Canvas {
    pic: RgbaImage,
    font: FontRef<'static>,
    scale: f32,
}

impl Canvas {
    fn new(width: u32, height: u32, scale: f32) -> Self {
        let font =
            FontRef::try_from_slice(include_bytes!("../../assets/Manrope-SemiBold.ttf")).unwrap();
        let mut panel = Self {
            pic: RgbaImage::new(
                (scale * width as f32).round() as u32,
                (scale * height as f32).round() as u32,
            ),
            font,
            scale,
        };
        panel.box_at([0, 0, width, height], 28, [76, 97, 124]);
        panel.box_at([2, 2, width - 4, height - 4], 26, BASE);
        panel
    }
    fn box_at(&mut self, [x, y, w, h]: [u32; 4], radius: u32, rgb: [u8; 3]) {
        let px = |n: u32| (self.scale * n as f32).round() as u32;
        let (x0, y0, x1, y1, r) = (px(x), px(y), px(x + w), px(y + h), px(radius));
        let color = Rgba([rgb[0], rgb[1], rgb[2], 255]);
        for y in y0..y1 {
            let d = r.saturating_sub((y - y0).min(y1 - 1 - y));
            let inset = r - ((r * r - d * d) as f32).sqrt().round() as u32;
            for x in x0 + inset..x1 - inset {
                self.pic.put_pixel(x, y, color);
            }
        }
    }
    fn text(&mut self, center: (f32, f32), value: &str, height: f32, color: [u8; 3]) {
        let font = self.font.as_scaled(height * self.scale);
        let width: f32 = value
            .chars()
            .map(|c| font.h_advance(font.glyph_id(c)))
            .sum();
        let mut x = center.0 * self.scale - width * 0.5;
        let y = (center.1 * self.scale + 0.5 * (font.ascent() + font.descent())).round();
        for c in value.chars() {
            let mut g = font.scaled_glyph(c);
            g.position = point(x, y);
            x += font.h_advance(g.id);
            if let Some(outline) = font.outline_glyph(g) {
                let corner = outline.px_bounds().min;
                outline.draw(|i, j, a| {
                    if let Some(dst) = self.pic.get_pixel_mut_checked(
                        (corner.x + i as f32) as u32,
                        (corner.y + j as f32) as u32,
                    ) {
                        for (old, new) in dst.0.iter_mut().zip(color) {
                            *old = (f32::from(*old) * (1.0 - a) + f32::from(new) * a) as u8;
                        }
                    }
                });
            }
        }
    }
}

pub fn keyboard(k: &Keyboard, scale: f32) -> RgbaImage {
    let mut c = Canvas::new(1280, 516, scale);
    for i in 0..50 {
        let x = 34 + 122 * (i % 10) as u32;
        let y = 27 + 82 * (i / 10) as u32;
        let active = (i == 40 && k.caps && !k.symbols) || (i == 41 && k.symbols);
        let (bg, fg) = if k.cursor == i {
            ([218, 240, 255], BASE)
        } else if active {
            ([26, 105, 199], WHITE)
        } else if i >= 40 {
            ([26, 56, 93], DIM)
        } else {
            ([38, 55, 78], WHITE)
        };
        c.box_at([x, y, 114, 74], 13, bg);
        c.text(
            (x as f32 + 57.0, y as f32 + 37.0),
            &k.label(i),
            if i < 40 { 44.0 } else { 30.0 },
            fg,
        );
    }
    c.text((640.0,468.0),"A   Type       X   Erase       Y   Symbols       LB   Shift       RB   Space       RS   Move       B   Close",28.0,DIM);
    c.pic
}

pub fn status(label: &str, scale: f32) -> RgbaImage {
    let mut c = Canvas::new(740, 78, scale);
    c.text((370.0, 39.0), label, 29.0, WHITE);
    c.pic
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyboard_fits_tv_and_small_desktop_scales() {
        let mut k = Keyboard::default();
        for scale in [0.48, 0.75, 1.0, 1.75, 2.0] {
            let image = keyboard(&k, scale);
            assert!(image.width() > 600);
            assert_eq!(image.get_pixel(0, 0)[3], 0);
            assert!(status("Pointer on", scale).height() > 30);
            k.symbols = !k.symbols;
        }
        assert!(!k.label(49).is_empty());
    }
}
