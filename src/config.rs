//! Programın yanındaki ayar dosyası: satır başına `anahtar=değer`.

use crate::level::MAX_DIM;
use std::{collections::BTreeMap, fs, io, path::PathBuf};

#[derive(Default, Debug, PartialEq)]
pub struct Config {
    /// Tam ekran bir pencere açıkken o ekranda katmanı gizle.
    pub fullscreen_off: bool,
    /// Menüden seçilen dil; boşsa Windows'un dili.
    pub turkish: Option<bool>,
    /// Monitör model kodu -> karartma yüzdesi. Takılı olmayanlar da saklanır.
    pub dims: BTreeMap<String, u8>,
}

impl Config {
    pub fn parse(text: &str) -> Self {
        let mut c = Config::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            if k == "fullscreen_off" {
                c.fullscreen_off = v == "1";
            } else if k == "language" {
                c.turkish = match v { "tr" => Some(true), "en" => Some(false), _ => None };
            } else if let Some(id) = k.strip_prefix("dim.") {
                if let Ok(d) = v.parse::<u8>() {
                    c.dims.insert(id.to_string(), d.min(MAX_DIM));
                }
            }
        }
        c
    }

    pub fn to_text(&self) -> String {
        let mut s = format!("fullscreen_off={}\n", self.fullscreen_off as u8);
        if let Some(tr) = self.turkish {
            s += if tr { "language=tr\n" } else { "language=en\n" };
        }
        for (id, d) in &self.dims {
            s += &format!("dim.{id}={d}\n");
        }
        s
    }

    fn path() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.with_extension("ini"))
    }

    pub fn load() -> Self {
        let bytes = Self::path().and_then(|p| fs::read(p).ok()).unwrap_or_default();
        Self::parse(&String::from_utf8_lossy(&bytes))
    }

    /// Önce geçici dosyaya yazar; yarıda kesilirse eski ayar bozulmaz.
    pub fn save(&self) -> io::Result<()> {
        let path = Self::path().ok_or(io::ErrorKind::NotFound)?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, self.to_text())?;
        fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut c = Config { fullscreen_off: true, turkish: Some(true), ..Default::default() };
        c.dims.insert("AUS27EF".into(), 36);
        c.dims.insert("PHLC051".into(), 0);
        assert_eq!(Config::parse(&c.to_text()), c);
    }

    #[test]
    fn broken_file_is_harmless() {
        let c = Config::parse("\0\u{fffd}çöp\n=\ndim.A=999\ndim.B=-4\ndim.C=200\r\nlanguage=xx\nfullscreen_off=yes");
        assert!(!c.fullscreen_off);
        assert_eq!(c.turkish, None);
        assert_eq!(c.dims.into_iter().collect::<Vec<_>>(), [("C".to_string(), MAX_DIM)]);
        assert_eq!(Config::parse(""), Config::default());
    }
}
