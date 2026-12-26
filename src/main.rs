#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod ddc;
mod draw;
mod lang;
mod level;
mod monitors;
mod overlay;
mod registry;

use config::Config;
use draw::Canvas;
use lang::t;
use level::Level;
use overlay::Overlay;
use std::{
    cell::RefCell,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::mpsc::{Receiver, Sender},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const MSG_TRAY: u32 = WM_APP + 1;
const MSG_DDC: u32 = WM_APP + 2;
const MSG_SHOW: u32 = WM_APP + 3;

const TIMER_COMMIT: usize = 1;
const TIMER_REBUILD: usize = 2;
const TIMER_FULLSCREEN: usize = 3;
const TIMER_REPROBE: usize = 4;

/// `windows-sys` içinde yok: simge klavyeden seçildi (NIN_SELECT | NINF_KEY).
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

const HOTKEY_UP: i32 = 1;
const HOTKEY_DOWN: i32 = 2;
const HOTKEY_TOGGLE: i32 = 3;

const MENU_TOGGLE: usize = 1;
const MENU_FULLSCREEN: usize = 2;
const MENU_AUTOSTART: usize = 3;
const MENU_LANGUAGE: usize = 4;
const MENU_EXIT: usize = 5;

const PANEL_CLASS: &str = "DimDialPanel";
const STEP: i32 = 5;

struct Screen {
    key: String,
    name: String,
    hmon: isize,
    rect: RECT,
    level: Level,
    overlay: Overlay,
    /// Monitörde olduğunu bildiğimiz ışık.
    hw: Option<u8>,
    /// Cevabı beklenen yazma sayısı.
    pending: u32,
    probed: bool,
    /// Üstünde tam ekran pencere var ve kullanıcı katmanı istemiyor.
    covered: bool,
}

struct App {
    hwnd: HWND,
    screens: Vec<Screen>,
    cfg: Config,
    paused: bool,
    ddc: Sender<ddc::Cmd>,
    replies: Receiver<ddc::Reply>,
    dpi: i32,
    drag: Option<usize>,
    selected: usize,
    keyboard: bool,
    closed_at: Option<Instant>,
    hotkeys_ok: bool,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Windows bazı çağrıların içinden pencereye geri döner. O sırada `App` zaten
/// kullanımdaysa çökmek yerine `None` döner.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn wide_to_string(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

impl App {
    fn px(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    fn panel_size(&self) -> (i32, i32) {
        (self.px(360), self.px(18 + 84 * self.screens.len() as i32 + 34))
    }

    fn row_top(&self, i: usize) -> i32 {
        self.px(18 + 84 * i as i32)
    }

    /// Kaydırıcı çubuğunun sol kenarı ve genişliği.
    fn track(&self) -> (i32, i32) {
        (self.px(28), self.px(360 - 56))
    }

    fn row_at(&self, y: i32) -> Option<usize> {
        (0..self.screens.len()).find(|&i| (self.row_top(i)..self.row_top(i) + self.px(76)).contains(&y))
    }

    fn apply(&self, i: usize) {
        let s = &self.screens[i];
        let hidden = self.paused || s.covered;
        s.overlay.show(&s.rect, if hidden { 0 } else { s.level.dim });
    }

    fn apply_all(&self) {
        (0..self.screens.len()).for_each(|i| self.apply(i));
    }

    fn redraw(&self) {
        unsafe { InvalidateRect(self.hwnd, null(), 0) };
    }

    fn set_pos(&mut self, i: usize, pos: i32) {
        self.screens[i].level.set_pos(pos);
        if self.paused {
            self.paused = false;
            self.apply_all();
        } else {
            self.apply(i);
        }
        self.redraw();
    }

    /// Monitöre her adımda değil, hareket durunca yazılır.
    fn commit_soon(&self) {
        unsafe { SetTimer(self.hwnd, TIMER_COMMIT, 350, None) };
    }

    fn commit(&mut self) {
        for (i, s) in self.screens.iter_mut().enumerate() {
            if self.drag == Some(i) {
                continue;
            }
            self.cfg.dims.insert(s.key.clone(), s.level.dim);
            if let (Some(want), true) = (s.level.light, s.level.light != s.hw) {
                s.pending += 1;
                s.hw = Some(want);
                let _ = self.ddc.send(ddc::Cmd::Write { key: s.key.clone(), hmon: s.hmon, percent: want });
            }
        }
        let _ = self.cfg.save();
    }

    fn probe(&self) {
        for s in &self.screens {
            let _ = self.ddc.send(ddc::Cmd::Read { key: s.key.clone(), hmon: s.hmon });
        }
    }

    fn take_replies(&mut self) {
        while let Ok(r) = self.replies.try_recv() {
            let (ddc::Reply::Read { key, .. } | ddc::Reply::Written { key, .. }) = &r;
            let Some(i) = self.screens.iter().position(|s| s.key == *key) else { continue };
            let dragging = self.drag == Some(i);
            let s = &mut self.screens[i];
            match r {
                ddc::Reply::Read { light, .. } => {
                    s.probed = true;
                    // Kullanıcının yeni ayarı yoldayken eski okuma onu ezmesin.
                    let busy = dragging || s.pending > 0 || s.level.light != s.hw;
                    if light.is_some() && !busy {
                        s.level = Level::new(light, s.level.dim);
                        s.hw = light;
                    }
                }
                ddc::Reply::Written { percent, ok, .. } => {
                    s.pending = s.pending.saturating_sub(1);
                    if !ok && s.pending == 0 && s.hw == Some(percent) {
                        s.level = Level::new(None, s.level.dim);
                        s.hw = None;
                    }
                }
            }
            self.apply(i);
        }
        self.redraw();
    }

    /// Ekran listesini yeniler; aynı monitörün karartması korunur.
    fn rebuild(&mut self) {
        self.drag = None;
        let old = std::mem::take(&mut self.screens);
        for s in &old {
            self.cfg.dims.insert(s.key.clone(), s.level.dim);
        }
        drop(old);
        for m in monitors::list() {
            let dim = self.cfg.dims.get(&m.key).copied().unwrap_or(0);
            self.screens.push(Screen {
                key: m.key, name: m.name, hmon: m.hmon, rect: m.rect,
                level: Level::new(None, dim), overlay: Overlay::new(),
                hw: None, pending: 0, probed: false, covered: false,
            });
        }
        self.selected = 0;
        self.apply_all();
        self.probe();
        // Bilgisayar açılırken monitör geç uyanabilir; bir kez daha sor.
        unsafe { SetTimer(self.hwnd, TIMER_REPROBE, 15_000, None) };
        self.redraw();
    }

    fn check_fullscreen(&mut self) {
        let front = if self.cfg.fullscreen_off { fullscreen_rect() } else { None };
        for i in 0..self.screens.len() {
            let r = self.screens[i].rect;
            let covered = front.is_some_and(|f| f.left <= r.left && f.top <= r.top && f.right >= r.right && f.bottom >= r.bottom);
            if covered != self.screens[i].covered {
                self.screens[i].covered = covered;
                self.apply(i);
            }
        }
    }

    fn paint(&self, c: &mut Canvas) {
        const BG: u32 = 0x202124;
        const TEXT: u32 = 0xF1F1F1;
        const MUTED: u32 = 0x9AA0A6;
        const TRACK: u32 = 0x45474B;
        const LIGHT: u32 = 0xF2C14E;
        const DIM: u32 = 0x7C8CA8;
        let (w, h) = self.panel_size();
        let (left, width) = self.track();
        let rect = |top: i32, height: i32| RECT { left: self.px(20), top, right: w - self.px(20), bottom: top + height };
        let f = |v: i32| v as f32;
        c.fill(BG);
        for (i, s) in self.screens.iter().enumerate() {
            let top = self.row_top(i);
            c.text(&s.name, rect(top, self.px(22)), self.px(15), true, TEXT, false);
            c.text(&s.level.label(lang::turkish()), rect(top, self.px(22)), self.px(14), false, TEXT, true);

            let y = f(top + self.px(39));
            let (th, r) = (f(self.px(6)), f(self.px(9)));
            let at = |pos: i32| f(left) + f(width) * f(pos) / f(s.level.max_pos());
            let x = at(s.level.pos());
            let zero = at(level::MAX_DIM as i32);
            c.round_rect(f(left), y - th / 2.0, f(width), th, th, TRACK);
            c.round_rect(f(left), y - th / 2.0, (x.min(zero) - f(left)).max(th), th, th, DIM);
            if s.level.light.is_some() {
                if x > zero {
                    c.round_rect(zero, y - th / 2.0, x - zero, th, th, LIGHT);
                }
                let (tw, tall) = (f(self.px(2)), f(self.px(14)));
                c.round_rect(zero - tw / 2.0, y - tall / 2.0, tw, tall, 0.0, MUTED);
            }
            if self.keyboard && self.selected == i {
                c.circle(x, y, r + f(self.px(3)), MUTED);
            }
            c.circle(x, y, r, TEXT);

            let hint = rect(top + self.px(52), self.px(18));
            if s.level.light.is_some() {
                c.text(t("karartma", "dimming"), hint, self.px(12), false, MUTED, false);
                c.text(t("monitörün ışığı", "monitor's own light"), hint, self.px(12), false, MUTED, true);
            } else {
                let text = if s.probed {
                    t("Monitör cevap vermiyor, katmanla kararır", "No reply from the monitor, dimmed with a layer")
                } else {
                    t("Monitör yoklanıyor…", "Checking the monitor…")
                };
                c.text(text, hint, self.px(12), false, MUTED, false);
            }
        }
        let foot = if self.paused {
            t("Karartma kapalı. Ctrl+Win+Home ile açılır", "Dimming is off. Ctrl+Win+Home turns it on")
        } else if self.hotkeys_ok {
            t("Ctrl+Win+↑↓ tüm ekranlar · Ctrl+Win+Home kapat/aç", "Ctrl+Win+↑↓ all screens · Ctrl+Win+Home off/on")
        } else {
            t("Kısayolların bazılarını başka program kullanıyor", "Another program uses some of the shortcuts")
        };
        c.text(foot, rect(h - self.px(34), self.px(20)), self.px(12), false, MUTED, false);
    }
}

/// Öndeki pencere gerçekten tam ekransa konumu.
fn fullscreen_rect() -> Option<RECT> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() {
            return None;
        }
        let mut class = [0u16; 64];
        GetClassNameW(h, class.as_mut_ptr(), class.len() as i32);
        // Masaüstü, görev görünümü ve başlat menüsü de ekranı kaplar.
        if ["Progman", "WorkerW", "XamlExplorerHostIslandWindow", "Windows.UI.Core.CoreWindow"].contains(&wide_to_string(&class).as_str()) {
            return None;
        }
        // Büyütülmüş normal pencerelerin başlık çubuğu olur.
        if GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION {
            return None;
        }
        let mut r: RECT = zeroed();
        (GetWindowRect(h, &mut r) != 0).then_some(r)
    }
}

// Aşağıdakiler `App` kullanımda değilken çağrılır: pencereye geri mesaj doğururlar.

fn show_panel(anchor: POINT) {
    unsafe {
        let mon = MonitorFromPoint(anchor, MONITOR_DEFAULTTOPRIMARY);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96, 96);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let Some((hwnd, w, h, gap)) = with(|a| {
            a.dpi = dx as i32;
            a.keyboard = false;
            a.probe();
            let (w, h) = a.panel_size();
            (a.hwnd, w, h, a.px(12))
        }) else { return };
        let r = mi.rcWork;
        SetWindowPos(hwnd, HWND_TOPMOST, r.right - w - gap, r.bottom - h - gap, w, h, SWP_SHOWWINDOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
        with(|a| a.apply_all()); // Panel de katmanın altında kalsın, gözü almasın.
    }
}

fn hide_panel(hwnd: HWND) {
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            with(|a| a.closed_at = Some(Instant::now()));
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn toggle_dimming() {
    with(|a| {
        a.paused = !a.paused;
        a.apply_all();
        a.redraw();
    });
    update_tray(NIM_MODIFY);
}

fn step_all(delta: i32) {
    with(|a| {
        for i in 0..a.screens.len() {
            let pos = a.screens[i].level.pos();
            a.set_pos(i, pos + delta);
        }
        a.commit_soon();
    });
}

fn update_tray(action: u32) {
    let Some((hwnd, tip)) = with(|a| {
        let mut text = String::from("DimDial");
        for s in &a.screens {
            text += &format!("\n{}: {}", s.name, if a.paused && s.level.dim > 0 { t("karartma kapalı", "dimming off").into() } else { s.level.label(lang::turkish()) });
        }
        (a.hwnd, text)
    }) else { return };
    unsafe {
        let mut n: NOTIFYICONDATAW = zeroed();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = hwnd;
        n.uID = 1;
        n.uFlags = NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        n.uCallbackMessage = MSG_TRAY;
        let max = n.szTip.len() - 1;
        for (d, c) in n.szTip[..max].iter_mut().zip(tip.encode_utf16()) {
            *d = c;
        }
        if action == NIM_ADD {
            let size = GetSystemMetrics(SM_CXSMICON);
            n.hIcon = draw::tray_icon(size, if registry::light_taskbar() { 0x202124 } else { 0xFFFFFF });
            n.uFlags |= NIF_ICON;
        }
        Shell_NotifyIconW(action, &n);
        if action == NIM_ADD {
            n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &n);
            DestroyIcon(n.hIcon);
        }
    }
}

fn show_menu(hwnd: HWND, x: i32, y: i32) {
    let Some((paused, fullscreen)) = with(|a| (a.paused, a.cfg.fullscreen_off)) else { return };
    let autostart = registry::autostart();
    let picked = unsafe {
        let menu = CreatePopupMenu();
        let add = |id: usize, text: &str, on: bool| {
            AppendMenuW(menu, MF_STRING | if on { MF_CHECKED } else { 0 }, id, wide(text).as_ptr());
        };
        add(MENU_TOGGLE, if paused { t("Karartmayı aç\tCtrl+Win+Home", "Turn dimming on\tCtrl+Win+Home") } else { t("Karartmayı kapat\tCtrl+Win+Home", "Turn dimming off\tCtrl+Win+Home") }, false);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(MENU_FULLSCREEN, t("Tam ekranda karartma (oyun, film)", "Dim full-screen games and films"), !fullscreen);
        add(MENU_AUTOSTART, t("Windows'la başlat", "Start with Windows"), autostart);
        add(MENU_LANGUAGE, t("English", "Türkçe"), false);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(MENU_EXIT, t("Çıkış", "Exit"), false);
        SetForegroundWindow(hwnd); // Yoksa menü dışarı tıklayınca kapanmaz.
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN, x, y, 0, hwnd, null());
        DestroyMenu(menu);
        id as usize
    };
    match picked {
        MENU_TOGGLE => toggle_dimming(),
        MENU_FULLSCREEN => {
            with(|a| {
                a.cfg.fullscreen_off = !a.cfg.fullscreen_off;
                let _ = a.cfg.save();
                watch_fullscreen(a);
                a.check_fullscreen();
            });
        }
        MENU_AUTOSTART => {
            if !registry::set_autostart(!autostart) {
                unsafe { MessageBoxW(hwnd, wide(t("Başlangıç ayarı değiştirilemedi.", "Could not change the startup setting.")).as_ptr(), wide("DimDial").as_ptr(), MB_ICONWARNING) };
            }
        }
        MENU_LANGUAGE => {
            with(|a| {
                lang::set(!lang::turkish());
                a.cfg.turkish = Some(lang::turkish());
                a.commit();
                a.rebuild(); // Adı olmayan ekranların adı da değişsin.
            });
            update_tray(NIM_MODIFY);
        }
        MENU_EXIT => unsafe {
            DestroyWindow(hwnd);
        },
        _ => {}
    }
}

