//! What lies in the chests of a ship that was taken, and what floats up from one that sank.

use crate::folk::Side;
use crate::rng::Rng;
use flint_plugin::prelude::*;

/// One line: the item, at least, at most, and how often next to the others.
type Line = (&'static str, u8, u8, usize);

const PLAIN: &[Line] = &[
    ("powderkeg:round_shot", 4, 12, 5),
    ("powderkeg:grape_shot", 3, 8, 4),
    ("powderkeg:paper_cartridge", 6, 18, 5),
    ("powderkeg:scatter_cartridge", 4, 12, 3),
    ("powderkeg:grenade", 1, 4, 2),
    ("powderkeg:powder_keg", 1, 2, 2),
    ("minecraft:gunpowder", 4, 14, 4),
    ("minecraft:iron_ingot", 3, 9, 4),
    ("minecraft:string", 4, 12, 2),
    ("minecraft:oak_planks", 12, 32, 3),
    ("tidewright:canvas", 6, 16, 3),
    ("minecraft:bread", 3, 9, 3),
    ("minecraft:cooked_cod", 3, 9, 3),
    ("minecraft:gold_nugget", 6, 20, 3),
    ("minecraft:lantern", 1, 3, 1),
    ("minecraft:compass", 1, 1, 1),
    ("minecraft:paper", 3, 9, 1),
];

const FINE: &[Line] = &[
    ("minecraft:gold_ingot", 3, 10, 5),
    ("minecraft:emerald", 3, 10, 5),
    ("minecraft:diamond", 1, 3, 3),
    ("powderkeg:pistol", 1, 1, 2),
    ("powderkeg:musket", 1, 1, 2),
    ("powderkeg:blunderbuss", 1, 1, 1),
    ("powderkeg:cannon", 1, 1, 1),
    ("powderkeg:shell", 3, 8, 2),
    ("minecraft:experience_bottle", 3, 8, 3),
    ("minecraft:golden_apple", 1, 2, 2),
    ("minecraft:spyglass", 1, 1, 1),
    ("minecraft:name_tag", 1, 1, 1),
];

const TREASURE: &[Line] = &[
    ("powderkeg:kings_reply", 1, 1, 1),
    ("powderkeg:last_word", 1, 1, 1),
    ("powderkeg:grand_quack", 1, 1, 1),
    ("powderkeg:far_thunder", 1, 1, 1),
    ("minecraft:diamond", 4, 9, 2),
    ("minecraft:gold_block", 1, 3, 2),
    ("minecraft:enchanted_golden_apple", 1, 1, 1),
    ("minecraft:heart_of_the_sea", 1, 1, 1),
];

/// The famous guns a captain may give away for an ensign.
pub const FAMOUS: [&str; 4] = ["powderkeg:kings_reply", "powderkeg:last_word", "powderkeg:grand_quack", "powderkeg:doorknocker"];

fn draw(rng: &mut Rng, from: &[Line], has: &dyn Fn(&str) -> bool) -> Option<ItemStack> {
    let lines: Vec<&Line> = from.iter().filter(|l| l.3 > 0 && has(l.0.split(':').next().unwrap_or(""))).collect();
    let mut n = rng.below(lines.iter().map(|l| l.3).sum());
    let l = lines.into_iter().find(|l| {
        let here = n < l.3;
        n = n.saturating_sub(l.3);
        here
    })?;
    Some(ItemStack::new(l.0, rng.between(l.1, l.2)))
}

/// What is in one of her chests. `riches` as in `Class`, `first`: the one the good things are in. `has` says whether a
/// plugin runs.
pub fn chest(rng: &mut Rng, side: Side, riches: usize, first: bool, has: &dyn Fn(&str) -> bool) -> Vec<ItemStack> {
    let mut all: Vec<ItemStack> = (0..rng.between(3, 6)).filter_map(|_| draw(rng, PLAIN, has)).collect();
    if first {
        all.extend((0..riches + 1).filter_map(|_| draw(rng, FINE, has)));
        if riches >= 3 {
            all.extend((0..2).filter_map(|_| draw(rng, TREASURE, has)));
        }
    }
    if side == Side::Bad && rng.chance(0.4) {
        all.push(ItemStack::new("minecraft:bone", rng.between(2, 9)));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chests_hold_something_and_nothing_of_who_is_not_there() {
        let mut rng = Rng::new(3);
        for _ in 0..200 {
            let c = chest(&mut rng, Side::Bad, 3, true, &|p| p != "powderkeg");
            assert!(c.len() >= 8 && c.iter().all(|i| !i.id.starts_with("powderkeg") && i.count > 0), "{c:?}");
        }
        let own: String = ["../powderkeg/src/arms.rs", "../powderkeg/src/ordnance.rs", "../tidewright/src/content.rs"].map(|f| std::fs::read_to_string(f).unwrap()).concat();
        for l in PLAIN.iter().chain(FINE).chain(TREASURE).filter(|l| !l.0.starts_with("minecraft:")) {
            let name = l.0.split(':').nth(1).unwrap();
            assert!(own.contains(&format!("\"{name}\"")) || name == "powder_keg", "{}", l.0);
        }
    }
}
