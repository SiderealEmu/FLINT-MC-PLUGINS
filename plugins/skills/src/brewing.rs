//! Alchemy: brewing stands a player opened work faster for them and teach them, and know
//! the plugin's own tonics.

use crate::data::{Perk, Skill, grow};
use crate::items::base;
use crate::plugin::Skills;
use crate::util::{drop_at, number_in, same_pos};
use crate::xp;
use flint_plugin::prelude::*;

/// A brewing stand someone opened.
pub struct Stand {
    at: BlockPos,
    owner: i32,
    /// What each bottle holds, as text to tell a change by.
    bottles: [String; 3],
    reagents: u32,
    time: f64,
}

/// A potion of the plugin's own: an awkward potion and the reagent make it.
pub struct Tonic {
    pub id: &'static str,
    pub name: &'static str,
    pub reagent: &'static str,
    /// The rank of Concoctions it takes.
    pub rank: usize,
    pub effect: &'static str,
    pub seconds: u32,
    pub amplifier: u8,
    pub picture: &'static [u8],
}

pub static TONICS: &[Tonic] = &[
    Tonic { id: "haste_tonic", name: "Tonic of Haste", reagent: "minecraft:carrot", rank: 1, effect: "minecraft:haste", seconds: 180, amplifier: 1, picture: include_bytes!("../assets/haste_tonic.png") },
    Tonic { id: "satiety_tonic", name: "Tonic of Satiety", reagent: "minecraft:pumpkin", rank: 2, effect: "minecraft:saturation", seconds: 1, amplifier: 9, picture: include_bytes!("../assets/satiety_tonic.png") },
    Tonic { id: "shielding_tonic", name: "Tonic of Shielding", reagent: "minecraft:quartz", rank: 3, effect: "minecraft:absorption", seconds: 120, amplifier: 1, picture: include_bytes!("../assets/shielding_tonic.png") },
    Tonic { id: "dolphin_tonic", name: "Tonic of the Dolphin", reagent: "minecraft:kelp", rank: 4, effect: "minecraft:dolphins_grace", seconds: 180, amplifier: 0, picture: include_bytes!("../assets/dolphin_tonic.png") },
    Tonic { id: "vigor_tonic", name: "Tonic of Vigor", reagent: "minecraft:apple", rank: 5, effect: "minecraft:health_boost", seconds: 180, amplifier: 1, picture: include_bytes!("../assets/vigor_tonic.png") },
    Tonic { id: "luck_tonic", name: "Tonic of Luck", reagent: "minecraft:lapis_lazuli", rank: 6, effect: "minecraft:luck", seconds: 300, amplifier: 0, picture: include_bytes!("../assets/luck_tonic.png") },
    Tonic { id: "stoneskin_tonic", name: "Tonic of Stoneskin", reagent: "minecraft:obsidian", rank: 7, effect: "minecraft:resistance", seconds: 120, amplifier: 0, picture: include_bytes!("../assets/stoneskin_tonic.png") },
    Tonic { id: "tide_tonic", name: "Tonic of the Tide", reagent: "minecraft:prismarine_crystals", rank: 8, effect: "minecraft:conduit_power", seconds: 180, amplifier: 0, picture: include_bytes!("../assets/tide_tonic.png") },
];

/// How many times as fast a stand works at `level` (from Catalysis, up to four times).
pub fn speed(level: f32) -> f32 {
    if Perk::Catalysis.rank(level) == 0 { 1.0 } else { 1.0 + grow(level, 100.0, 3.0) }
}

impl Skills {
    pub fn watch_stand(&mut self, p: &Player, at: BlockPos) {
        let list = &mut self.crafting.stands;
        if let Some(s) = list.iter_mut().find(|s| same_pos(s.at, at)) {
            s.owner = p.id;
            return;
        }
        if list.iter().filter(|s| s.owner == p.id).count() >= 32 {
            if let Some(i) = list.iter().position(|s| s.owner == p.id) {
                list.remove(i);
            }
        }
        if let Some((s, _)) = Stand::look(at, p.id) {
            list.push(s);
        }
    }