/// Öndeki pencere sadece bu seçenek açıkken izlenir.
fn watch_fullscreen(a: &App) {
    unsafe {
        if a.cfg.fullscreen_off {
            SetTimer(a.hwnd, TIMER_FULLSCREEN, 1000, None);
        } else {
            KillTimer(a.hwnd, TIMER_FULLSCREEN);
        }
    }
}

/// Öne geçen pencere (görev çubuğu dahil) katmanın üstüne çıkmasın.
unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    with(|a| {
        a.check_fullscreen();
        a.apply_all();
    });
}

fn low(v: isize) -> i32 {
    v as i16 as i32
}

fn high(v: isize) -> i32 {
    (v >> 16) as i16 as i32
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        MSG_TRAY => {
            let at = POINT { x: low(wp as isize), y: high(wp as isize) };
            match low(lp) as u32 {
                NIN_SELECT | NIN_KEYSELECT => {
                    // Simgeye basmak açık paneli zaten kapatır; bırakınca geri açma.
                    let just_closed = with(|a| a.closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(300)));
                    if just_closed != Some(true) {
                        show_panel(at);
                    }
                }
                WM_CONTEXTMENU => show_menu(hwnd, at.x, at.y),
                _ => {}
            }
        }
        MSG_SHOW => show_panel(POINT { x: 0, y: 0 }),
        MSG_DDC => {
            with(|a| a.take_replies());
            update_tray(NIM_MODIFY);
        }
        WM_HOTKEY => match wp as i32 {
            HOTKEY_UP => step_all(STEP),
            HOTKEY_DOWN => step_all(-STEP),
            _ => toggle_dimming(),
        },
        WM_TIMER => match wp {
            TIMER_COMMIT => {
                KillTimer(hwnd, TIMER_COMMIT);
                with(|a| a.commit());
                update_tray(NIM_MODIFY);
            }
            TIMER_REBUILD => {
                KillTimer(hwnd, TIMER_REBUILD);
                hide_panel(hwnd);
                with(|a| a.rebuild());
            }
            TIMER_REPROBE => {
                KillTimer(hwnd, TIMER_REPROBE);
                with(|a| a.probe());
            }
            _ => {
                with(|a| a.check_fullscreen());
            }
        },
        // Monitörler uyanırken art arda gelir; durulmasını bekle.
        WM_DISPLAYCHANGE => {
            SetTimer(hwnd, TIMER_REBUILD, 1500, None);
        }
        WM_POWERBROADCAST => {
            if wp as u32 == PBT_APMRESUMEAUTOMATIC {
                SetTimer(hwnd, TIMER_REBUILD, 1500, None);
            }
            return 1;
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            with(|a| {
                let (w, h) = a.panel_size();
                if let Some(mut c) = Canvas::new(w, h) {
                    a.paint(&mut c);
                    BitBlt(dc, 0, 0, w, h, c.dc, 0, 0, SRCCOPY);
                }
            });
            EndPaint(hwnd, &ps);
        }
        WM_ERASEBKGND => return 1,
        // Alt+F4 paneli kapatsın, programı değil.
        WM_SYSCOMMAND if wp as u32 & 0xFFF0 == SC_CLOSE => hide_panel(hwnd),
        WM_DPICHANGED => {} // Boyutu `show_panel` belirler.
        WM_ACTIVATE => {
            if low(wp as isize) as u32 == WA_INACTIVE {
                hide_panel(hwnd);
            }
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE => {
            let grabbed = with(|a| {
                if msg == WM_LBUTTONDOWN {
                    a.drag = a.row_at(high(lp));
                    a.selected = a.drag.unwrap_or(a.selected);
                    a.keyboard = false;
                }
                let i = a.drag?;
                let (left, width) = a.track();
                let l = a.screens[i].level;
                a.set_pos(i, l.snap(level::pos_from_x(low(lp), left, width, l.max_pos())));
                Some(())
            });
            if msg == WM_LBUTTONDOWN && grabbed.flatten().is_some() {
                SetCapture(hwnd);
            }
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
        }
        WM_CAPTURECHANGED => {
            with(|a| {
                if a.drag.take().is_some() {
                    a.commit();
                }
            });
            update_tray(NIM_MODIFY);
        }
        WM_MOUSEWHEEL => {
            let mut p = POINT { x: low(lp), y: high(lp) };
            ScreenToClient(hwnd, &mut p);
            with(|a| {
                if let Some(i) = a.row_at(p.y) {
                    let dir = high(wp as isize).signum();
                    a.set_pos(i, a.screens[i].level.pos() + 2 * dir);
                    a.commit_soon();
                }
            });
        }
        WM_KEYDOWN => {
            let delta = match wp as u16 {
                VK_ESCAPE => {
                    hide_panel(hwnd);
                    return 0;
                }
                VK_LEFT => -1,
                VK_RIGHT => 1,
                VK_NEXT => -10,
                VK_PRIOR => 10,
                VK_TAB | VK_UP | VK_DOWN => 0,
                _ => return 0,
            };
            with(|a| {
                let n = a.screens.len();
                if n == 0 {
                    return;
                }
                a.keyboard = true;
                if delta == 0 {
                    a.selected = (a.selected + if wp as u16 == VK_UP { n - 1 } else { 1 }) % n;
                    a.redraw();
                } else {
                    a.set_pos(a.selected, a.screens[a.selected].level.pos() + delta);
                    a.commit_soon();
                }
            });
        }
        WM_DESTROY => {
            with(|a| {
                a.drag = None;
                a.commit();
            });
            let mut n: NOTIFYICONDATAW = zeroed();
            n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            n.hWnd = hwnd;
            n.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &n);
            PostQuitMessage(0);
        }
        _ => {
            // Explorer yeniden başladıysa simge silinmiştir.
            if msg == TASKBAR_CREATED.with(|m| *m) {
                update_tray(NIM_ADD);
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
    }
    0
}

