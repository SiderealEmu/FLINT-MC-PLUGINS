//! Diving gear (`content/equipment/armor`).
//!
//! A backtank is worn as a chestplate and holds air: 900 units. Set down on a block (use it
//! on one) it becomes a block driven from below, which fills with air while it turns, faster
//! the faster it turns (`BacktankBlockEntity`). Broken again it gives back the backtank with
//! its air. A diving helmet worn with a backtank that has air lets its wearer breathe under
//! water, using one unit a second (`DivingHelmetItem`); netherite helmet and backtank also
//! keep their wearer from burning in lava. Diving boots are worn as boots.

use crate::kinetics::{Dir, Kind, Part, Orient};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;

pub const COPPER_TANK: &str = "create:copper_backtank";
pub const NETHERITE_TANK: &str = "create:netherite_backtank";
pub const COPPER_HELMET: &str = "create:copper_diving_helmet";
pub const NETHERITE_HELMET: &str = "create:netherite_diving_helmet";
const DATA: &str = "create_air";
/// `CEquipment.airInBacktank`.
pub const MAX_AIR: u32 = 900;

const HEAD: usize = 39;
const FEET: usize = 36;
pub const COPPER_BOOTS: &str = "create:copper_diving_boots";
pub const NETHERITE_BOOTS: &str = "create:netherite_diving_boots";
const CHEST: usize = 38;

pub fn is_tank(id: &str) -> bool {
    id == COPPER_TANK || id == NETHERITE_TANK
}

/// A placed backtank's air and the ticks until it next takes some in.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tank {
    pub air: u32,
    pub timer: u32,
}

/// The air a backtank item holds.
pub fn air_of(stack: &ItemStack) -> u32 {
    let Some(c) = stack.components.as_deref() else { return 0 };
    let Some(at) = c.find(DATA) else { return 0 };
    let rest = &c[at + DATA.len()..];
    let digits: String = rest.chars().skip_while(|ch| !ch.is_ascii_digit()).take_while(|ch| ch.is_ascii_digit()).collect();
    digits.parse::<u32>().unwrap_or(0).min(MAX_AIR)
}

/// A backtank item holding `air`.
pub fn tank_item(id: &str, air: u32) -> ItemStack {
    let mut s = ItemStack::new(id, 1).components(&format!("{{\"minecraft:custom_data\":{{{DATA}:{air}}}}}"));
    s.lore = vec![format!("§7Air: §f{air}§7 / {MAX_AIR}")];
    s
}

fn block_for(id: &str) -> Part {
    Part::new(if id == NETHERITE_TANK { Kind::NetheriteBacktank } else { Kind::Backtank }, Orient::Fixed)
}

fn item_for(kind: Kind) -> &'static str {
    if kind == Kind::NetheriteBacktank {
        NETHERITE_TANK
    } else {
        COPPER_TANK
    }
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    let air = data.trim().parse().unwrap_or(0);
    c.backtanks.insert(k, Tank { air, timer: 0 });
}

fn save(c: &Create, k: &Key) {
    if let Some(t) = c.backtanks.get(k) {
        save_thing(k, "backtank", t.air.to_string());
    }
}

/// A backtank used on a block is set down beside the clicked face (`BacktankItem` is a
/// block item). True when it was.
pub fn set_down(c: &mut Create, player: &Player, stack: &ItemStack, pos: BlockPos, face: Direction) -> bool {
    let Some(d) = Dir::from_name(crate::contraption::direction_name(face)) else { return false };
    let k = state::key(&pos);
    let at = (k.0, k.1.offset(d));
    let bp = state::block_pos(&at);
    let here = server::get_block(bp);
    if !(world::is_air(&here) || server::get_block_info(&here).is_some_and(|i| i.replaceable)) {
        return false;
    }
    let part = block_for(&stack.id);
    let id = crate::blocks::block_id(part);
    if server::set_block(bp, &id).is_err() {
        return false;
    }
    let air = air_of(stack);
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, &stack.id, 1);
    }
    c.changed(bp, &here, &id);
    c.backtanks.insert(at, Tank { air, timer: 0 });
    save(c, &at);
    server::play_sound("minecraft:block.copper.place", Location { dimension: bp.dimension, x: bp.x as f64 + 0.5, y: bp.y as f64, z: bp.z as f64 + 0.5, yaw: 0.0, pitch: 0.0 }, 1.0, 1.0, None);
    true
}

/// A placed backtank went: it gives back the backtank with its air unless `drop` is false.
pub fn removed(c: &mut Create, k: Key, kind: Kind, drop: bool) {
    let Some(t) = c.backtanks.remove(&k) else { return };
    delete_thing(&k);
    if drop {
        let p = state::block_pos(&k);
        let at = Location { dimension: p.dimension, x: p.x as f64 + 0.5, y: p.y as f64 + 0.3, z: p.z as f64 + 0.5, yaw: 0.0, pitch: 0.0 };
        let _ = server::drop_item(&tank_item(item_for(kind), t.air), at);
    }
}

