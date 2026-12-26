//! Arayüz dili: Türkçe ya da İngilizce.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

static TURKISH: AtomicBool = AtomicBool::new(false);
const LANG_TURKISH: u16 = 0x1F;

/// Kullanıcı seçmediyse Windows'un diline uyar.
pub fn init(choice: Option<bool>) {
    set(choice.unwrap_or_else(|| unsafe { GetUserDefaultUILanguage() } & 0x3FF == LANG_TURKISH));
}

pub fn set(turkish: bool) {
    TURKISH.store(turkish, Relaxed);
}

pub fn turkish() -> bool {
    TURKISH.load(Relaxed)
}

pub fn t(tr: &'static str, en: &'static str) -> &'static str {
    if turkish() { tr } else { en }
}
