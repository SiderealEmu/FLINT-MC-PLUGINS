//! The volcanoes the plugin knows. Each has an unseen marker in its crater when the land is made; once somebody has come
//! near, it is written down here and the marker goes.

use crate::config::Spare;
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Great,
    Lesser,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Great => "great",
            Kind::Lesser => "lesser",
        }
    }

    pub fn named(id: &str) -> Option<Kind> {
        [Kind::Great, Kind::Lesser].into_iter().find(|k| k.id() == id)
    }

    /// The structure it is built as.
    /// The folder of its pieces.
    pub fn pieces(self) -> &'static str {
        match self {
            Kind::Great => "great",
            Kind::Lesser => "lesser",
        }
    }

    // (As tools/caldera/gen.py draws them.)

    /// How wide the crater is, from its middle.
    pub fn crater(self) -> f64 {
        match self {
            Kind::Great => 19.0,
            Kind::Lesser => 14.0,
        }
    }

    /// From the lava up to the rim.
    pub fn pool(self) -> f64 {
        match self {
            Kind::Great => 15.0,
            Kind::Lesser => 9.0,
        }
    }

    /// How far its foot is from its middle.
    pub fn radius(self) -> f64 {
        match self {
            Kind::Great => 101.0,
            Kind::Lesser => 64.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mountain {
    pub id: u32,
    pub kind: Kind,
    pub dimension: String,
    /// The middle of the crater, just above its lava.
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// It does not erupt by itself before this game time.
    pub rests: u64,
}

const KEY: &str = "mountain/";

impl Mountain {
    fn key(&self) -> String {
        format!("{KEY}{}", self.id)
    }

    fn write(&self) -> String {
        format!("{} {} {} {} {} {}", self.kind.id(), self.dimension, self.x, self.y, self.z, self.rests)
    }

    fn read(id: u32, text: &str) -> Option<Mountain> {
        let w: Vec<&str> = text.split(' ').collect();
        let n = |i: usize| w.get(i)?.parse::<i32>().ok();
        Some(Mountain { id, kind: Kind::named(w.first()?)?, dimension: w.get(1)?.to_string(), x: n(2)?, y: n(3)?, z: n(4)?, rests: w.get(5)?.parse().ok()? })
    }

    pub fn save(&self) {
        if let Err(e) = storage::set(&self.key(), self.write()) {
            warn!("{} cannot be written down: {e}", self.name());
        }
    }

    /// How far a place is from its middle, not counting how high it is.
    pub fn away(&self, at: &Location) -> f64 {
        (at.x - self.x as f64 - 0.5).hypot(at.z - self.z as f64 - 0.5)
    }

    pub fn dimension(&self) -> Option<Dimension> {
        if self.dimension == "minecraft:overworld" { Some(Dimension::Overworld) } else { Dimension::named(&self.dimension) }
    }

    /// Every volcano has a name, always the same one.
    pub fn name(&self) -> String {
        const FIRST: [&str; 24] = ["Ash", "Kar", "Vul", "Om", "Tor", "Bra", "Eld", "Gor", "Ig", "Mal", "Pyr", "Sur", "Tham", "Ur", "Vor", "Zan", "Hek", "Kra", "Mor", "Nar", "Rau", "Sko", "Tav", "Yr"];
        const LAST: [&str; 20] = ["ka", "goth", "mar", "dun", "neth", "a", "oth", "rim", "vara", "kel", "una", "zar", "ador", "in", "mir", "akan", "hild", "ros", "eth", "ula"];
        let h = (self.x as u32).wrapping_mul(0x9e37_79b1) ^ (self.z as u32).wrapping_mul(0x85eb_ca77);
        let h = (h ^ h >> 15).wrapping_mul(0x27d4_eb2f);
        let h = h ^ h >> 13;
        format!("Mount {}{}", FIRST[h as usize % FIRST.len()], LAST[(h >> 8) as usize % LAST.len()])
    }
}

pub fn load() -> Vec<Mountain> {
    let mut all: Vec<Mountain> = storage::keys(KEY).iter().filter_map(|k| Mountain::read(k[KEY.len()..].parse().ok()?, &storage::get(k)?)).collect();
    all.sort_by_key(|m| m.id);
    all
}

/// Looks for markers of volcanoes in land that is in play, and writes them down.
pub fn look(known: &mut Vec<Mountain>, at: Location) {
    let Ok(found) = server::select("@e[type=minecraft:marker,tag=caldera.vent]", at, None) else { return };
    for e in found {
        let Some(data) = server::entity_data(e.id) else { continue };
        let kind = if data.contains("caldera.lesser") { Kind::Lesser } else { Kind::Great };
        let p = e.location.block();
        let dimension = p.dimension.id();
        server::remove_entity(e.id);
        if known.iter().any(|m| m.dimension == dimension && (m.x - p.x).abs() + (m.z - p.z).abs() < 24) {
            continue;
        }
        let id = known.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        let m = Mountain { id, kind, dimension, x: p.x, y: p.y, z: p.z, rests: 0 };
        m.save();
        known.push(m);
    }
}

const SPARE: &str = "spare/";

/// The places that operators have said are to stay whole.
pub fn spared() -> Vec<Spare> {
    storage::keys(SPARE).iter().filter_map(|k| crate::config::spared(&storage::get(k)?)).collect()
}

pub fn spare(s: &Spare) -> Result<(), String> {
    storage::set(&format!("{SPARE}{} {} {}", s.dimension, s.x, s.z), s)
}

/// Takes away those that a place is in, and says how many.
pub fn unspare(dimension: &str, x: i32, z: i32) -> usize {
    let mut n = 0;
    for k in storage::keys(SPARE) {
        if storage::get(&k).and_then(|t| crate::config::spared(&t)).is_some_and(|s| s.dimension == dimension && s.off(x, z) <= 0) {
            storage::delete(&k);
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mountain_is_read_as_it_was_written() {
        let m = Mountain { id: 3, kind: Kind::Lesser, dimension: "minecraft:overworld".into(), x: -120, y: 140, z: 33, rests: 72_000 };
        assert_eq!(Mountain::read(3, &m.write()), Some(m.clone()));
        assert_eq!((Mountain::read(3, "great minecraft:overworld 1 2"), Mountain::read(3, "")), (None, None));
        assert!(m.name().starts_with("Mount ") && m.name() == m.clone().name());
    }
}