    pub fn stands_tick(&mut self) {
        let mut list = std::mem::take(&mut self.crafting.stands);
        list.retain_mut(|s| {
            let Some(p) = server::get_player(s.owner).filter(|_| self.players.contains_key(&s.owner)) else { return false };
            if !server::is_loaded(s.at) {
                return true;
            }
            let Some((mut now, reagent)) = Stand::look(s.at, s.owner) else { return false };
            // A tonic their Alchemy is not up to: the reagent comes back out.
            if let Some(t) = reagent.as_ref().and_then(|r| TONICS.iter().find(|t| t.reagent == r.id)) {
                if self.rank(p.id, Perk::Concoctions) < t.rank {
                    if server::set_container_slot(s.at, 3, None).is_ok() {
                        drop_at(s.at.offset(0, 1, 0), t.reagent, now.reagents as u8);
                        let need = Perk::Concoctions.info().ranks[t.rank - 1];
                        p.send_message(&format!("§cThe {} takes Alchemy level {}.", t.name, self.cfg.shown(need)));
                    }
                    now.reagents = 0;
                    *s = now;
                    return true;
                }
            }
            if s.time > 0.0 && now.reagents < s.reagents {
                // Something was brewed since: each bottle that changed counts.
                for (new, _) in now.bottles.iter().zip(&s.bottles).filter(|(a, b)| a != b && !a.is_empty() && !b.is_empty()) {
                    let xp = match new.split_once(' ') {
                        Some((id, potion)) if id.starts_with("minecraft:") => xp::brewing(potion, base(id) != "potion"),
                        _ => 240.0,
                    };
                    self.earn(&p, Skill::Alchemy, xp);
                }
            }
            if now.time > 1.0 {
                let skip = 10.0 * (speed(self.level(p.id, Skill::Alchemy)) - 1.0) as f64;
                if skip >= 1.0 {
                    // One tick has to be left: the game finishes the brew itself.
                    now.time = (now.time - skip).max(1.0);
                    let _ = server::merge_block_data(s.at, &format!("{{BrewTime:{}s}}", now.time as i32));
                }
            }
            *s = now;
            true
        });
        self.crafting.stands = list;
    }
}

impl Stand {
    fn look(at: BlockPos, owner: i32) -> Option<(Stand, Option<ItemStack>)> {
        let slots = server::container(at)?;
        if slots.len() != 5 {
            return None;
        }
        let data = server::block_data(at)?;
        let bottle = |i: usize| slots[i].as_ref().map(|s| format!("{} {}", s.id, potion(s.components.as_deref().unwrap_or("")))).unwrap_or_default();
        let s = Stand {
            at,
            owner,
            bottles: [bottle(0), bottle(1), bottle(2)],
            reagents: slots[3].as_ref().map_or(0, |s| s.count as u32),
            time: number_in(&data, "BrewTime").unwrap_or(0.0),
        };
        Some((s, slots[3].clone()))
    }
}

/// The potion in a bottle's components: `minecraft:awkward`.
fn potion(components: &str) -> &str {
    let Some(at) = components.find("potion:\"") else { return "" };
    components[at + 8..].split('"').next().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potions_are_read() {
        assert_eq!(potion("{\"minecraft:potion_contents\":{potion:\"minecraft:awkward\"}}"), "minecraft:awkward");
        assert_eq!(potion("{}"), "");
    }

    #[test]
    fn one_tonic_a_rank() {
        for (i, t) in TONICS.iter().enumerate() {
            assert_eq!(t.rank, i + 1, "{}", t.name);
        }
        assert_eq!(TONICS.len(), Perk::Concoctions.info().ranks.len());
        assert_eq!((speed(5.0), speed(100.0)), (1.0, 4.0));
    }
}
