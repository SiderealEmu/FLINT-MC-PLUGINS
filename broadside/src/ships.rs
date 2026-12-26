//! The six kinds of ship, and how they are built. The drawings come from `tools/broadside/ships.py`.

use crate::folk::Side;
use flint_plugin::{StructureBlock, block_property};
use std::collections::HashSet;

/// What somebody of the crew is there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Helm,
    Captain,
    /// Serves the cannons.
    Gunner,
    /// Has a gun of their own.
    Shot,
    /// Mends, and fights whoever comes aboard.
    Hand,
}

pub struct Class {
    pub id: &'static str,
    /// `a navy cutter`
    pub called: &'static str,
    pub side: Side,
    /// She fights only to get away.
    pub shy: bool,
    drawing: &'static str,
    pub captain: &'static str,
    pub crew: &'static [&'static str],
    pub names: &'static [&'static str],
    /// How often she turns up, next to the others of her side.
    pub often: usize,
    /// How well her crew shoots, 0 to 1.
    pub skill: f64,
    /// How hard they put their backs into it: the throttle in a chase.
    pub haste: f64,
    /// What is in her chests: 0 little, 3 a treasure.
    pub riches: usize,
}

macro_rules! drawing {
    ($name:literal) => {
        include_str!(concat!("../assets/ships/", $name, ".txt"))
    };
}

const NAVY: &[&str] = &["Steadfast", "Vigilant", "Plain Dealing", "Mind the Gap", "Unamused", "Second Opinion", "Fair Warning", "Prudence", "Good Behaviour", "Punctual", "Resolute", "Sensible Shoes"];
const TRADE: &[&str] = &["Second Breakfast", "Honest Margaret", "Fair Exchange", "Butter Side Up", "Merry Penny", "Slightly Used", "No Refunds", "Aunt Agatha", "Fresh Fish Friday", "Early Riser"];
const PALE: &[&str] = &["Long Regret", "Widow's Tooth", "Last Supper", "Cold Comfort", "Idle Hands", "No Survivors", "Hollow Laugh", "Unpaid Debt", "Rattling Good Time", "Bad Manners", "Marrow", "Late Again"];

pub static CLASSES: [Class; 6] = [
    Class { id: "cutter", called: "a navy cutter", side: Side::Good, shy: false, drawing: drawing!("cutter"), captain: "captain", crew: &["marine", "tar1", "tar2"], names: NAVY, often: 4, skill: 0.55, haste: 1.0, riches: 1 },
    Class { id: "trader", called: "a trader", side: Side::Good, shy: true, drawing: drawing!("trader"), captain: "merchant", crew: &["tar1", "tar2", "tar3"], names: TRADE, often: 4, skill: 0.2, haste: 0.9, riches: 2 },
    Class { id: "brig", called: "a navy brig", side: Side::Good, shy: false, drawing: drawing!("brig"), captain: "captain", crew: &["marine", "tar1", "marine", "tar3"], names: NAVY, often: 2, skill: 0.7, haste: 1.0, riches: 2 },
    Class { id: "raider", called: "a raider of the Pale Fleet", side: Side::Bad, shy: false, drawing: drawing!("raider"), captain: "bonecapt", crew: &["bones1", "bones2"], names: PALE, often: 5, skill: 0.25, haste: 1.0, riches: 1 },
    Class { id: "reaver", called: "a reaver of the Pale Fleet", side: Side::Bad, shy: false, drawing: drawing!("reaver"), captain: "bonecapt", crew: &["bones1", "bones2"], names: PALE, often: 3, skill: 0.5, haste: 0.95, riches: 2 },
    Class { id: "dread", called: "the flagship of the Pale Fleet", side: Side::Bad, shy: false, drawing: drawing!("dread"), captain: "admiral", crew: &["bones1", "bones2"], names: &["Pale Lady"], often: 1, skill: 0.75, haste: 0.9, riches: 3 },
];

pub fn class(id: &str) -> Option<&'static Class> {
    CLASSES.iter().find(|c| c.id == id)
}

/// A gun aboard, by its place, with north ahead.
#[derive(Clone, Debug, PartialEq)]
pub struct Gun {
    pub cell: [i32; 3],
    /// Where its muzzle points (x, z).
    pub out: [f64; 2],
    /// A cannon, which turns little; else a swivel gun.
    pub whole: bool,
    /// Where whoever fires it stands: the middle of the block behind it.
    pub stand: [f64; 3],
}

pub struct Plan {
    /// How high the sea stands over the middle of her lowest layer.
    pub floats: f64,
    pub blocks: Vec<StructureBlock>,
    pub spots: Vec<(Role, [i32; 3])>,
    pub guns: Vec<Gun>,
    /// Her chests and barrels.
    pub stores: Vec<[i32; 3]>,
    /// The lowest and the highest place, for who is aboard.
    pub lo: [i32; 3],
    pub hi: [i32; 3],
}

