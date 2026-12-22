//! Steam engines and fluid tank boilers (`content/kinetics/steamEngine`,
//! `content/fluids/tank/BoilerData`).
//!
//! A steam engine on the side of a fluid tank makes the tank a boiler. The boiler takes
//! all the water pumped into it (it keeps none) and is rated by three things, each worth up
//! to 18 levels: its size (a level per 4 tank blocks), its water (a level per 10 mB a tick,
//! the best rate of the last 50 ticks) and its heat (a level per blaze burner kindled or
//! fading under it, two seething; a smouldering burner, a lit campfire, fire, lava or magma
//! is passive heat). Its level is the least of the three. The shaft two blocks out from an
//! engine becomes a source: up to the boiler's level of engines run at full power, more
//! share it, and passive heat runs each engine at an eighth. An engine at full power turns
//! the shaft at 64 RPM with 16,384 SU.

use crate::kinetics::{convert_to_direction, Axis, Dir, Kind, Orient, Part};
use crate::plugin::Create;
use crate::processing::HeatLevel;
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::collections::HashMap;

pub const ENGINE: &str = "create:steam_engine";
/// `CStress` capacity of the steam engine, SU per RPM.
pub const ENGINE_CAPACITY: f32 = 1024.0;
/// `BoilerData.SAMPLE_RATE`, `waterSupplyPerLevel`, `passiveEngineEfficiency`.
const SAMPLE_RATE: u64 = 5;
const WATER_PER_LEVEL: f32 = 10.0;
const PASSIVE_EFFICIENCY: f32 = 1.0 / 8.0;

/// A boiler: a fluid tank with engines on it (`BoilerData`).
#[derive(Clone, Debug, Default)]
pub struct Boiler {
    pub gathered: u32,
    pub samples: [f32; 10],
    pub index: usize,
    /// The best water rate lately, in mB a tick.
    pub supply: f32,
    pub engines: u32,
    /// Steam whistles on it (`attachedWhistles`): they keep it working too.
    pub whistles: u32,
    pub active_heat: i32,
    pub passive: bool,
}

impl Boiler {
    fn for_size(size: i32) -> i32 {
        (size / 4).min(18)
    }
    fn for_water(&self) -> i32 {
        ((self.supply.ceil() / WATER_PER_LEVEL) as i32).min(18)
    }
    fn is_passive(&self, size: i32) -> bool {
        self.passive && Boiler::for_size(size) > 0 && self.for_water() > 0
    }
    /// `getActualHeat`.
    pub fn level(&self, size: i32) -> i32 {
        self.active_heat.min(self.for_water().min(Boiler::for_size(size)))
    }
    /// `getEngineEfficiency`: how much of an engine's power each engine gives.
    pub fn efficiency(&self, size: i32) -> f32 {
        if self.engines == 0 {
            return 0.0;
        }
        if self.is_passive(size) {
            return PASSIVE_EFFICIENCY / self.engines as f32;
        }
        if self.active_heat == 0 {
            return 0.0;
        }
        let heat = self.level(size);
        if self.engines as i32 <= heat { 1.0 } else { heat as f32 / self.engines as f32 }
    }
}

/// `PoweredShaftBlockEntity.getSpeedModifier`: 1 to 4 (16 to 64 RPM) with efficiency.
pub fn speed_modifier(efficiency: f32) -> f32 {
    1.0 + if efficiency >= 1.0 { 3.0 } else { (efficiency * 4.0).floor().min(2.0) }
}

// ---------------------------------------------------------------- what is where

/// The tank block an engine stands on (`SteamEngineBlock.canAttach`), and the way the engine
/// points away from it.
fn engine_tank(c: &Create, k: &Key) -> Option<(Key, Dir)> {
    // Sides first, as engines mostly hang on a tank's side; then above and below.
    for d in [Dir::North, Dir::South, Dir::West, Dir::East, Dir::Down, Dir::Up] {
        let t = (k.0, k.1.offset(d));
        if let Some(ck) = c.tank_of.get(&t) {
            return Some((*ck, d.opposite()));
        }
    }
    None
}

/// The shaft an engine drives: two blocks out, turning across the engine
/// (`SteamEngineBlock.getShaftPos`, `isShaftValid`).
fn engine_shaft(c: &Create, k: &Key, out: Dir) -> Option<Key> {
    let s = (k.0, k.1.offset(out).offset(out));
    let e = c.parts.get(&s)?;
    match (e.part.kind, e.part.orient) {
        (Kind::Shaft | Kind::PoweredShaft, Orient::Axis(a)) if a != out.axis() => Some(s),
        _ => None,
    }
}

/// `BoilerHeater.findHeat` for the block under a boiler: -1 none, 0 passive, else levels.
fn heat_of(c: &Create, k: &Key) -> i32 {
    if let Some(b) = c.burners.get(k) {
        return match b.heat() {
            HeatLevel::None => -1,
            HeatLevel::Smouldering => 0,
            HeatLevel::Fading | HeatLevel::Kindled => 1,
            HeatLevel::Seething => 2,
        };
    }
    let s = world::block_at(k, k.1);
    match world::id(&s) {
        "minecraft:magma_block" | "minecraft:lava" | "minecraft:fire" | "minecraft:soul_fire" | crate::processing::LIT_BURNER | crate::processing::LIT_SOUL_BURNER => 0,
        "minecraft:campfire" | "minecraft:soul_campfire" if world::prop(&s, "lit") != Some("false") => 0,
        _ => -1,
    }
}

