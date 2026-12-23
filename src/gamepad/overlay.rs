//! A non-activating popup owned by the input thread. The fullscreen eframe
//! window may be minimized or occluded when the user wants to type.
use super::{keyboard::Keyboard, panel};
use image::RgbaImage;
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{HWND, POINT, RECT, SIZE},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

struct Popup(HWND);

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

impl Popup {
    fn create() -> Option<Self> {
        // The built-in STATIC class supplies a window procedure. Layered
        // pixels are provided by UpdateLayeredWindow instead of WM_PAINT.
        unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_TRANSPARENT,
                w!("STATIC"),
                w!("Living Room controls"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .ok()
            .map(Self)
        }
    }

    fn present(&self, mut pic: RgbaImage, work: RECT, top: bool) -> bool {
        let width = pic.width() as i32;
        let height = pic.height() as i32;
        let gap = (work.bottom - work.top) / 40;
        let origin = POINT {
            x: work.left + (work.right - work.left - width) / 2,
            y: if top {
                work.top + gap
            } else {
                work.bottom - height - gap
            },
        };
        let size = SIZE {
            cx: width,
            cy: height,
        };
        let bitmap = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            BlendFlags: 0,
        };
        // The renderer uses either fully opaque colors or transparent black.
        for pixel in pic.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        unsafe {
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(None, &bitmap, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                return false;
            };
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() || bits.is_null() {
                let _ = DeleteObject(bmp.into());
                if !dc.is_invalid() {
                    let _ = DeleteDC(dc);
                }
                return false;
            }
            // A top-down 32-bit DIB has exactly the same row pitch as our BGRA image.
            std::ptr::copy_nonoverlapping(pic.as_ptr(), bits.cast(), pic.as_raw().len());
            let old = SelectObject(dc, bmp.into());
            let ok = UpdateLayeredWindow(
                self.0,
                None,
                Some(&origin),
                Some(&size),
                Some(dc),
                Some(&POINT::default()),
                Default::default(),
                Some(&blend),
                ULW_ALPHA,
            )
            .is_ok();
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
            if ok {
                let _ = ShowWindow(self.0, SW_SHOWNOACTIVATE);
            }
            ok
        }
    }
}

#[derive(Default)]
pub struct Overlay {
    popup: Option<Popup>,
    expires: Option<Instant>,
}

impl Overlay {
    pub fn tick(&mut self, now: Instant, typing: bool) {
        if !typing && self.expires.is_none_or(|expiry| now >= expiry) {
            self.popup = None;
            self.expires = None;
        }
    }

    fn show(&mut self, target: isize, top: bool, draw: impl FnOnce(f32) -> RgbaImage) -> bool {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let monitor = MonitorFromWindow(HWND(target as *mut _), MONITOR_DEFAULTTONEAREST);
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return false;
            }
        }
        let work = info.rcWork;
        let scale = ((work.right - work.left) as f32 / 1800.0)
            .min((work.bottom - work.top) as f32 / 1050.0)
            .clamp(0.2, 2.0);
        if self.popup.is_none() {
            self.popup = Popup::create();
        }
        self.popup
            .as_ref()
            .is_some_and(|popup| popup.present(draw(scale), work, top))
    }

    pub fn keyboard(&mut self, target: isize, k: &Keyboard) -> bool {
        self.expires = None;
        self.show(target, k.top, |s| panel::keyboard(k, s))
    }

    pub fn status(&mut self, target: isize, label: &str) {
        self.expires = Some(Instant::now() + Duration::from_millis(1600));
        self.show(target, true, |s| panel::status(label, s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyboard_window_is_non_activating_and_closes_cleanly() {
        let mut overlay = Overlay::default();
        let k = Keyboard::default();
        assert!(overlay.keyboard(0, &k));
        let hwnd = overlay.popup.as_ref().unwrap().0;
        unsafe {
            let style = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
            assert!(style.contains(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW));
            assert_ne!(GetForegroundWindow(), hwnd);
        }
        overlay.tick(Instant::now(), false);
        assert!(overlay.popup.is_none());
    }
}
