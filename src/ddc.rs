//! Monitörün kendi ışığını DDC/CI ile okuyup yazar.
//!
//! Her çağrı onlarca milisaniye sürebildiği için ayrı iş parçacığında çalışır.
//! Cevaplar kuyruğa konur, pencereye `wake_msg` ile haber verilir.

use std::{
    sync::mpsc::{channel, Receiver, Sender},
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Devices::Display::*, Foundation::HANDLE, UI::WindowsAndMessaging::PostMessageW,
};

const VCP_BRIGHTNESS: u8 = 0x10;
const TRIES: u32 = 3;

pub enum Cmd {
    Read { key: String, hmon: isize },
    Write { key: String, hmon: isize, percent: u8 },
}

pub enum Reply {
    /// `light` boşsa monitör cevap vermedi.
    Read { key: String, light: Option<u8> },
    Written { key: String, percent: u8, ok: bool },
}

pub fn start(hwnd: isize, wake_msg: u32) -> (Sender<Cmd>, Receiver<Reply>) {
    let (cmd_tx, cmd_rx) = channel::<Cmd>();
    let (reply_tx, reply_rx) = channel();
    thread::spawn(move || {
        for cmd in cmd_rx {
            let reply = match cmd {
                Cmd::Read { hmon, key } => {
                    let light = with_monitor(hmon, |h| read(h).map(|(cur, max)| to_percent(cur, max)));
                    Reply::Read { key, light }
                }
                Cmd::Write { key, hmon, percent } => {
                    let ok = with_monitor(hmon, |h| write(h, percent)).is_some();
                    Reply::Written { key, percent, ok }
                }
            };
            if reply_tx.send(reply).is_err() {
                return;
            }
            unsafe { PostMessageW(hwnd as _, wake_msg, 0, 0) };
        }
    });
    (cmd_tx, reply_rx)
}

fn with_monitor<T>(hmon: isize, f: impl Fn(HANDLE) -> Option<T>) -> Option<T> {
    unsafe {
        let mut n = 0;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon as _, &mut n) == 0 || n == 0 {
            return None;
        }
        let mut list = vec![std::mem::zeroed::<PHYSICAL_MONITOR>(); n as usize];
        if GetPhysicalMonitorsFromHMONITOR(hmon as _, n, list.as_mut_ptr()) == 0 {
            return None;
        }
        let out = list.iter().find_map(|m| f(m.hPhysicalMonitor));
        DestroyPhysicalMonitors(n, list.as_ptr());
        out
    }
}

fn retry<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
    for i in 0..TRIES {
        if i > 0 {
            thread::sleep(Duration::from_millis(80));
        }
        if let Some(v) = f() {
            return Some(v);
        }
    }
    None
}

fn read(h: HANDLE) -> Option<(u32, u32)> {
    retry(|| unsafe {
        let (mut cur, mut max) = (0, 0);
        let ok = GetVCPFeatureAndVCPFeatureReply(h, VCP_BRIGHTNESS, std::ptr::null_mut(), &mut cur, &mut max);
        (ok != 0 && max > 0).then_some((cur, max))
    })
}

fn write(h: HANDLE, percent: u8) -> Option<()> {
    let (cur, max) = read(h)?;
    let value = from_percent(percent, max);
    if value == cur {
        return Some(());
    }
    retry(|| unsafe { (SetVCPFeature(h, VCP_BRIGHTNESS, value) != 0).then_some(()) })
}

fn to_percent(cur: u32, max: u32) -> u8 {
    ((cur.min(max) * 100 + max / 2) / max) as u8
}

fn from_percent(p: u8, max: u32) -> u32 {
    (p.min(100) as u32 * max + 50) / 100
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_scaling() {
        assert_eq!((to_percent(0, 100), to_percent(100, 100)), (0, 100));
        assert_eq!((to_percent(128, 255), from_percent(50, 255)), (50, 128));
        assert_eq!((to_percent(300, 255), from_percent(200, 80)), (100, 80));
        for p in 0..=100 {
            assert_eq!(to_percent(from_percent(p, 100), 100), p);
        }
    }
}