/// Placed backtanks fill while they turn (`BacktankBlockEntity.tick`): every few ticks, more
/// air the faster, up to 5 at 200 RPM and more.
pub fn tick(c: &mut Create) {
    let keys: Vec<Key> = c.backtanks.keys().copied().collect();
    for k in keys {
        if !c.parts.contains_key(&k) {
            continue;
        }
        let speed = c.speed_at(&k).abs();
        let Some(t) = c.backtanks.get_mut(&k) else { continue };
        if speed == 0.0 || t.air >= MAX_AIR {
            continue;
        }
        if t.timer > 0 {
            t.timer -= 1;
            continue;
        }
        let inc = ((speed as i32 - 100) / 20).clamp(1, 5) as u32;
        t.air = (t.air + inc).min(MAX_AIR);
        t.timer = ((128.0 - speed / 5.0) as i32 - 108).clamp(0, 20) as u32;
        if t.air % 50 < inc || t.air == MAX_AIR {
            save(c, &k);
        }
    }
    if c.tick % 20 == 0 {
        breathe();
        c.heavy = server::online_players()
            .into_iter()
            .filter(|p| !matches!(p.game_mode, GameMode::Spectator))
            .filter(|p| server::inventory(p.id).get(FEET).and_then(|s| s.as_ref()).is_some_and(|s| matches!(s.id.as_str(), COPPER_BOOTS | NETHERITE_BOOTS)))
            .map(|p| p.id)
            .collect();
    }
    heavy_boots(c);
}

/// `DivingBootsItem.accelerateDescentUnderwater`: in water, boots pull their wearer down
/// (0.05 a tick more), and a jump from the bottom pushes off at 0.5.
fn heavy_boots(c: &Create) {
    for &id in &c.heavy {
        let Some(e) = server::get_entity(id) else { continue };
        let l = e.location;
        let at = BlockPos::in_dimension(l.dimension, l.x.floor() as i32, (l.y + 0.2).floor() as i32, l.z.floor() as i32);
        if !crate::world::fluid(&server::get_block(at)).is_some_and(|f| !f.lava) {
            continue;
        }
        if server::get_flight(id).is_some_and(|f| f.flying) {
            continue;
        }
        let ground = server::on_ground(id);
        let jump = server::held_keys(id).is_some_and(|k| k.jump);
        let dy = if jump && ground { 0.5 } else if ground { 0.0 } else { -0.05 };
        if dy != 0.0 {
            server::add_velocity(id, Vec3::new(0.0, dy, 0.0));
        }
    }
}

/// Divers breathe from their backtanks (`DivingHelmetItem.breatheUnderwater`): a helmet worn
/// with a backtank that has air, the head in water (or in lava, all of it netherite).
fn breathe() {
    for p in server::online_players() {
        let inv = server::inventory(p.id);
        let (Some(Some(helmet)), Some(Some(tank))) = (inv.get(HEAD), inv.get(CHEST)) else { continue };
        if !matches!(helmet.id.as_str(), COPPER_HELMET | NETHERITE_HELMET) || !is_tank(&tank.id) {
            continue;
        }
        let air = air_of(tank);
        if air == 0 {
            continue;
        }
        let l = p.location;
        let eye = BlockPos { dimension: l.dimension, x: l.x.floor() as i32, y: (l.y + 1.62).floor() as i32, z: l.z.floor() as i32 };
        let feet = BlockPos { y: l.y.floor() as i32, ..eye };
        let fluid = |b: BlockPos| world::fluid(&server::get_block(b));
        let in_lava = [eye, feet].into_iter().any(|b| fluid(b).is_some_and(|f| f.lava));
        let under_water = fluid(eye).is_some_and(|f| !f.lava);
        let lava_ok = in_lava && helmet.id == NETHERITE_HELMET && tank.id == NETHERITE_TANK;
        if !under_water && !lava_ok {
            continue;
        }
        crate::advancements::note_at(p.location, if lava_ok { "diving_suit_lava" } else { "diving_suit" });
        if lava_ok {
            server::add_effect(p.id, &Effect { id: "minecraft:fire_resistance".into(), amplifier: 0, duration: 40, particles: false });
        } else {
            server::add_effect(p.id, &Effect { id: "minecraft:water_breathing".into(), amplifier: 0, duration: 40, particles: false });
        }
        let left = air - 1;
        let _ = server::set_slot(p.id, CHEST as u8, Some(&tank_item(&tank.id, left)));
        // `BacktankUtil.sendWarning`: at a tenth left, and when it runs out.
        if left == 0 {
            p.send_action_bar("§cYour backtank is out of air");
        } else if left == MAX_AIR / 10 {
            p.send_action_bar("§6Your backtank is low on air");
        }
    }
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let t = c.backtanks.get(k)?;
    Some(format!("§6Backtank§7: air §f{}§7 / {MAX_AIR}", t.air))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_on_items() {
        assert_eq!(air_of(&tank_item(COPPER_TANK, 321)), 321);
        assert_eq!(air_of(&ItemStack::new(COPPER_TANK, 1)), 0);
    }
}
