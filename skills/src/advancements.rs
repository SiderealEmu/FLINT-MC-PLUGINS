//! What the levels of the skills earn on the advancements screen.

use crate::config::Config;
use crate::data::{Ability, Skill};
use crate::store::Profile;
use feats::Feat;
use flint_plugin::prelude::*;

/// All levels together, on the 1 to 100 scale, and the feat for it.
const TOTALS: [(f32, &str); 3] = [(100.0, "total_100"), (500.0, "total_500"), (1000.0, "total_1000")];

pub fn all() -> Vec<Feat> {
    let every = || Skill::ALL.map(Skill::name);
    let mut v = vec![
        Feat::tab("minecraft:iron_pickaxe", "Skills", "Whatever you do, you get better at it"),
        Feat::new("first", "root", "minecraft:wooden_pickaxe", "Beginner's Luck", "Reach the first level of any skill"),
        Feat::new("ten", "first", "minecraft:stone_pickaxe", "Getting the Hang of It", "Reach a tenth of the way to mastery in a skill"),
        Feat::new("half", "ten", "minecraft:iron_pickaxe", "Old Hand", "Reach half of the way to mastery in a skill"),
        Feat::new("total_100", "first", "minecraft:copper_ingot", "Handy to Have Around", "Have as many levels in all skills together as one mastery takes"),
        Feat::new("total_500", "total_100", "minecraft:gold_ingot", "Pillar of the Village", "Have as many levels in all skills together as five masteries take").goal(),
        Feat::new("total_1000", "total_500", "minecraft:netherite_ingot", "Living Legend", "Have as many levels in all skills together as ten masteries take").challenge(),
        Feat::new("everything", "first", "minecraft:crafting_table", "Jack of All Trades", "Reach the first level of every skill").goal().steps(every()),
        Feat::new("ability", "root", "minecraft:beacon", "Now Watch This", "Use one of the abilities"),
        Feat::new("abilities", "ability", "minecraft:nether_star", "Full of Tricks", "Use all eight abilities").goal().steps(Ability::ALL.map(Ability::name)),
        Feat::new("party", "root", "minecraft:cake", "Better Together", "Be in a party with somebody"),
    ];
    for s in Skill::ALL {
        v.push(Feat::new(&format!("master/{}", s.key()), "half", s.icon(), &format!("Master of {}", s.name()), &format!("Reach mastery in {}: level 100, or 1000 on the long scale", s.name())).goal());
    }
    v.push(Feat::new("masters", "half", "minecraft:dragon_egg", "Nothing Left to Learn", "Master every skill").challenge().steps(every()));
    v
}

/// Gives a player what their levels are worth: when one rises, and when they join, for levels
/// from before there were advancements.
pub fn levels(p: &Player, cfg: &Config, prof: &Profile) {
    let give = |id: &str| feats::give(p, &format!("skills:{id}"));
    let mut total = 0.0;
    for s in Skill::ALL {
        let level = prof.levels[s.i()];
        let eff = cfg.eff(level);
        total += eff;
        if level == 0 {
            continue;
        }
        give("first");
        feats::step(p, "skills:everything", s.name());
        if eff >= 10.0 {
            give("ten");
        }
        if eff >= 50.0 {
            give("half");
        }
        if eff >= 100.0 {
            give(&format!("master/{}", s.key()));
            feats::step(p, "skills:masters", s.name());
        }
    }
    for (_, id) in TOTALS.iter().filter(|(n, _)| total >= *n) {
        give(id);
    }
}

pub fn used(p: &Player, a: Ability) {
    feats::give(p, "skills:ability");
    feats::step(p, "skills:abilities", a.name());
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        let all = super::all();
        assert_eq!(feats::problems(&all), [""; 0]);
        assert!(super::TOTALS.iter().all(|t| all.iter().any(|f| f.id == t.1)));
    }
}
