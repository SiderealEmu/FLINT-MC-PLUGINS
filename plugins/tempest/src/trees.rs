//! Leaves that fly off the trees near players in a real wind. The trees themselves stay as they are, and
//! nothing is put into them: that the blocks shake is for a plugin that draws them (it hears `tempest:wind`).

use crate::feel::{Season, particle};
use crate::id_of;
use crate::looks::LEAVES;
use crate::storms::{Climate, Dice, Sky, climate};
use flint_plugin::prelude::*;

/// Every so many ticks some fly.
pub const BEAT: u64 = 4;
/// How far from a player they come from.
const REACH: f64 = 34.0;
/// Columns looked at for each group of players in one beat.
const LOOKS: usize = 8;
/// A wind weaker than this takes none.
const LEAST: f64 = 0.3;

/// Which of the looks a leaf block has.
pub fn look(block: &str, biome: &str, season: &Season) -> Option<usize> {
    let n = id_of(block);
    let name = n.rsplit_once(':').map_or(n, |(_, n)| n);
    if !name.ends_with("leaves") {
        return None;
    }
    let of = |id: &str| LEAVES.iter().position(|(n, _)| *n == id).expect("one of them");
    let tinted = ["oak_leaves", "jungle_leaves", "acacia_leaves", "dark_oak_leaves", "mangrove_leaves"].contains(&name);
    if tinted && let Some((_, colour)) = season.foliage.iter().find(|(b, _)| b == biome) {
        return LEAVES.iter().enumerate().take(7).min_by_key(|(_, (_, c))| apart(*c, *colour)).map(|(n, _)| n);
    }
    Some(match name {
        "cherry_leaves" => of("pink"),
        "birch_leaves" | "pale_oak_leaves" => of("pale"),
        "spruce_leaves" => of("deep"),
        "azalea_leaves" | "flowering_azalea_leaves" => of("green"),
        _ if biome == "minecraft:swamp" => of("olive"),
        _ => match climate(biome) {
            Climate::Dry => of("dry"),
            Climate::Wet => of("lush"),
            Climate::Cold => of("deep"),
            _ => of("green"),
        },
    })
}

fn apart(a: u32, b: u32) -> i32 {
    [16, 8, 0].iter().map(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).pow(2)).sum()
}

/// Some leaves come loose near each group of players.
pub fn beat(groups: &[(Location, f64)], season: &Season, sky: &Sky, dice: &mut Dice) {
    for (g, r) in groups {
        let wind = sky.wind_at(g.x, g.z);
        let strong = wind.strength();
        if strong < LEAST {
            continue;
        }
        let (wx, wz) = wind.way();
        let reach = REACH + r;
        for _ in 0..LOOKS {
            if dice.part() > strong {
                continue;
            }
            let (x, z) = ((g.x + dice.either() * reach).floor() as i32, (g.z + dice.either() * reach).floor() as i32);
            let Some(y) = server::highest_block(g.dimension, x, z) else { continue };
            let top = BlockPos::in_dimension(g.dimension, x, y, z);
            let block = server::block(top);
            if !id_of(&block).ends_with("leaves") {
                continue;
            }
            let Some(look) = look(&block, &server::biome(top), season) else { continue };
            let at = top.center();
            particle("leaf", LEAVES[look].1, dice.between((0.8, 1.4)), at.offset(wx * 0.7, 0.6, wz * 0.7), Vec3::new(wx + dice.either() * 0.3, dice.either() * 0.2, wz + dice.either() * 0.3), (0.1 + 0.5 * strong) as f32, None);
            if dice.part() < 0.03 {
                let _ = server::play_sound("tempest:rustle", at, 0.5 * strong as f32 + 0.2, dice.between((0.85, 1.2)) as f32, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_have_the_colour_of_their_land_and_season() {
        let none = Season::default();
        let name = |b: &str, biome: &str, s: &Season| look(b, biome, s).map(|n| LEAVES[n].0);
        assert_eq!(name("minecraft:oak_leaves[distance=1]", "minecraft:plains", &none), Some("green"));
        assert_eq!(name("minecraft:jungle_leaves", "minecraft:jungle", &none), Some("lush"));
        assert_eq!(name("minecraft:oak_leaves", "minecraft:swamp", &none), Some("olive"));
        assert_eq!(name("minecraft:cherry_leaves", "minecraft:cherry_grove", &none), Some("pink"));
        assert_eq!(name("minecraft:oak_log", "minecraft:plains", &none), None);
        let autumn = Season { foliage: vec![("minecraft:plains".into(), 0xc8702a)], ..Season::default() };
        assert!(matches!(name("minecraft:oak_leaves", "minecraft:plains", &autumn), Some("gold" | "rust")));
        assert_eq!(name("minecraft:spruce_leaves", "minecraft:plains", &autumn), Some("deep"));
    }
}