thread_local!(static TASKBAR_CREATED: u32 = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) });

fn main() {
    unsafe {
        let class = wide(PANEL_CLASS);
        // Süreç bitene kadar açık kalır; ikinci kopyayı engeller.
        CreateMutexW(null(), 0, wide("Local\\DimDial").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let other = FindWindowW(class.as_ptr(), null());
            if !other.is_null() {
                AllowSetForegroundWindow(ASFW_ANY);
                PostMessageW(other, MSG_SHOW, 0, 0);
            }
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class.as_ptr(), wide("DimDial").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        if hwnd.is_null() {
            return;
        }
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &round as *const _ as _, 4);

        let mods = MOD_CONTROL | MOD_WIN;
        let hotkeys_ok = [(HOTKEY_UP, VK_UP, 0), (HOTKEY_DOWN, VK_DOWN, 0), (HOTKEY_TOGGLE, VK_HOME, MOD_NOREPEAT)]
            .map(|(id, key, extra)| RegisterHotKey(hwnd, id, mods | extra, key as u32) != 0)
            .iter()
            .all(|&ok| ok);

        let cfg = Config::load();
        lang::init(cfg.turkish);
        let (ddc, replies) = ddc::start(hwnd as isize, MSG_DDC);
        let mut app = App {
            hwnd, screens: Vec::new(), cfg, paused: false, ddc, replies,
            dpi: 96, drag: None, selected: 0, keyboard: false, closed_at: None, hotkeys_ok,
        };
        app.rebuild();
        watch_fullscreen(&app);
        APP.with(|a| *a.borrow_mut() = Some(app));

        registry::repair_autostart();
        update_tray(NIM_ADD);
        let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        if !std::env::args().any(|a| a == registry::HIDDEN_ARG) {
            PostMessageW(hwnd, MSG_SHOW, 0, 0);
        }

        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
        UnhookWinEvent(hook);
        // Katmanlar kapanır; kuyruktaki son yazmanın bitmesi için kısa süre tanı.
        let app = APP.with(|a| a.borrow_mut().take());
        if let Some(app) = app {
            let waiting = app.screens.iter().map(|s| s.pending).sum::<u32>();
            drop(app.screens);
            for _ in 0..waiting {
                let _ = app.replies.recv_timeout(Duration::from_secs(1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(levels: &[Level]) -> App {
        let names = ["VG27AQ3A", "Philips 222E", "U2720Q (1)", "U2720Q (2)", "Ekran 5", "LG HDR 4K"];
        let screens = levels.iter().enumerate().map(|(i, &level)| Screen {
            key: format!("M{i}"), name: names[i].into(), hmon: 0, rect: unsafe { zeroed() }, level,
            overlay: Overlay::new(), hw: level.light, pending: 0, probed: true, covered: false,
        });
        App {
            hwnd: null_mut(), screens: screens.collect(), cfg: Config::default(), paused: false,
            ddc: std::sync::mpsc::channel().0, replies: std::sync::mpsc::channel().1,
            dpi: 144, drag: None, selected: 0, keyboard: false, closed_at: None, hotkeys_ok: true,
        }
    }

    #[test]
    fn panel_has_a_row_for_every_monitor() {
        let all = [Level::new(Some(40), 0), Level::new(None, 36), Level::new(Some(0), 20), Level::new(Some(100), 0), Level::new(None, 0), Level::new(Some(0), 0)];
        for n in 0..=all.len() {
            let a = app(&all[..n]);
            let (w, h) = a.panel_size();
            let mut c = Canvas::new(w, h).unwrap();
            for tr in [true, false] {
                lang::set(tr);
                a.paint(&mut c);
                // Gözle bakmak için: RENDER_DIR=klasör cargo test
                if let Ok(dir) = std::env::var("RENDER_DIR") {
                    let bytes: Vec<u8> = c.pixels().iter().flat_map(|p| p.to_le_bytes()).collect();
                    std::fs::write(format!("{dir}/panel{n}_{}_{w}x{h}.raw", if tr { "tr" } else { "en" }), bytes).unwrap();
                }
            }
            for i in 0..n {
                assert_eq!(a.row_at(a.row_top(i) + a.px(39)), Some(i));
                assert!(a.row_top(i) + a.px(76) <= h);
            }
            assert_eq!(a.row_at(h - 1), None);
        }
    }
}
