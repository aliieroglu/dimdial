//! Takılı ekranların listesi.

use crate::{lang::t, wide_to_string};
use std::{collections::HashMap, mem::{size_of, zeroed}, ptr::null};
use windows_sys::{
    core::BOOL,
    Win32::{
        Devices::Display::*,
        Foundation::{LPARAM, RECT},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::EDD_GET_DEVICE_INTERFACE_NAME,
    },
};

pub struct Monitor {
    /// Model kodu (ör. `AUS27EF`). Kablo başka çıkışa takılınca değişmez.
    pub key: String,
    pub name: String,
    pub hmon: isize,
    pub rect: RECT,
}

pub fn list() -> Vec<Monitor> {
    let names = friendly_names();
    let mut out: Vec<Monitor> = Vec::new();
    for hmon in handles() {
        unsafe {
            let mut mi: MONITORINFOEXW = zeroed();
            mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(hmon as _, &mut mi as *mut _ as *mut MONITORINFO) == 0 {
                continue;
            }
            let mut dd: DISPLAY_DEVICEW = zeroed();
            dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            EnumDisplayDevicesW(mi.szDevice.as_ptr(), 0, &mut dd, EDD_GET_DEVICE_INTERFACE_NAME);
            let path = wide_to_string(&dd.DeviceID).to_lowercase();
            let model = model_code(&path).unwrap_or_else(|| wide_to_string(&mi.szDevice).replace(['\\', '.', '='], ""));
            let name = names.get(&path).cloned().unwrap_or_default();
            out.push(Monitor { key: model, name, hmon, rect: mi.monitorInfo.rcMonitor });
        }
    }
    // Masaüstündeki yerleşime göre soldan sağa.
    out.sort_by_key(|m| (m.rect.left, m.rect.top));
    tell_apart(&mut out, t("Ekran", "Display"));
    out
}

/// Aynı modelden birkaç monitör varsa anahtar ve adlarını ayırır, adsızlara ad verir.
fn tell_apart(list: &mut [Monitor], unnamed: &str) {
    let models: Vec<String> = list.iter().map(|m| m.key.clone()).collect();
    for (i, m) in list.iter_mut().enumerate() {
        if m.name.is_empty() {
            m.name = format!("{unnamed} {}", i + 1);
        }
        let nth = models[..=i].iter().filter(|k| **k == models[i]).count();
        if models.iter().filter(|k| **k == models[i]).count() > 1 {
            m.name = format!("{} ({nth})", m.name);
        }
        if nth > 1 {
            m.key = format!("{}#{nth}", m.key);
        }
    }
}

fn model_code(path: &str) -> Option<String> {
    path.split('#').nth(1).filter(|s| !s.is_empty()).map(str::to_uppercase)
}

fn handles() -> Vec<isize> {
    unsafe extern "system" fn push(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        (*(out as *mut Vec<isize>)).push(m as isize);
        1
    }
    let mut v: Vec<isize> = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), null(), Some(push), &mut v as *mut _ as LPARAM) };
    v
}

/// Aygıt yolu -> monitörün kendi bildirdiği ad.
fn friendly_names() -> HashMap<String, String> {
    let mut names = HashMap::new();
    unsafe {
        let (mut np, mut nm) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != 0 {
            return names;
        }
        let mut paths = vec![zeroed::<DISPLAYCONFIG_PATH_INFO>(); np as usize];
        let mut modes = vec![zeroed::<DISPLAYCONFIG_MODE_INFO>(); nm as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), std::ptr::null_mut()) != 0 {
            return names;
        }
        for p in &paths[..np as usize] {
            let mut t: DISPLAYCONFIG_TARGET_DEVICE_NAME = zeroed();
            t.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            t.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            t.header.adapterId = p.targetInfo.adapterId;
            t.header.id = p.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut t.header) == 0 {
                names.insert(
                    wide_to_string(&t.monitorDevicePath).to_lowercase(),
                    wide_to_string(&t.monitorFriendlyDeviceName).trim().to_string(),
                );
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_monitors_get_their_own_row() {
        let mon = |key: &str, name: &str| Monitor { key: key.into(), name: name.into(), hmon: 0, rect: unsafe { zeroed() } };
        let mut l = [mon("DELA1", "U2720Q"), mon("BOE0", ""), mon("DELA1", "U2720Q"), mon("DELA1", "U2720Q")];
        tell_apart(&mut l, "Ekran");
        assert_eq!(l.each_ref().map(|m| m.key.as_str()), ["DELA1", "BOE0", "DELA1#2", "DELA1#3"]);
        assert_eq!(l.each_ref().map(|m| m.name.as_str()), ["U2720Q (1)", "Ekran 2", "U2720Q (2)", "U2720Q (3)"]);
    }

    #[test]
    fn model_code_ignores_the_port() {
        let a = model_code(r"\\?\display#phlc051#5&313f985&0&uid4352#{e6f07b5f}");
        let b = model_code(r"\\?\display#phlc051#7&1&0&uid99#{e6f07b5f}");
        assert_eq!(a.as_deref(), Some("PHLC051"));
        assert_eq!(a, b);
        assert_eq!(model_code(""), None);
    }
}
