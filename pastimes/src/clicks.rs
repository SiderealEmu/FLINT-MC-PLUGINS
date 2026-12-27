//! Which clicks and blows the server tells of: only those that something here can come of. (All the
//! others, most of what players do, cost the server nothing then.)

use crate::config::Config;
use flint_plugin::prelude::*;

/// What one can knock at, and what has a fellow.
const DOORS: &str = "#minecraft:doors";
/// What a click can do something to besides: seats, fires, books and crops, as `seats`, `crops` and
/// `plugin` know them. Whether it does is for them to say.
const OTHERS: [&str; 18] = [
    "#minecraft:stairs",
    "#minecraft:slabs",
    "#minecraft:logs",
    "#minecraft:bamboo_blocks",
    // (Stems that `seats` takes for logs.)
    "minecraft:attached_melon_stem",
    "minecraft:attached_pumpkin_stem",
    "minecraft:big_dripleaf_stem",
    "#minecraft:wool_carpets",
    "#minecraft:campfires",
    "minecraft:hay_block",
    "minecraft:bookshelf",
    "minecraft:wheat",
    "minecraft:carrots",
    "minecraft:potatoes",
    "minecraft:beetroots",
    "minecraft:nether_wart",
    "minecraft:cocoa",
    // The other hand's half of a click that has just harvested what stood there.
    "minecraft:air",
];

pub struct Clicks {
    /// The blocks to hear of clicks on.
    blocks: Vec<String>,
    /// Who sneaks. With an empty hand they can click any ground to sit down on it.
    sneaking: Vec<i32>,
    /// Whether every click is told of just now.
    all: bool,
}

impl Clicks {
    /// From now on the server leaves out what is of no use.
    pub fn choose(cfg: &Config) -> Result<Clicks, String> {
        // Doors, stairs and the like of other plugins go by their names, which the server can't be
        // asked for: so all blocks of theirs. (No plugin can bring blocks along later without a restart.)
        let theirs: Vec<String> = server::plugin_standings().into_iter().map(|p| format!("{}:*", p.info.id)).collect();
        // The server refuses a whole list for one block it does not know.
        let known = |kinds: Vec<String>| -> Vec<String> { kinds.into_iter().filter(|k| server::hear_on("on_block_hit", &[k]).is_ok()).collect() };
        let doors = known([DOORS.to_string()].into_iter().chain(theirs).collect());
        let mut blocks = known(OTHERS.iter().map(|k| k.to_string()).chain(cfg.sit_also.iter().filter(|k| is_id(k)).cloned()).collect());
        blocks.extend(doors.iter().cloned());
        hear("on_block_hit", &doors)?;
        hear("on_interact", &blocks)?;
        if !cfg.sit_on_ground {
            server::hear("on_toggle_sneak", false)?;
        }
        let mut clicks = Clicks { blocks, sneaking: Vec::new(), all: false };
        if cfg.sit_on_ground {
            for p in server::online_players().iter().filter(|p| p.sneaking) {
                clicks.sneaks(p.id, true);
            }
        }
        Ok(clicks)
    }

    /// Somebody starts or stops sneaking.
    pub fn sneaks(&mut self, who: i32, now: bool) {
        self.sneaking.retain(|p| *p != who);
        if now {
            self.sneaking.push(who);
            if !self.all {
                self.listen(true);
            }
        }
    }

    /// A click was told of. If nobody sneaks any more, that was the last on a block of no use: whoever
    /// sneaks on and off without a click costs nothing more this way.
    pub fn heard(&mut self) {
        if self.all && self.sneaking.is_empty() {
            self.listen(false);
        }
    }

    fn listen(&mut self, all: bool) {
        match hear("on_interact", if all { &[] } else { &self.blocks }) {
            Ok(()) => self.all = all,
            Err(e) => flint_plugin::warn!("which clicks matter can't be said: {e}"),
        }
    }
}

/// `sit_also` names single blocks by their whole ids; nothing else in it ever was a seat.
fn is_id(kind: &str) -> bool {
    kind.contains(':') && !kind.starts_with('#') && !kind.ends_with('*')
}

fn hear(event: &str, blocks: &[String]) -> Result<(), String> {
    server::hear_on(event, &blocks.iter().map(String::as_str).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_ids_are_more_seats() {
        assert!(super::is_id("minecraft:oak_planks") && super::is_id("gems:throne"));
        assert!(!super::is_id("oak_planks") && !super::is_id("#minecraft:planks") && !super::is_id("gems:*"));
    }
}
