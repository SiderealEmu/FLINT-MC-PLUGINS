//! What there is to earn on the advancements screen.

use crate::things::{SPELLS, Set, Spell, THINGS, spell_name};
use feats::Feat;
use flint_plugin::prelude::*;

const SETS: [(Set, &str); 5] = [(Set::Roamer, "Roamer"), (Set::Briar, "Briar"), (Set::Shade, "Shade"), (Set::Gale, "Gale"), (Set::Aegis, "Aegis")];

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("regalia:runestaff", "Regalia", "Armor, talismans and magic, learnt one after the other"),
        Feat::new("essence", "root", "regalia:wild_essence", "What Is Left of Them", "Pick up an essence that a monster left"),
        Feat::new("learn", "essence", "minecraft:book", "First Lesson", "Learn something in the codex: /regalia"),
        Feat::new("set", "learn", "regalia:roamer_chestplate", "Dressed for It", "Wear a whole set that you have learnt"),
        Feat::new("sets", "set", "regalia:aegis_chestplate", "Full Wardrobe", "Have worn all five sets").challenge().steps(SETS.iter().map(|s| s.1)),
        Feat::new("leap", "set", "regalia:gale_boots", "Twice Is Nicer", "Jump again in the air"),
        Feat::new("charm", "learn", "regalia:gatherers_knot", "Lucky Pocket", "Put a talisman into your pouch"),
        Feat::new("pouch", "charm", "regalia:moon_lens", "Jingling", "Wear four talismans at once").goal(),
        Feat::new("phoenix", "charm", "regalia:phoenix_ash", "Not Today", "Be saved by the phoenix ash").goal(),
        Feat::new("spell", "learn", "regalia:runestaff", "It Goes Zap", "Cast a spell with the runestaff"),
        Feat::new("spells", "spell", "regalia:rune_scatter", "The Whole Alphabet", "Have cast all six spells").goal().steps(SPELLS.iter().map(|s| spell_name(*s))),
        Feat::new("circle_4", "learn", "regalia:void_essence", "The Inner Circle", "Open the fourth circle").goal(),
        Feat::new("everything", "circle_4", "minecraft:nether_star", "Nothing Left to Teach", "Learn everything in the codex").challenge(),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("regalia:{id}"));
}

pub fn wakes(p: &Player, set: Set) {
    give(p, "set");
    if let Some((_, name)) = SETS.iter().find(|s| s.0 == set) {
        feats::step(p, "regalia:sets", name);
    }
}

pub fn casts(p: &Player, spell: Spell) {
    give(p, "spell");
    feats::step(p, "regalia:spells", spell_name(spell));
}

pub fn learns(p: &Player, known: &crate::wearer::Known) {
    give(p, "learn");
    if known.circle() == 4 {
        give(p, "circle_4");
    }
    if (0..THINGS.len()).all(|i| known.knows(i)) {
        give(p, "everything");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        let all = super::all();
        assert_eq!(feats::problems(&all), [""; 0]);
        let items = crate::things::items();
        for icon in all.iter().filter_map(|f| f.icon.strip_prefix("regalia:")) {
            assert!(items.iter().any(|i| i.name == icon), "{icon}");
        }
    }
}
