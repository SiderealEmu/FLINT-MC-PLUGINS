//! What people sell and buy besides the game's own offers: things of their own village.

use crate::rng::Rng;
use crate::towns::pick;
use flint_plugin::prelude::*;

/// Emeralds for so many of something.
type Sells = (u8, &'static str, u8);
/// So many of something for an emerald.
type Buys = (&'static str, u8);

/// In the order of `STYLES`.
#[rustfmt::skip]
const GOODS: [(&[Sells], &[Buys]); 18] = [
    (&[(1, "hay_block", 3), (2, "apple", 7), (3, "cake", 1), (1, "white_wool", 3), (4, "honey_bottle", 3)], &[("wheat_seeds", 32), ("bone_meal", 20)]),
    (&[(1, "oak_log", 16), (1, "birch_log", 16), (2, "charcoal", 16), (6, "iron_axe", 1), (1, "sweet_berries", 10)], &[("stick", 40), ("feather", 18)]),
    (&[(1, "pumpkin_pie", 4), (1, "pumpkin", 5), (2, "honeycomb", 5), (1, "jack_o_lantern", 4), (3, "honey_block", 1)], &[("sugar", 24), ("egg", 14)]),
    (&[(1, "cherry_log", 14), (2, "cherry_sapling", 3), (1, "pink_petals", 12), (1, "paper", 10), (2, "bamboo_block", 12), (3, "decorated_pot", 2)], &[("rabbit_hide", 9), ("bamboo", 40)]),
    (&[(1, "spruce_log", 16), (3, "goat_horn", 1), (2, "honey_bottle", 2), (1, "cooked_salmon", 6), (5, "shield", 1)], &[("leather", 6), ("bone", 20)]),
    (&[(1, "packed_ice", 6), (3, "blue_ice", 2), (2, "powder_snow_bucket", 1), (1, "snow_block", 16), (4, "leather_boots", 1)], &[("coal", 14), ("wheat", 18)]),
    (&[(1, "terracotta", 12), (2, "cactus_flower", 3), (4, "orange_carpet", 12), (3, "gold_nugget", 18), (2, "glowstone_dust", 5), (3, "suspicious_stew", 1)], &[("glass_bottle", 9), ("dried_kelp", 24)]),
    (&[(1, "acacia_log", 16), (1, "red_terracotta", 12), (2, "orange_dye", 10), (2, "melon", 6), (4, "armadillo_scute", 2)], &[("rotten_flesh", 32), ("clay_ball", 14)]),
    (&[(4, "gold_ingot", 2), (1, "rail", 10), (6, "powered_rail", 5), (2, "tnt", 1), (3, "lead", 2), (2, "raw_copper", 12)], &[("raw_gold", 3), ("bread", 7)]),
    (&[(1, "jungle_log", 16), (1, "cocoa_beans", 10), (2, "melon_slice", 20), (1, "bamboo", 24), (5, "parrot_spawn_egg", 1), (2, "vine", 10)], &[("feather", 18), ("copper_ingot", 6)]),
    (&[(1, "mud", 16), (1, "mangrove_log", 14), (2, "slime_ball", 4), (4, "ochre_froglight", 1), (1, "lily_pad", 5), (3, "firefly_bush", 2)], &[("string", 16), ("brown_mushroom", 12)]),
    (&[(1, "candle", 5), (1, "dark_oak_log", 16), (3, "soul_lantern", 4), (2, "red_mushroom", 8), (4, "book", 4)], &[("spider_eye", 7), ("rotten_flesh", 32)]),
    (&[(1, "pale_oak_log", 14), (1, "pale_moss_block", 10), (3, "resin_brick", 14), (2, "open_eyeblossom", 3), (2, "torch", 40)], &[("resin_clump", 10), ("glow_ink_sac", 3)]),
    (&[(1, "mushroom_stew", 2), (1, "red_mushroom_block", 8), (1, "brown_mushroom_block", 8), (3, "mycelium", 5), (2, "shroomlight", 2)], &[("bowl", 20), ("bone_meal", 20)]),
    (&[(1, "cooked_cod", 7), (2, "nautilus_shell", 1), (1, "sand", 20), (3, "sea_pickle", 8), (4, "spyglass", 1), (2, "lead", 1)], &[("string", 16), ("ink_sac", 8)]),
    (&[(1, "dried_kelp_block", 4), (2, "oak_boat", 1), (3, "sea_lantern", 2), (3, "tube_coral_block", 4), (2, "scaffolding", 12), (1, "cooked_salmon", 6)], &[("oak_planks", 40), ("wheat", 18)]),
    (&[(1, "stone_bricks", 20), (3, "goat_horn", 1), (1, "mutton", 7), (2, "gray_wool", 6), (2, "calcite", 14)], &[("wheat", 18), ("oak_log", 12)]),
    (&[(1, "deepslate_bricks", 20), (1, "coal", 12), (2, "redstone", 10), (3, "amethyst_shard", 6), (1, "glow_berries", 10), (4, "raw_iron", 9)], &[("oak_sapling", 6), ("poppy", 12)]),
];

/// Two or three offers for somebody from that kind of village.
pub fn offers(style: usize, rng: &mut Rng) -> Vec<TradeOffer> {
    let item = |id: &str, n: u8| ItemStack::new(&format!("minecraft:{id}"), n);
    let (sells, buys) = GOODS[style];
    let first = rng.below(sells.len());
    let second = (first + 1 + rng.below(sells.len() - 1)) % sells.len();
    let sell = |k: usize| TradeOffer::new(item("emerald", sells[k].0), item(sells[k].1, sells[k].2)).times(8).experience().villager(2, 0.05);
    let mut out = vec![sell(first)];
    if rng.chance(0.5) {
        out.push(sell(second));
    }
    let (what, n) = pick(buys, rng);
    out.push(TradeOffer::new(item(what, n), item("emerald", 1)).times(12).experience().villager(2, 0.05));
    out
}

/// Every item named here, for the checks.
pub fn all() -> impl Iterator<Item = &'static str> {
    GOODS.iter().flat_map(|(s, b)| s.iter().map(|x| x.1).chain(b.iter().map(|x| x.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::STYLES;

    #[test]
    fn everybody_has_something() {
        let mut rng = Rng::new(5);
        for i in 0..STYLES.len() {
            for _ in 0..30 {
                let o = offers(i, &mut rng);
                assert!((2..=3).contains(&o.len()));
                assert!(o.len() < 3 || o[0].gives.id != o[1].gives.id);
            }
        }
    }
}
