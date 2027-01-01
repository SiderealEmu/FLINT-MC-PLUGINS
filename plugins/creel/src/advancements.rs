//! What there is to earn on the advancements screen.

use crate::fish::{CHAPTERS, Chapter, FISH, Rarity};
use crate::log::{Log, News};
use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("creel:log", "Creel", "Many kinds of fish, each with its waters and hours"),
        Feat::new("first", "root", "creel:dace", "A Nibble", "Catch a fish for your log: /fish"),
        Feat::new("fight", "first", "minecraft:fishing_rod", "It Pulls Back", "Win your first fight with a fish"),
        Feat::new("bait", "first", "creel:worm", "Fussy Eaters", "Catch a fish with bait on your hook"),
        Feat::new("tackle", "bait", "creel:iron_reel", "Well Equipped", "Fit a line, a reel and a hook to your tackle").goal(),
        Feat::new("strong", "fight", "creel:sturgeon", "Arms Like Rope", "Land a fish of strength 8 or more").goal(),
        Feat::new("trophy", "fight", "creel:pike", "One for the Wall", "Land a trophy: among the longest of its kind"),
        Feat::new("waters", "first", "creel:arctic_char", "Well Traveled", "Catch a fish from each chapter of the log").goal().steps(CHAPTERS.iter().map(|c| c.name())),
        Feat::new("end", "waters", "creel:void_ray", "Gone Fishing", "Catch something at the end of the world").goal(),
        Feat::new("half", "waters", "creel:koi", "Half a Library", "Have 40 kinds of fish in your log").goal(),
        Feat::new("legend", "strong", "creel:golden_carp", "The One That Did Not Get Away", "Land a legendary fish").challenge(),
        Feat::new("everything", "half", "creel:stormcaller", "Nothing Left in the Water", "Have all 80 kinds of fish in your log").challenge(),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("creel:{id}"));
}

/// A fish went into the log.
pub fn caught(p: &Player, log: &Log, news: &News, fish: usize, cm: u16, fought: bool, bait: bool) {
    let f = &FISH[fish];
    let done = [
        ("first", news.first),
        ("fight", fought),
        ("bait", bait),
        ("strong", fought && f.power >= 8),
        ("trophy", f.is_trophy(cm)),
        ("end", f.waters == crate::water::END),
        ("legend", f.rarity == Rarity::Legendary),
        ("half", news.first && log.kinds() >= 40),
        ("everything", news.first && log.kinds() == FISH.len()),
    ];
    done.iter().filter(|d| d.1).for_each(|d| give(p, d.0));
    if news.first {
        feats::step(p, "creel:waters", Chapter::name(f.chapter));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        let all = super::all();
        assert_eq!(feats::problems(&all), [""; 0]);
        for icon in all.iter().filter_map(|f| f.icon.strip_prefix("creel:")) {
            assert!(crate::art::ART.iter().any(|a| a.0 == icon), "{icon}");
        }
    }
}
