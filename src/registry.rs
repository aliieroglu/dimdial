//! Windows'la başlama kaydı ve görev çubuğu teması (sadece geçerli kullanıcı).

use crate::{wide, wide_to_string};
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "DimDial";
/// Windows başlatınca panel açılmasın.
pub const HIDDEN_ARG: &str = "--hidden";

fn command() -> Option<String> {
    Some(format!("\"{}\" {HIDDEN_ARG}", std::env::current_exe().ok()?.display()))
}

fn current() -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr() as _, &mut size)
    };
    (r == 0).then(|| wide_to_string(&buf))
}

pub fn autostart() -> bool {
    current().is_some()
}

pub fn set_autostart(on: bool) -> bool {
    unsafe {
        if !on {
            return RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr()) == 0;
        }
        let Some(cmd) = command() else { return false };
        let v = wide(&cmd);
        RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32) == 0
    }
}

/// Program başka klasöre taşındıysa başlangıç kaydını yeni yere çevirir.
pub fn repair_autostart() {
    if let Some(old) = current() {
        if command().is_some_and(|new| new != old) {
            set_autostart(true);
        }
    }
}

pub fn light_taskbar() -> bool {
    let (mut v, mut size) = (0u32, 4u32);
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), wide("SystemUsesLightTheme").as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut _ as _, &mut size)
    };
    r == 0 && v == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kayıt defterine yazar; elle çalıştırılır: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn autostart_on_and_off() {
        assert!(!autostart(), "zaten kayıtlı, dokunma");
        assert!(set_autostart(true));
        assert_eq!(current(), command());
        assert!(set_autostart(false));
        assert!(!autostart());
    }
}
