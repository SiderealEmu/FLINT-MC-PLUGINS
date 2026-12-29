//! The signs under a food's name: how much hunger it fills, and in gold how much saturation it gives.

use flint_plugin::CustomIcon;

const ICONS: [(&str, &[u8]); 4] = [
    ("hunger", include_bytes!("../assets/hunger.png")),
    ("hunger_half", include_bytes!("../assets/hunger_half.png")),
    ("saturation", include_bytes!("../assets/saturation.png")),
    ("saturation_half", include_bytes!("../assets/saturation_half.png")),
];

pub fn icons() -> impl Iterator<Item = CustomIcon> {
    ICONS.iter().map(|(name, png)| CustomIcon::new(name, png))
}

/// The text that shows each sign.
pub struct Signs {
    hunger: [String; 2],
    saturation: [String; 2],
}

impl Signs {
    pub fn load() -> Signs {
        let of = |n: usize| flint_plugin::icon(&format!("relish:{}", ICONS[n].0));
        Signs { hunger: [of(0), of(1)], saturation: [of(2), of(3)] }
    }

    pub fn lines(&self, nutrition: u8, saturation: f32) -> Vec<String> {
        // (A little saturation is still some.)
        let saturation = if saturation > 0.0 { (saturation.round() as u32).max(1) } else { 0 };
        [row(&self.hunger, nutrition as u32), row(&self.saturation, saturation)].into_iter().flatten().collect()
    }
}

/// So many halves as signs; more than ten signs as a number.
fn row([whole, half]: &[String; 2], halves: u32) -> Option<String> {
    match halves {
        0 => None,
        1..=20 => Some(format!("§f{}{}", whole.repeat(halves as usize / 2), if halves % 2 == 1 { half } else { "" })),
        _ => Some(format!("§f{whole} §7x {}", halves as f32 / 2.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_each() {
        let s = Signs { hunger: ["H".into(), "h".into()], saturation: ["S".into(), "s".into()] };
        assert_eq!(s.lines(5, 6.0), ["§fHHh", "§fSSS"]);
        assert_eq!(s.lines(1, 0.2), ["§fh", "§fs"]);
        assert_eq!(s.lines(30, 0.0), ["§fH §7x 15"]);
    }
}
