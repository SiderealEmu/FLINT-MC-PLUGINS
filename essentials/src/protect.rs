//! Keeping the world whole: what the owner said may not happen, and who may build.

use crate::items::short;
use crate::plugin::Essentials;
use crate::world::name;
use flint_plugin::prelude::*;

fn listed(list: &[String], id: &str) -> bool {
    list.iter().any(|x| short(x) == short(id))
}

/// Blocks fire eats, told by name (leaves are left out: they also decay).
fn burns(n: &str) -> bool {
    const WOOD: [&str; 14] = ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "pale_oak", "bamboo", "stripped", "wool", "carpet", "poplar"];
    matches!(n, "tnt" | "hay_block" | "bookshelf" | "lectern" | "composter" | "beehive" | "bee_nest" | "target" | "coal_block" | "scaffolding")
        || !n.ends_with("_leaves") && !n.ends_with("_sapling") && n != "bamboo" && WOOD.iter().any(|w| n.starts_with(w) || n.ends_with(w))
}

impl Essentials {
    pub fn may_build(&mut self, p: &Player, block: &str, breaking: bool) -> bool {
        self.active(&p.uuid);
        if self.jailed(&p.uuid) {
            return false;
        }
        let c = &self.cfg.protect;
        if c.build_permission && !p.has_permission("essentials.build") {
            p.send_action_bar("§cYou may not build here");
            return false;
        }
        let (list, what) = if breaking { (&c.no_break, "break") } else { (&c.no_place, "place") };
        let id = block.split('[').next().unwrap_or(block);
        if listed(list, id) && !p.has_permission("essentials.protect.bypass") {
            p.send_action_bar(&format!("§cYou may not {what} that"));
            return false;
        }
        true
    }

    pub fn may_use(&self, p: &Player, item: &str) -> bool {
        if listed(&self.cfg.protect.no_use, item) && !p.has_permission("essentials.protect.bypass") {
            p.send_action_bar("§cYou may not use that");
            return false;
        }
        true
    }

    pub fn damage(&mut self, p: &Player, cause: &str, attacker: Option<i32>) -> Outcome {
        // `/kill` and the void still work on gods: nobody should be stuck.
        if matches!(short(cause), "generic_kill" | "out_of_world") {
            return Outcome::Allow;
        }
        let Some(s) = self.online.get(&p.uuid) else { return Outcome::Allow };
        let by_player = attacker.filter(|a| *a != p.id).and_then(server::get_player);
        let c = &self.cfg.protect;
        let safe = s.user.god
            || s.user.jail.is_some()
            || (self.cfg.afk.protect && s.afk.is_some())
            || listed(&c.no_damage, cause)
            || by_player.as_ref().is_some_and(|a| self.jailed(&a.uuid) || listed(&c.no_damage, "pvp"));
        if safe {
            return Outcome::Cancel;
        }
        if let Some(a) = by_player {
            self.active(&a.uuid);
        }
        self.hurt(p);
        Outcome::Allow
    }

    pub fn explosion(&self, source: Option<&Entity>) -> ExplodeOutcome {
        let c = &self.cfg.protect;
        if !(c.creeper_block_damage || c.tnt_block_damage || c.fireball_block_damage) {
            return ExplodeOutcome::Unhandled;
        }
        let keep = source.is_some_and(|e| match short(&e.kind) {
            "creeper" => c.creeper_block_damage,
            "tnt" | "tnt_minecart" => c.tnt_block_damage,
            "fireball" | "wither_skull" | "wither" => c.fireball_block_damage,
            _ => false,
        });
        if keep { ExplodeOutcome::KeepBlocks } else { ExplodeOutcome::Allow }
    }

    pub fn block_change(&self, old: &str, new: &str, cause: BlockCause) -> Outcome {
        let c = &self.cfg.protect;
        if !(c.fire_spread || c.lava_flow || c.water_flow || c.enderman_grief || c.crop_trample) {
            // Not asked for: Flint need not send these.
            return Outcome::Unhandled;
        }
        let (was, is) = (name(old), name(new));
        let stop = match cause {
            BlockCause::RandomTick | BlockCause::BlockTick => {
                // Fire may go out, not appear or burn a block away.
                c.fire_spread && (is == "fire" && was != "fire" || is == "air" && burns(was))
            }
            BlockCause::Fluid => c.lava_flow && is == "lava" || c.water_flow && is == "water",
            BlockCause::Entity => {
                let trampled = was == "farmland" && is == "dirt";
                let taken = is == "air" && !matches!(was, "grass_block" | "short_grass") || was == "air" && !is.ends_with("sand") && !is.contains("gravel") && !is.contains("anvil") && !is.contains("concrete");
                c.crop_trample && trampled || c.enderman_grief && !trampled && taken
            }
            _ => false,
        };
        if stop { Outcome::Cancel } else { Outcome::Allow }
    }

    pub fn spawning(&self, kind: &str) -> Outcome {
        if self.cfg.protect.no_spawn.is_empty() {
            return Outcome::Unhandled;
        }
        if listed(&self.cfg.protect.no_spawn, kind) { Outcome::Cancel } else { Outcome::Allow }
    }
}