impl Class {
    /// Reads the drawing. `guns`: Powderkeg runs; else its blocks are left out.
    pub fn plan(&self, guns: bool) -> Result<Plan, String> {
        let bad = |line: &str| format!("the drawing of {} is wrong: {line}", self.id);
        let mut p = Plan { floats: 0.0, blocks: Vec::new(), spots: Vec::new(), guns: Vec::new(), stores: Vec::new(), lo: [i32::MAX; 3], hi: [i32::MIN; 3] };
        let mut palette = Vec::new();
        for line in self.drawing.lines() {
            let (first, rest) = line.split_once(' ').ok_or_else(|| bad(line))?;
            let n: Vec<i32> = line.split(' ').filter_map(|w| w.parse().ok()).collect();
            match (first, &n[..]) {
                ("floats", _) => p.floats = rest.parse().map_err(|_| bad(line))?,
                ("=", _) => palette.push(rest),
                ("@", &[x, y, z]) => {
                    let role = match rest.split(' ').next() {
                        Some("helm") => Role::Helm,
                        Some("captain") => Role::Captain,
                        Some("gunner") => Role::Gunner,
                        Some("shot") => Role::Shot,
                        Some("hand") => Role::Hand,
                        _ => return Err(bad(line)),
                    };
                    p.spots.push((role, [x, y, z]));
                }
                (_, &[x, y, z, i]) => {
                    let block = *palette.get(i as usize).ok_or_else(|| bad(line))?;
                    if block.starts_with("powderkeg:") {
                        if !guns {
                            continue;
                        }
                        // The muzzle is on the side the block does not face.
                        let out = match block_property(block, "facing") {
                            Some("north") => [0.0, 1.0],
                            Some("south") => [0.0, -1.0],
                            Some("west") => [1.0, 0.0],
                            Some("east") => [-1.0, 0.0],
                            _ => return Err(bad(line)),
                        };
                        let stand = [x as f64 - out[0], y as f64, z as f64 - out[1]];
                        p.guns.push(Gun { cell: [x, y, z], out, whole: block.starts_with("powderkeg:cannon"), stand });
                    }
                    if block.starts_with("minecraft:chest") || block.starts_with("minecraft:barrel") {
                        p.stores.push([x, y, z]);
                    }
                    for (i, v) in [x, y, z].into_iter().enumerate() {
                        p.lo[i] = p.lo[i].min(v);
                        p.hi[i] = p.hi[i].max(v);
                    }
                    p.blocks.push(StructureBlock { x, y, z, block: block.to_string() });
                }
                _ => return Err(bad(line)),
            }
        }
        // A swivel gun is on the rail, and whoever fires it on the deck below.
        let at: HashSet<[i32; 3]> = p.blocks.iter().map(|b| [b.x, b.y, b.z]).collect();
        for g in &mut p.guns {
            while g.stand[1] > 0.0 && !at.contains(&[g.stand[0] as i32, g.stand[1] as i32 - 1, g.stand[2] as i32]) {
                g.stand[1] -= 1.0;
            }
        }
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn everybody_has_a_place_to_stand() {
        for c in &CLASSES {
            let p = c.plan(true).unwrap();
            let at: HashMap<[i32; 3], &str> = p.blocks.iter().map(|b| ([b.x, b.y, b.z], b.block.as_str())).collect();
            assert_eq!(at.len(), p.blocks.len(), "{}: two blocks in one place", c.id);
            assert!((1.0..2.2).contains(&p.floats), "{}", c.id);
            for r in [Role::Helm, Role::Captain] {
                assert_eq!(p.spots.iter().filter(|s| s.0 == r).count(), 1, "{} {r:?}", c.id);
            }
            assert!(!p.guns.is_empty() && !p.stores.is_empty() && p.spots.iter().any(|s| s.0 == Role::Gunner), "{}", c.id);
            let stands = |[x, y, z]: [i32; 3]| !at.contains_key(&[x, y, z]) && !at.contains_key(&[x, y + 1, z]) && at.contains_key(&[x, y - 1, z]);
            for (r, s) in &p.spots {
                assert!(stands(*s), "{} {r:?} {s:?}", c.id);
            }
            for g in &p.guns {
                assert!(stands(g.stand.map(|v| v as i32)), "{} gun {:?}", c.id, g.cell);
            }
            // Without Powderkeg nothing of it is left.
            assert!(c.plan(false).unwrap().blocks.iter().all(|b| !b.block.contains("powderkeg")));
        }
    }

    #[test]
    fn guns_point_away_from_the_ship() {
        let p = class("brig").unwrap().plan(true).unwrap();
        for g in p.guns.iter().filter(|g| g.whole) {
            assert!(g.out[0] * g.cell[0] as f64 > 0.0, "{:?}", g);
        }
    }

    #[test]
    fn crews_are_of_her_side() {
        for c in &CLASSES {
            for k in c.crew.iter().chain([&c.captain]) {
                assert_eq!(crate::folk::kind(k).unwrap().side, c.side, "{} {k}", c.id);
            }
            assert!(!c.names.is_empty() && c.names.iter().all(|n| n.len() <= 24));
        }
    }
}
