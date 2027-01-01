//! Fishing: what comes up, how soon, and what a hook pulls off a mob.

use crate::data::{Perk, Skill};
use crate::items::base;
use crate::plugin::Skills;
use crate::treasure;
use crate::util::drop_at;
use crate::xp;
use flint_plugin::prelude::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct State {
    /// What hangs on each player's hook.
    hooks: HashMap<i32, (i32, u64)>,
    /// How often each mob was shaken.
    shaken: HashMap<i32, u32>,
}

impl State {
    pub fn forget(&mut self, id: i32) {
        self.hooks.remove(&id);
    }
}

/// Fish leave a spot after this many catches in a row.
const SPOT_CATCHES: usize = 10;

impl Skills {
    /// A player uses their rod: to cast it, or to reel in.
    pub fn reel(&mut self, p: &Player) {
        if !self.may(p.id, Skill::Fishing) {
            return;
        }
        if let Some((mob, since)) = self.fishing.hooks.remove(&p.id) {
            if self.now < since + 1200 {
                self.shake(p, mob);
            }
        }
    }

    pub fn hooked(&mut self, p: &Player, e: &Entity) {
        self.fishing.hooks.insert(p.id, (e.id, self.now));
    }

    /// A player reels something in: experience for it, and maybe treasure in its place.
    pub fn caught(&mut self, p: &Player, at: Location, item: &ItemStack) -> Option<ItemStack> {
        self.lands(p, at, xp::fish(&item.id))
    }

    /// The same for a fish of Creel's that had to be fought: it never was on the game's own hook.
    /// `<uuid> <fish> <cm> <strength from 1 to 10> <fought|plain> <x> <y> <z> <dimension>`. A plain
    /// one comes through the game as well, and counts there.
    pub fn fought(&mut self, payload: &str) {
        let w: Vec<&str> = payload.split(' ').collect();
        let [uuid, fish, _, strength, "fought", x, y, z, dimension] = w[..] else { return };
        let Some(p) = server::player_by_uuid(uuid) else { return };
        let (Ok(strength), Ok(x), Ok(y), Ok(z)) = (strength.parse::<f64>(), x.parse(), y.parse(), z.parse()) else { return };
        if p.location.dimension.info().is_none_or(|d| d.id != dimension) {
            return;
        }
        let at = BlockPos { x, y, z, dimension: p.location.dimension }.center();
        if let Some(found) = self.lands(&p, at, xp::fish(fish).max(xp::fought(strength))) {
            let _ = server::drop_item(&found, p.location);
        }
    }

    fn lands(&mut self, p: &Player, at: Location, xp: f64) -> Option<ItemStack> {
        if !self.plays(p) || !self.may(p.id, Skill::Fishing) {
            return None;
        }
        let spot = at.block();
        let o = self.players.get_mut(&p.id)?;
        let here = o.casts.iter().filter(|c| c.dimension == spot.dimension && (c.x - spot.x).abs() <= 3 && (c.z - spot.z).abs() <= 3).count();
        o.casts.push_back(spot);
        if o.casts.len() > 20 {
            o.casts.pop_front();
        }
        if here >= SPOT_CATCHES {
            p.send_action_bar("§7This spot is overfished. Try another location.");
            return None;
        }
        let mut xp = xp;
        let mut treasure = None;
        let rank = self.rank(p.id, Perk::TreasureHunter) as u8;
        if rank > 0 {
            // Luck of the Sea helps here too.
            let luck = 1.0 + 0.25 * p.held_item.as_ref().map_or(0, |r| r.enchantment("minecraft:luck_of_the_sea")) as f32;
            let mut dice = self.rng.float();
            for f in treasure::WATER.iter().rev().filter(|f| f.rank <= rank) {
                dice -= f.chance * luck;
                if dice < 0.0 {
                    let n = self.rng.range(f.count.0 as u32, f.count.1 as u32) as u8;
                    let mut found = ItemStack::new(&format!("minecraft:{}", f.item), n);
                    if let Some(max) = crate::items::durability(f.item) {
                        // The sea was not kind to it.
                        found.damage = self.rng.range(max / 10, max * 2 / 3);
                    }
                    let magic = self.enchant(p, &mut found);
                    xp += f.xp;
                    p.send_message(if magic { "§dYou reeled in enchanted treasure!" } else { "§aYou fished up treasure!" });
                    treasure = Some(found);
                    break;
                }
            }
        }
        self.earn(p, Skill::Fishing, xp);
        treasure
    }

    /// Magic Hunter: a few enchantments that fit.
    fn enchant(&mut self, p: &Player, item: &mut ItemStack) -> bool {
        let list = treasure::enchantments(&item.id);
        if list.is_empty() || !self.roll(p.id, Perk::MagicHunter) {
            return false;
        }
        let rank = self.rank(p.id, Perk::TreasureHunter) as u32;
        let mut first = true;
        for (id, max) in list {
            if (first && self.rng.hits(0.5)) || self.rng.hits(0.05 * rank as f32) {
                // Better hunters find stronger magic.
                let best = (*max as u32 * (rank + 2)).div_ceil(10).clamp(1, *max as u32);
                let level = self.rng.range(1, best) as u8;
                item.enchantments.push(Enchantment { id: format!("minecraft:{id}"), level });
                first = false;
            }
        }
        if first {
            item.enchantments.push(Enchantment { id: "minecraft:unbreaking".into(), level: 1 });
        }
        true
    }

    /// Shake: the mob on the hook loses something.
    fn shake(&mut self, p: &Player, mob: i32) {
        let Some(e) = server::get_entity(mob).filter(|e| !e.is_player() && e.health > 0.0) else { return };
        let loot = treasure::shaken(&e.kind);
        if loot.is_empty() || e.location.dimension != p.location.dimension || self.owner_of(&e).is_some() || !self.roll(p.id, Perk::Shake) {
            return;
        }
        // Nobody carries more than a few things.
        let times = self.fishing.shaken.entry(mob).or_default();
        if *times >= 3 {
            return;
        }
        *times += 1;
        let total: u32 = loot.iter().map(|l| l.2).sum();
        let mut pick = self.rng.range(1, total);
        for (item, most, weight) in loot {
            if pick <= *weight {
                let n = self.rng.range(1, *most as u32) as u8;
                drop_at(e.location.block(), item, n);
                break;
            }
            pick -= weight;
        }
        server::damage(mob, (e.max_health / 4.0).clamp(1.0, 10.0), Some(p.id));
        self.earn(p, Skill::Fishing, 150.0);
    }

    /// Ice Fishing: a hole in the ice, big enough for a hook.
    pub fn ice_hole(&mut self, p: &Player, at: BlockPos, state: &str) -> bool {
        if base(state) != "ice" || self.rank(p.id, Perk::IceFishing) == 0 || base(&server::get_block(at.offset(0, -1, 0))) != "water" {
            return false;
        }
        for x in -1..=1 {
            for z in -1..=1 {
                let n = at.offset(x, 0, z);
                if base(&server::get_block(n)) == "ice" {
                    server::break_block(n, false);
                    let _ = server::set_block(n, "minecraft:water");
                }
            }
        }
        true
    }

    pub fn fishing_tick(&mut self) {
        if self.now % 1200 == 0 {
            self.fishing.shaken.retain(|id, _| server::get_entity(*id).is_some());
        }
    }
}
