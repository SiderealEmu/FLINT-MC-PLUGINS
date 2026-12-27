//! Create's power aboard: what the ship's shafts gave her screws in the harbour, and the
//! fuel that keeps them turning at sea. The words are those of `plugins/create/src/guest.rs`.

use crate::hull::Cell;
use crate::sea::SCREW_IMPACT;

/// Fuel each blaze burner is given to begin with when the crew stokes it from the stores.
pub const LOW_FUEL: f64 = 400.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Network {
    /// Stress units it can give the screws.
    pub free: f64,
    /// How many of those it makes come from what only turns in the harbour.
    pub harbour: f64,
    /// Blaze burners heat it.
    pub fuelled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Power {
    /// Each driven screw, its RPM and its network.
    pub screws: Vec<(Cell, f64, usize)>,
    pub networks: Vec<Network>,
    pub burners: usize,
    /// Ticks of fuel in all the burners together. Below 0: it never ends.
    pub fuel: f64,
    /// Some of it was used, or added, since she cast off.
    pub touched: bool,
}

impl Power {
    /// Reads `<parts> <networks> <fuel>`, with places in the world counted from `middle`.
    pub fn read(text: &str, burners: usize, middle: Cell) -> Option<Power> {
        let w: Vec<&str> = text.split(' ').collect();
        let [parts, networks, fuel] = w[..] else { return None };
        let rows = |s: &str| -> Vec<Vec<f64>> { s.split(';').map(|r| r.split(',').filter_map(|v| v.parse().ok()).collect()).collect() };
        let networks: Vec<Network> =
            rows(networks).iter().filter(|r| r.len() == 3).map(|r| Network { free: r[0], harbour: r[1], fuelled: r[2] != 0.0 }).collect();
        let screws = rows(parts)
            .iter()
            .filter(|r| r.len() == 5 && (r[4] as usize) < networks.len())
            .map(|r| ([r[0] as i32 - middle[0], r[1] as i32 - middle[1], r[2] as i32 - middle[2]], r[3], r[4] as usize))
            .collect();
        Some(Power { screws, networks, burners, fuel: fuel.parse().ok()?, touched: false })
    }

    pub fn write(&self) -> String {
        let list = |v: Vec<String>| if v.is_empty() { "-".to_string() } else { v.join(";") };
        format!(
            "{} {} {} {} {}",
            list(self.screws.iter().map(|(c, rpm, n)| format!("{},{},{},{rpm},{n}", c[0], c[1], c[2])).collect()),
            list(self.networks.iter().map(|n| format!("{},{},{}", n.free, n.harbour, n.fuelled as u8)).collect()),
            self.fuel.round(),
            self.burners,
            self.touched as u8
        )
    }

    pub fn saved(text: &str) -> Option<Power> {
        let mut w = text.rsplitn(3, ' ');
        let (touched, burners) = (w.next()? == "1", w.next()?.parse().ok()?);
        Some(Power { touched, ..Power::read(w.next()?, burners, [0; 3])? })
    }

    /// Whether a network has what it runs on.
    fn runs(&self, n: &Network) -> bool {
        n.free > n.harbour && (!n.fuelled || self.fuel != 0.0)
    }

    /// The share of their full speed a network gives its screws.
    fn share(&self, i: usize) -> f64 {
        let n = &self.networks[i];
        if !self.runs(n) {
            return 0.0;
        }
        let load: f64 = self.screws.iter().filter(|s| s.2 == i).map(|s| s.1.abs() * SCREW_IMPACT).sum();
        ((n.free - n.harbour) / load.max(1.0)).min(1.0)
    }

    /// The RPM of a screw at full throttle.
    pub fn rpm(&self, at: &Cell) -> f64 {
        self.screws.iter().find(|s| s.0 == *at).map_or(0.0, |(_, rpm, n)| rpm * self.share(*n))
    }

    pub fn turns(&self) -> bool {
        self.screws.iter().any(|(_, rpm, n)| *rpm != 0.0 && self.share(*n) > 0.0)
    }

    /// Whether some screw gets less than its shaft would give it.
    pub fn strained(&self) -> bool {
        (0..self.networks.len()).any(|i| (0.001..0.98).contains(&self.share(i)))
    }

    pub fn needs_fuel(&self) -> bool {
        self.fuel >= 0.0 && self.burners > 0 && self.networks.iter().any(|n| n.fuelled)
    }

    pub fn burn(&mut self, share: f64) {
        if self.needs_fuel() && share > 0.0 {
            self.fuel = (self.fuel - share * self.burners as f64).max(0.0);
            self.touched = true;
        }
    }

    pub fn stoke(&mut self, ticks: f64) {
        self.fuel += ticks;
        self.touched = true;
    }

    /// What each burner has left, for Create. -1: as it was.
    pub fn left(&self) -> i32 {
        if self.touched && self.burners > 0 { (self.fuel / self.burners as f64).round() as i32 } else { -1 }
    }
}

/// How long an item burns, in ticks of a blaze burner.
pub fn fuel(item: &str) -> Option<f64> {
    Some(match item {
        "minecraft:coal" | "minecraft:charcoal" => 1600.0,
        "minecraft:coal_block" => 16000.0,
        "minecraft:blaze_rod" => 2400.0,
        "minecraft:dried_kelp_block" => 4000.0,
        "create:blaze_cake" => 3200.0,
        i if i.ends_with("_planks") || i.ends_with("_log") => 300.0,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_create_says_is_read_and_kept() {
        let p = Power::read("10,60,-5,64,0;12,60,-5,-64,0;8,60,-5,32,1 2048,0,1;300,256,0 5000", 2, [10, 60, -8]).unwrap();
        assert_eq!(p.screws[1], ([2, 0, 3], -64.0, 0));
        assert_eq!(Power::saved(&p.write()), Some(p.clone()));
        // Two screws at 64 RPM take 1024 of 2048. The other network's wheel stays ashore.
        assert_eq!((p.rpm(&[0, 0, 3]), p.rpm(&[-2, 0, 3])), (64.0, 32.0 * 44.0 / 256.0));
        assert_eq!(p.rpm(&[9, 9, 9]), 0.0);
        let none = Power::read("- - 0", 0, [0; 3]).unwrap();
        assert!(!none.turns() && !none.needs_fuel());
        assert_eq!(Power::saved(&none.write()), Some(none));
    }

    #[test]
    fn burners_go_out() {
        let mut p = Power { screws: vec![([0; 3], 64.0, 0)], networks: vec![Network { free: 9000.0, harbour: 0.0, fuelled: true }], burners: 2, fuel: 100.0, touched: false };
        assert_eq!(p.left(), -1);
        for _ in 0..40 {
            p.burn(1.0);
        }
        assert_eq!((p.fuel, p.left(), p.turns()), (20.0, 10, true));
        for _ in 0..10 {
            p.burn(1.0);
        }
        assert!(!p.turns() && p.rpm(&[0; 3]) == 0.0);
        p.stoke(1600.0);
        assert_eq!((p.turns(), p.left()), (true, 800));
        p.fuel = -1.0;
        p.burn(1.0);
        assert_eq!(p.fuel, -1.0);
    }
}