// ---------------------------------------------------------------- the boiler's water

/// Whether a tank is a working boiler (engines on it): it takes water and gives none.
pub fn is_boiler(c: &Create, tank: &Key) -> bool {
    c.boilers.get(tank).is_some_and(|b| b.engines + b.whistles > 0)
}

/// `BoilerData.isActive` with heat: what makes a whistle on it blow.
pub fn steaming(c: &Create, tank: &Key) -> bool {
    c.boilers.get(tank).is_some_and(|b| b.engines + b.whistles > 0 && (b.passive || b.active_heat > 0))
}

/// `BoilerFluidHandler.fill`: water only, all of it, counted towards the supply.
pub fn boiler_fill(c: &mut Create, tank: &Key, fluid: &str, amount: u32, simulate: bool) -> u32 {
    if fluid != "minecraft:water" {
        return 0;
    }
    if !simulate {
        c.boilers.get_mut(tank).unwrap().gathered += amount;
    }
    amount
}

// ---------------------------------------------------------------- ticking

/// Engines find their boilers and shafts; boilers sample their water and heat
/// (`BoilerData.tick`, `SteamEngineBlockEntity.tick`).
pub fn tick(c: &mut Create) {
    if c.engines.is_empty() && c.boilers.is_empty() && c.whistles.is_empty() {
        return;
    }
    if c.tick % SAMPLE_RATE != 0 {
        return;
    }
    // Which boiler each engine is on.
    let engines: Vec<Key> = c.engines.iter().copied().collect();
    let mut on: HashMap<Key, u32> = HashMap::new();
    let mut found: Vec<(Key, Key, Dir)> = Vec::new();
    for k in engines {
        if !world::loaded(&k) {
            continue;
        }
        if let Some((tank, out)) = engine_tank(c, &k) {
            *on.entry(tank).or_default() += 1;
            found.push((k, tank, out));
        }
    }
    let whistled = crate::whistle::attached(c);
    c.boilers.retain(|k, _| on.contains_key(k) || whistled.contains_key(k));
    let mut tanks: Vec<Key> = on.keys().chain(whistled.keys()).copied().collect();
    tanks.sort_by_key(|k| (k.0, k.1.x, k.1.y, k.1.z));
    tanks.dedup();
    for tank in &tanks {
        let n = &on.get(tank).copied().unwrap_or(0);
        let width = c.tanks.get(tank).map(|t| t.width).unwrap_or(1);
        let mut active = 0;
        let mut passive = false;
        for a in 0..width {
            for b in 0..width {
                let under = (tank.0, tank.1.add(a, -1, b));
                match heat_of(c, &under) {
                    0 => passive = true,
                    h if h > 0 => active += h,
                    _ => {}
                }
            }
        }
        let b = c.boilers.entry(*tank).or_default();
        b.engines = *n;
        b.whistles = whistled.get(tank).copied().unwrap_or(0);
        b.active_heat = active;
        b.passive = passive && active == 0;
        b.samples[b.index] = b.gathered as f32 / SAMPLE_RATE as f32;
        b.supply = b.supply.max(b.samples[b.index]);
        b.index = (b.index + 1) % b.samples.len();
        b.gathered = 0;
        if b.index == 0 {
            b.supply = b.samples.iter().copied().fold(0.0, f32::max);
        }
    }
    // Each engine drives its shaft.
    let mut driven: HashMap<Key, (f32, i8)> = HashMap::new();
    for (k, tank, out) in found {
        let Some(shaft) = engine_shaft(c, &k, out) else { continue };
        if driven.contains_key(&shaft) {
            continue;
        }
        let size = c.tanks.get(&tank).map(|t| t.width * t.width * t.height).unwrap_or(0);
        let eff = c.boilers[&tank].efficiency(size).clamp(0.0, 1.0);
        if eff > 0.0 {
            crate::advancements::note(&k, "steam_engine");
            if c.boilers[&tank].level(size) >= 18 {
                crate::advancements::note(&k, "steam_engine_maxed");
            }
        }
        let axis = c.parts[&shaft].part.rotation_axis();
        // `conveyedSpeedLevel`.
        let mut dir: i8 = if eff == 0.0 || axis == Axis::Y { 1 } else { convert_to_direction(1.0, out) as i8 };
        if axis == Axis::Z {
            dir = -dir;
        }
        driven.insert(shaft, (eff, dir));
        if eff > 0.0 && (c.tick / SAMPLE_RATE + hash(&k)) % 6 == 0 {
            let at = state::block_pos(&k).center();
            server::play_sound("minecraft:block.candle.extinguish", at, 0.6, 1.1, None);
            let _ = server::spawn_particle("minecraft:cloud", at, 2, Vec3::new(0.2, 0.3, 0.2), 0.02, None);
        }
    }
    // Shafts take or lose their engine.
    let shafts: Vec<Key> = c.parts.iter().filter(|(_, e)| matches!(e.part.kind, Kind::Shaft | Kind::PoweredShaft)).map(|(k, _)| *k).collect();
    for s in shafts {
        let want = driven.get(&s).copied();
        let e = &c.parts[&s];
        let now = (e.st.engine, e.st.engine_dir);
        match want {
            Some((eff, dir)) => {
                if e.part.kind == Kind::Shaft {
                    set_kind(c, s, Kind::PoweredShaft);
                }
                if now != (eff, dir) {
                    let e = c.parts.get_mut(&s).unwrap();
                    e.st.engine = eff;
                    e.st.engine_dir = dir;
                    c.dirty.insert(s);
                }
            }
            None if e.part.kind == Kind::PoweredShaft => {
                let e = c.parts.get_mut(&s).unwrap();
                e.st.engine = 0.0;
                e.st.engine_dir = 0;
                set_kind(c, s, Kind::Shaft);
                c.dirty.insert(s);
            }
            None => {}
        }
    }
}

