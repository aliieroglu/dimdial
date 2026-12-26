//! Kaydırıcı konumunu gerçek ışık ve karartma katmanına çeviren hesap.
//!
//! Konum 0 en karanlık uçtur. İlk `MAX_DIM` adım katmanı kaldırır, monitör
//! cevap veriyorsa sonraki 100 adım gerçek ışığı açar.

/// Katman en fazla bu kadar koyulaşır; ekran hiç tam siyah olmaz.
pub const MAX_DIM: u8 = 90;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Monitörün kendi ışığı, yüzde. `None`: monitör cevap vermiyor.
    pub light: Option<u8>,
    /// Katmanın koyuluğu, yüzde.
    pub dim: u8,
}

impl Level {
    /// Gerçek ışık açıkken katman olmaz.
    pub fn new(light: Option<u8>, dim: u8) -> Self {
        let light = light.map(|l| l.min(100));
        let dim = if light.unwrap_or(0) > 0 { 0 } else { dim.min(MAX_DIM) };
        Level { light, dim }
    }

    pub fn max_pos(&self) -> i32 {
        MAX_DIM as i32 + if self.light.is_some() { 100 } else { 0 }
    }

    pub fn pos(&self) -> i32 {
        MAX_DIM as i32 - self.dim as i32 + self.light.unwrap_or(0) as i32
    }

    pub fn set_pos(&mut self, pos: i32) {
        let pos = pos.clamp(0, self.max_pos());
        let zero = MAX_DIM as i32;
        self.dim = (zero - pos).max(0) as u8;
        if self.light.is_some() {
            self.light = Some((pos - zero).max(0) as u8);
        }
    }

    /// Fareyle sürüklerken ışık 0 / karartma yok noktasına yakınsa oraya oturur.
    pub fn snap(&self, pos: i32) -> i32 {
        let zero = MAX_DIM as i32;
        if self.light.is_some() && (pos - zero).abs() <= 2 { zero } else { pos }
    }

    pub fn label(&self, turkish: bool) -> String {
        match (self.light, self.dim, turkish) {
            (_, d, true) if d > 0 => format!("Karartma %{d}"),
            (_, d, false) if d > 0 => format!("Dimmed {d}%"),
            (Some(l), _, true) => format!("Işık %{l}"),
            (Some(l), _, false) => format!("Light {l}%"),
            (None, _, true) => "Karartma yok".into(),
            (None, _, false) => "Not dimmed".into(),
        }
    }
}

/// Katmanın saydamlık değeri (0 görünmez, 255 tam siyah).
pub fn alpha(dim: u8) -> u8 {
    ((dim.min(MAX_DIM) as u32 * 255 + 50) / 100) as u8
}

/// Fare konumunu kaydırıcı konumuna çevirir.
pub fn pos_from_x(x: i32, left: i32, width: i32, max_pos: i32) -> i32 {
    let x = (x - left).clamp(0, width.max(1));
    (x * max_pos + width.max(1) / 2) / width.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_position_round_trips() {
        for light in [None, Some(0)] {
            let mut l = Level::new(light, 0);
            for p in 0..=l.max_pos() {
                l.set_pos(p);
                assert_eq!(l.pos(), p);
                assert!(l.dim == 0 || l.light.unwrap_or(0) == 0);
            }
        }
    }

    #[test]
    fn light_goes_down_first_then_overlay() {
        let mut l = Level::new(Some(5), 0);
        l.set_pos(l.pos() - 5);
        assert_eq!(l, Level { light: Some(0), dim: 0 });
        l.set_pos(l.pos() - 36);
        assert_eq!(l, Level { light: Some(0), dim: 36 });
    }

    #[test]
    fn silent_monitor_only_uses_overlay() {
        let mut l = Level::new(None, 36);
        l.set_pos(1000);
        assert_eq!(l, Level { light: None, dim: 0 });
        l.set_pos(-1000);
        assert_eq!(l, Level { light: None, dim: MAX_DIM });
    }

    #[test]
    fn real_light_cancels_saved_dimming() {
        assert_eq!(Level::new(Some(40), 36).dim, 0);
        assert_eq!(Level::new(Some(0), 36).dim, 36);
        assert_eq!(Level::new(None, 255).dim, MAX_DIM);
    }

    #[test]
    fn overlay_is_never_fully_black() {
        assert_eq!(alpha(0), 0);
        assert_eq!(alpha(36), 92);
        assert!(alpha(255) < 235);
    }

    #[test]
    fn dragging_snaps_to_zero_light() {
        let l = Level::new(Some(0), 0);
        assert_eq!([87, 88, 90, 92, 93].map(|p| l.snap(p)), [87, 90, 90, 90, 93]);
        assert_eq!(Level::new(None, 0).snap(89), 89);
    }

    #[test]
    fn labels() {
        let both = |l: Level| [l.label(true), l.label(false)];
        assert_eq!(both(Level::new(Some(40), 0)), ["Işık %40", "Light 40%"]);
        assert_eq!(both(Level::new(Some(0), 36)), ["Karartma %36", "Dimmed 36%"]);
        assert_eq!(both(Level::new(None, 0)), ["Karartma yok", "Not dimmed"]);
    }

    #[test]
    fn mouse_reaches_both_ends() {
        assert_eq!(pos_from_x(-50, 20, 300, 190), 0);
        assert_eq!(pos_from_x(20, 20, 300, 190), 0);
        assert_eq!(pos_from_x(320, 20, 300, 190), 190);
        assert_eq!(pos_from_x(9999, 20, 300, 190), 190);
    }
}
