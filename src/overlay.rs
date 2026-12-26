//! Ekranın üstüne serilen, tıklamaları geçiren siyah katman.

use crate::{level, wide};
use std::{mem::zeroed, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetStockObject, BLACK_BRUSH},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

pub struct Overlay(HWND);

impl Overlay {
    pub fn new() -> Self {
        unsafe {
            let class = wide("DimDialLayer");
            let inst = GetModuleHandleW(null());
            let mut wc: WNDCLASSW = zeroed();
            wc.lpfnWndProc = Some(DefWindowProcW);
            wc.hInstance = inst;
            wc.lpszClassName = class.as_ptr();
            wc.hbrBackground = GetStockObject(BLACK_BRUSH);
            RegisterClassW(&wc); // İkinci çağrıda zaten kayıtlıdır.
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let h = CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
            // Kabuk bunu tam ekran uygulama sanıp görev çubuğunu saklamasın.
            SetPropW(h, wide("NonRudeHWND").as_ptr(), 1 as _);
            // Ekran görüntüleri karanlık çıkmasın. Deneme derlemesinde görünür kalır.
            if !cfg!(debug_assertions) {
                SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
            }
            Overlay(h)
        }
    }

    /// `dim` 0 ise pencere tamamen gizlenir; oyunlara hiçbir etkisi kalmaz.
    pub fn show(&self, r: &RECT, dim: u8) {
        unsafe {
            if dim == 0 {
                ShowWindow(self.0, SW_HIDE);
                return;
            }
            SetLayeredWindowAttributes(self.0, 0, level::alpha(dim), LWA_ALPHA);
            SetWindowPos(self.0, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            RemovePropW(self.0, wide("NonRudeHWND").as_ptr());
            DestroyWindow(self.0);
        }
    }
}