/// `PoweredShaftBlock.getEquivalent` and back: the shaft's block changes, its way stays.
fn set_kind(c: &mut Create, k: Key, kind: Kind) {
    let part = Part::new(kind, c.parts[&k].part.orient);
    if server::set_block(state::block_pos(&k), &crate::blocks::block_id(part)).is_ok() {
        c.parts.get_mut(&k).unwrap().part = part;
        state::save(&k, part, &c.parts[&k].st);
        c.dirty.insert(k);
    }
}

fn hash(k: &Key) -> u64 {
    (k.1.x as u64).wrapping_mul(7).wrapping_add(k.1.z as u64)
}

/// A block changed: engines come and go.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    if world::id(old) == ENGINE && world::id(new) != ENGINE {
        c.engines.remove(&k);
        crate::processing::delete_thing(&k);
    }
    if world::id(new) == ENGINE && world::id(old) != ENGINE {
        c.engines.insert(k);
        crate::processing::save_thing(&k, "engine", String::new());
    }
}

/// What goggles show on a boiler (`BoilerData.addToGoggleTooltip`).
pub fn describe_boiler(c: &Create, tank: &Key) -> Option<String> {
    let b = c.boilers.get(tank).filter(|b| b.engines + b.whistles > 0)?;
    let size = c.tanks.get(tank).map(|t| t.width * t.width * t.height).unwrap_or(0);
    let level = b.level(size);
    let status = if b.is_passive(size) {
        "passive".to_string()
    } else if level == 0 {
        "idle".to_string()
    } else if level == 18 {
        "max".to_string()
    } else {
        format!("level {level}")
    };
    let heat = if b.passive { 1 } else { b.active_heat };
    let su = b.efficiency(size) * 16.0 * level.max(b.engines as i32) as f32 * ENGINE_CAPACITY;
    Some(format!(
        "§6Boiler§7: §a{status} §7| size {} water {} heat {} §7| water in §f{} mB/t §7| §b{} SU §7from {} engine{}",
        Boiler::for_size(size),
        b.for_water(),
        heat,
        b.supply,
        su.round(),
        b.engines,
        if b.engines == 1 { "" } else { "s" }
    ))
}

pub fn describe_engine(c: &Create, k: &Key) -> Option<String> {
    if !c.engines.contains(k) {
        return None;
    }
    let Some((tank, out)) = engine_tank(c, k) else { return Some("§6Steam Engine§7: §cnot on a fluid tank".into()) };
    let shaft = engine_shaft(c, k, out).map(|s| format!("drives the shaft at {} {} {}", s.1.x, s.1.y, s.1.z)).unwrap_or_else(|| "§cno shaft two blocks out".into());
    Some(format!("§6Steam Engine§7: {shaft} §7| {}", describe_boiler(c, &tank).unwrap_or_default()))
}

pub fn load(c: &mut Create, k: Key) {
    c.engines.insert(k);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boiler_levels() {
        // One kindled burner, a 2x2x2 tank (level 2 by size), 20 mB/t of water: level 1.
        let b = Boiler { supply: 20.0, engines: 1, active_heat: 1, ..Boiler::default() };
        assert_eq!(b.level(8), 1);
        assert_eq!(b.efficiency(8), 1.0);
        // Three engines on that level-1 boiler share it.
        let b3 = Boiler { engines: 3, ..b.clone() };
        assert!((b3.efficiency(8) - 1.0 / 3.0).abs() < 1e-6);
        // No water, no power.
        assert_eq!(Boiler { supply: 0.0, ..b.clone() }.efficiency(8), 0.0);
        // Passive heat: an eighth per engine.
        let p = Boiler { supply: 10.0, engines: 2, passive: true, active_heat: 0, ..Boiler::default() };
        assert_eq!(p.efficiency(4), 1.0 / 16.0);
        assert_eq!(speed_modifier(1.0), 4.0);
        assert_eq!(speed_modifier(0.125), 1.0);
        assert_eq!(speed_modifier(0.5), 3.0);
    }
}
