//! Panel ve tepsi simgesi için küçük çizim yüzeyi.

use crate::wide;
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub struct Canvas {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    px: *mut u32,
    w: i32,
    h: i32,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let mut bi: BITMAPINFO = zeroed();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h; // Satırlar yukarıdan aşağı.
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as _);
            Some(Canvas { dc, bmp, old, px: bits as *mut u32, w, h })
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.px, (self.w * self.h) as usize)
        }
    }

    pub fn fill(&mut self, color: u32) {
        self.pixels().fill(color);
    }

    /// Kenarları yumuşatılmış, köşeleri yuvarlak dikdörtgen.
    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
        let (cw, ch) = (self.w, self.h);
        let (cx, cy, r) = (x + w / 2.0, y + h / 2.0, r.min(w / 2.0).min(h / 2.0));
        let px = self.pixels();
        for j in (y.floor() as i32 - 1).max(0)..(((y + h).ceil() as i32) + 1).min(ch) {
            for i in (x.floor() as i32 - 1).max(0)..(((x + w).ceil() as i32) + 1).min(cw) {
                let dx = ((i as f32 + 0.5 - cx).abs() - (w / 2.0 - r)).max(0.0);
                let dy = ((j as f32 + 0.5 - cy).abs() - (h / 2.0 - r)).max(0.0);
                let cover = (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
                let p = &mut px[(j * cw + i) as usize];
                *p = mix(*p, color, cover);
            }
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: u32) {
        self.round_rect(cx - r, cy - r, 2.0 * r, 2.0 * r, r, color);
    }

    pub fn text(&mut self, s: &str, mut rc: RECT, px: i32, bold: bool, color: u32, right: bool) {
        unsafe {
            let weight = if bold { FW_SEMIBOLD } else { FW_NORMAL };
            let font = CreateFontW(-px, 0, 0, 0, weight as i32, 0, 0, 0, DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _,
                CLIP_DEFAULT_PRECIS as _, CLEARTYPE_QUALITY as _, 0, wide("Segoe UI").as_ptr());
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, (color >> 16 & 0xff) | (color & 0xff00) | (color & 0xff) << 16);
            let align = if right { DT_RIGHT } else { DT_LEFT };
            DrawTextW(self.dc, wide(s).as_ptr(), -1, &mut rc, align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = ((a >> s & 0xff) as f32, (b >> s & 0xff) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

/// Güneş: içi boş daire ve sekiz ışın. `color` simgenin rengi.
pub fn tray_icon(size: i32, color: u32) -> HICON {
    let Some(mut c) = Canvas::new(size, size) else { return null_mut() };
    let n = size as f32;
    let half = (n * 0.09).max(1.2) / 2.0; // Çizgi kalınlığının yarısı.
    let px = c.pixels();
    for j in 0..size {
        for i in 0..size {
            let (x, y) = (i as f32 + 0.5 - n / 2.0, j as f32 + 0.5 - n / 2.0);
            let ring = (x.hypot(y) - n * 0.19).abs();
            let ray = (0..8).map(|k| {
                let (sin, cos) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                let along = (x * cos + y * sin).clamp(n * 0.36, n * 0.44);
                (x - cos * along).hypot(y - sin * along)
            });
            let a = (half - ray.fold(ring, f32::min) + 0.5).clamp(0.0, 1.0);
            px[(j * size + i) as usize] = ((a * 255.0).round() as u32) << 24 | color;
        }
    }
    unsafe {
        SelectObject(c.dc, c.old);
        let mask = CreateBitmap(size, size, 1, 1, null());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: c.bmp };
        let icon = CreateIconIndirect(&info);
        DeleteObject(mask);
        icon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_is_a_sun_with_an_empty_middle() {
        for size in [16, 18, 24, 32] {
            let icon = tray_icon(size, 0xFFFFFF);
            assert!(!icon.is_null());
            let mut c = Canvas::new(size, size).unwrap();
            c.fill(0);
            unsafe {
                DrawIconEx(c.dc, 0, 0, icon, size, size, 0, null_mut(), DI_NORMAL);
                DestroyIcon(icon);
            }
            let px = c.pixels();
            let lit = |x: i32, y: i32| px[(y * size + x) as usize] & 0xff;
            let mid = size / 2;
            assert!(lit(mid, mid) < 60, "orta boş olmalı ({size})");
            assert!(lit(mid, size / 10) > 100, "üst ışın görünmeli ({size})");
            assert_eq!(lit(0, 0), 0, "köşe saydam olmalı ({size})");
            // Gözle bakmak için: RENDER_DIR=klasör cargo test
            if let Ok(dir) = std::env::var("RENDER_DIR") {
                let bytes: Vec<u8> = px.iter().map(|p| (p & 0xff) as u8).collect();
                std::fs::write(format!("{dir}/tray{size}.raw"), bytes).unwrap();
            }
        }
    }
}
