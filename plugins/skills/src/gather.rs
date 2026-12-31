//! Mining, Excavation, Woodcutting and Herbalism.

use crate::data::{Ability, Perk, Skill, chance};
use crate::items::{self, Tool, base, is_leaf, is_log, prop, tool};
use crate::plugin::Skills;
use crate::treasure;
use crate::util::{drop_at, is, same_pos, sound, spawn_drops, wear_hand};
use crate::xp;
use flint_plugin::prelude::*;
use std::collections::{HashSet, VecDeque};

/// A block a player just broke whose drops count more than once: the items that appear
/// in it right after are its drops.
struct Bonus {
    pos: BlockPos,
    extra: u32,
    until: u64,
}

/// A tree on its way down, a few blocks each tick.
struct Falling {
    player: i32,
    logs: VecDeque<BlockPos>,
    leaves: VecDeque<BlockPos>,
}

struct Replant {
    at: BlockPos,
    block: String,
    /// What was there, so nothing else is overwritten.
    due: u64,
}

#[derive(Default)]
pub struct State {
    bonus: Option<Bonus>,
    falling: Vec<Falling>,
    replants: Vec<Replant>,
    /// Hunger to add once a meal is down: (player, points, when).
    meals: Vec<(i32, u8, u64)>,
    /// Blasts of a player's own: (player, until when), for Demolitions Expertise.
    pub blasts: Vec<(i32, u64)>,
}

/// Blocks of a tree that come down in one tick.
const FALL_PER_TICK: usize = 24;
/// How far away TNT can be set off.
const FUSE_RANGE: f64 = 64.0;

fn around(p: BlockPos) -> impl Iterator<Item = BlockPos> {
    (-1..=1).flat_map(move |y| (-1..=1).flat_map(move |x| (-1..=1).map(move |z| (x, y, z)))).filter(|o| *o != (0, 0, 0)).map(move |(x, y, z)| p.offset(x, y, z))
}

impl Skills {
    /// A player broke a block.
    pub fn broke(&mut self, p: &Player, pos: BlockPos, state: &str) {
        self.gather.bonus = None;
        let natural = !self.placed.take(pos);
        let held = p.held_item.as_ref();
        let t = tool(held.map(|i| i.id.as_str()));
        let b = base(state);
        if t == Tool::Axe && is_leaf(b) && self.rank(p.id, Perk::LeafBlower) > 0 {
            self.blow_leaves(p, pos);
        }
        if t == Tool::Sword && natural {
            self.hylian_luck(p, pos, b);
        }
        let Some(y) = xp::block(state) else { return };
        let fits = match y.skill {
            Skill::Mining => t == Tool::Pickaxe && items::tier(&held.unwrap().id) >= y.tier,
            Skill::Woodcutting => t == Tool::Axe,
            Skill::Excavation => t == Tool::Shovel,
            _ => true,
        };
        if !fits || !self.may(p.id, y.skill) {
            return;
        }
        // The first block broken with a readied tool starts its ability.
        let ability = match y.skill {
            Skill::Mining => Some(Ability::SuperBreaker),
            Skill::Excavation => Some(Ability::GigaDrill),
            Skill::Herbalism => Some(Ability::GreenTerra),
            Skill::Woodcutting => Some(Ability::TreeFeller),
            _ => None,
        };
        // Tree Feller must not be spent on a log someone put there.
        let on = ability.is_some_and(|a| (a != Ability::TreeFeller || natural) && self.trigger(p, a));
        if !natural {
            return;
        }
        match y.skill {
            Skill::Mining => {
                self.earn(p, Skill::Mining, y.xp);
                self.bonus_drops(p, pos, &y, on, Perk::MineDoubleDrops, Perk::MotherLode);
            }
            Skill::Excavation => {
                self.dig(p, pos, state, y.xp, on);
                if on {
                    self.giga_drill(p, pos);
                }
            }
            Skill::Woodcutting => {
                self.earn(p, Skill::Woodcutting, y.xp);
                self.bonus_drops(p, pos, &y, false, Perk::HarvestLumber, Perk::CleanCuts);
                if on {
                    self.fell(p, pos);
                }
            }
            _ => self.harvest(p, pos, state, &y, on),
        }
    }

    /// Double (and triple) drops of the block a player is breaking.
    fn bonus_drops(&mut self, p: &Player, pos: BlockPos, y: &xp::Yield, ability: bool, double: Perk, triple: Perk) {
        if !y.doubles {
            return;
        }
        let extra = self.extra_drops(p.id, ability, double, triple);
        if extra > 0 {
            self.gather.bonus = Some(Bonus { pos, extra, until: self.now + 1 });
        }
    }

    fn extra_drops(&mut self, id: i32, ability: bool, double: Perk, triple: Perk) -> u32 {
        if self.roll(id, triple) {
            2
        } else if self.roll(id, double) {
            // An ability makes twice as much into three times as much.
            if ability { 2 } else { 1 }
        } else {
            0
        }
    }

    /// An item came into the world: more of the same, if it is a drop that counts double.
    pub fn item_appeared(&mut self, e: &Entity) {
        let Some(b) = &self.gather.bonus else { return };
        if self.now > b.until {
            self.gather.bonus = None;
            return;
        }
        if same_pos(e.location.block(), b.pos) {
            if let Some(item) = &e.item {
                for _ in 0..b.extra {
                    let _ = server::drop_item(item, e.location);
                }
            }
        }
    }

    // ----- Excavation -----

    fn dig(&mut self, p: &Player, pos: BlockPos, state: &str, xp: f64, ability: bool) {
        self.earn(p, Skill::Excavation, if ability { xp * 3.0 } else { xp });
        let rank = self.rank(p.id, Perk::Archaeology) as u8;
        let tries = if ability { 3 } else { 1 };
        let mut orbs = 0;
        for f in treasure::ground(state).iter().filter(|f| f.rank <= rank) {
            for _ in 0..tries {
                if self.rng.hits(f.chance) {
                    let n = self.rng.range(f.count.0 as u32, f.count.1 as u32) as u8;
                    drop_at(pos, f.item, n);
                    self.earn(p, Skill::Excavation, f.xp);
                    // Better archaeologists learn something from each find.
                    orbs += rank as i32;
                    break;
                }
            }
        }
        if orbs > 0 {
            server::give_experience(p.id, orbs);
        }
    }

    /// The other eight blocks of the 3x3 the player is facing.
    fn giga_drill(&mut self, p: &Player, pos: BlockPos) {
        let l = p.location;
        let (yaw, pitch) = (l.yaw.rem_euclid(360.0), l.pitch);
        // The two directions of the plane they look at.
        let plane: [(i32, i32, i32); 2] = if pitch.abs() > 45.0 {
            [(1, 0, 0), (0, 0, 1)]
        } else if (45.0..135.0).contains(&yaw) || (225.0..315.0).contains(&yaw) {
            [(0, 1, 0), (0, 0, 1)]
        } else {
            [(1, 0, 0), (0, 1, 0)]
        };
        let mut broken = 0;
        for a in -1..=1 {
            for b in -1..=1 {
                if (a, b) == (0, 0) {
                    continue;
                }
                let (u, v) = (plane[0], plane[1]);
                let at = pos.offset(u.0 * a + v.0 * b, u.1 * a + v.1 * b, u.2 * a + v.2 * b);
                let state = server::get_block(at);
                let Some(y) = xp::block(&state).filter(|y| y.skill == Skill::Excavation) else { continue };
                if !self.allowed(p, at, &state) {
                    continue;
                }
                let natural = !self.placed.take(at);
                spawn_drops(at, p.held_item.as_ref(), 1);
                server::break_block(at, false);
                broken += 1;
                if natural {
                    self.dig(p, at, &state, y.xp, true);
                }
            }
        }
        wear_hand(p, broken, &mut self.rng);
    }

    /// Whether the player may break a block that comes down along with the one they broke.
    /// Adventure players may only break what the game lets them.
    fn allowed(&self, p: &Player, at: BlockPos, _state: &str) -> bool {
        p.game_mode == GameMode::Survival && server::is_loaded(at) && claims::player(&p.uuid, at)
    }

    // ----- Woodcutting -----

    /// Collects the tree a log belongs to: logs that touch, and the leaves around them.
    fn fell(&mut self, p: &Player, start: BlockPos) {
        let max = self.cfg.tree_max;
        let kind = base(&server::get_block(start)).trim_start_matches("stripped_").to_string();
        let mut seen: HashSet<(i32, i32, i32)> = HashSet::from([(start.x, start.y, start.z)]);
        let mut queue = VecDeque::from([start]);
        let (mut logs, mut leaves) = (Vec::new(), Vec::new());
        let mut wild = false;
        while let Some(at) = queue.pop_front() {
            for n in around(at) {
                // Down the trunk, but not into the neighbour's forest.
                if (n.x - start.x).abs() > 16 || (n.z - start.z).abs() > 16 || !seen.insert((n.x, n.y, n.z)) {
                    continue;
                }
                let state = server::get_block(n);
                let b = base(&state);
                if is_log(b) && family(b) == family(&kind) && !self.placed.has(n) {
                    // (Nor onto somebody's land.)
                    if !self.allowed(p, n, &state) {
                        continue;
                    }
                    logs.push(n);
                    queue.push_back(n);
                } else if is_leaf(b) {
                    // Leaves players put there stay for good: they are no sign of a tree.
                    if prop(&state, "persistent") != Some("true") && self.allowed(p, n, &state) {
                        wild = true;
                        leaves.push(n);
                    }
                }
            }
            if logs.len() + leaves.len() >= max {
                p.send_message("§cThis tree is too big to fell at once: part of it stays.");
                break;
            }
        }
        if !wild || logs.is_empty() {
            return;
        }
        logs.truncate(max);
        let can = wear_hand(p, logs.len() as u32, &mut self.rng) as usize;
        if can < logs.len() {
            p.send_message("§cYour axe is too worn to fell the whole tree.");
            logs.truncate(can);
        }
        // From the bottom up, as a tree comes down.
        logs.sort_by_key(|l| l.y);
        self.gather.falling.push(Falling { player: p.id, logs: logs.into(), leaves: leaves.into() });
    }

    fn fall_tick(&mut self) {
        let mut trees = std::mem::take(&mut self.gather.falling);
        for t in &mut trees {
            let Some(p) = server::get_player(t.player) else {
                t.logs.clear();
                t.leaves.clear();
                continue;
            };
            let mut budget = FALL_PER_TICK;
            while budget > 0 {
                let Some(at) = t.logs.pop_front() else { break };
                budget -= 1;
                let state = server::get_block(at);
                let Some(y) = xp::block(&state).filter(|y| y.skill == Skill::Woodcutting) else { continue };
                let extra = self.extra_drops(p.id, false, Perk::HarvestLumber, Perk::CleanCuts);
                spawn_drops(at, p.held_item.as_ref(), 1 + extra);
                server::break_block(at, false);
                self.earn(&p, Skill::Woodcutting, y.xp);
            }
            let knock = self.rank(p.id, Perk::KnockOnWood);
            while budget > 0 {
                let Some(at) = t.leaves.pop_front() else { break };
                budget -= 1;
                if !is_leaf(base(&server::get_block(at))) {
                    continue;
                }
                // Without Knock on Wood nine in ten leaves leave nothing.
                let drops = knock > 0 || self.rng.hits(0.1);
                server::break_block(at, drops);
                if knock > 1 && self.rng.hits(0.1) {
                    server::give_experience(p.id, 1);
                }
            }
        }
        trees.retain(|t| !t.logs.is_empty() || !t.leaves.is_empty());
        trees.append(&mut self.gather.falling);
        self.gather.falling = trees;
    }

    fn blow_leaves(&mut self, p: &Player, pos: BlockPos) {
        for n in around(pos) {
            let state = server::get_block(n);
            if is_leaf(base(&state)) && prop(&state, "persistent") == Some("false") && self.allowed(p, n, &state) {
                server::break_block(n, true);
            }
        }
    }

    // ----- Herbalism -----

    fn harvest(&mut self, p: &Player, pos: BlockPos, state: &str, y: &xp::Yield, terra: bool) {
        let b = base(state);
        let mut total = y.xp;
        // The rest of the column falls with it.
        if let Some(way) = xp::column(b) {
            let mut at = pos.offset(0, way, 0);
            for _ in 0..64 {
                let s = server::get_block(at);
                if !xp::same_column(base(&s), b) {
                    break;
                }
                if !self.placed.take(at) {
                    total += y.xp;
                    let extra = self.extra_drops(p.id, terra, Perk::HerbDoubleDrops, Perk::VerdantBounty);
                    spawn_drops(at, None, extra);
                }
                at = at.offset(0, way, 0);
            }
        }
        self.earn(p, Skill::Herbalism, total);
        self.bonus_drops(p, pos, y, terra, Perk::HerbDoubleDrops, Perk::VerdantBounty);
        self.replant(p, pos, state, terra);
    }

    /// Green Thumb: the crop stands again, for one seed.
    fn replant(&mut self, p: &Player, pos: BlockPos, state: &str, terra: bool) {
        let b = base(state);
        let seed = match b {
            "wheat" => "wheat_seeds",
            "carrots" => "carrot",
            "potatoes" => "potato",
            "beetroots" => "beetroot_seeds",
            "nether_wart" => "nether_wart",
            "cocoa" => "cocoa_beans",
            _ => return,
        };
        let rank = self.rank(p.id, Perk::GreenThumb);
        if rank == 0 && !terra {
            return;
        }
        if !terra && !self.roll(p.id, Perk::GreenThumb) {
            return;
        }
        if server::take_item(p.id, &format!("minecraft:{seed}"), 1) == 0 {
            return;
        }
        let ripe = xp::ripe_age(b).unwrap_or(1);
        // Higher ranks give it a head start, but it never comes back ripe.
        let age = ((rank + terra as usize) as u8 * ripe / 6).min(ripe - 1);
        let block = match prop(state, "facing") {
            Some(f) => format!("minecraft:{b}[age={age},facing={f}]"),
            None => format!("minecraft:{b}[age={age}]"),
        };
        self.gather.replants.push(Replant { at: pos, block, due: self.now + 2 });
    }

    fn hylian_luck(&mut self, p: &Player, pos: BlockPos, b: &str) {
        let grass = matches!(b, "short_grass" | "tall_grass" | "fern" | "large_fern" | "dead_bush" | "bush" | "short_dry_grass" | "tall_dry_grass")
            || matches!(b, "dandelion" | "poppy" | "blue_orchid" | "allium" | "azure_bluet" | "oxeye_daisy" | "cornflower" | "lily_of_the_valley")
            || b.ends_with("_tulip");
        if !grass || !self.roll(p.id, Perk::HylianLuck) {
            return;
        }
        let mut pick = self.rng.float() * treasure::GRASS.iter().map(|f| f.chance).sum::<f32>();
        for f in treasure::GRASS {
            pick -= f.chance;
            if pick <= 0.0 {
                let n = self.rng.range(f.count.0 as u32, f.count.1 as u32) as u8;
                drop_at(pos, f.item, n);
                p.send_action_bar("§aLuck is with you today!");
                return;
            }
        }
    }

    /// Right-clicks on blocks: moss, mycelium, berries, cracks. True when it was one.
    pub fn gather_click(&mut self, p: &Player, item: Option<&ItemStack>, t: Tool, at: BlockPos, state: &str) -> bool {
        let b = base(state);
        let held = item.map(|i| base(&i.id));
        if held == Some("wheat_seeds") {
            let mossy = match b {
                "cobblestone" => "mossy_cobblestone",
                "cobblestone_wall" => "mossy_cobblestone_wall",
                "stone_bricks" => "mossy_stone_bricks",
                "dirt" => "grass_block",
                _ => return false,
            };
            if self.rank(p.id, Perk::GreenThumb) == 0 {
                return false;
            }
            server::take_item(p.id, "minecraft:wheat_seeds", 1);
            if self.roll(p.id, Perk::GreenThumb) {
                let _ = server::set_block(at, &state.replacen(b, mossy, 1));
                let _ = server::spawn_particle("minecraft:happy_villager", at.center(), 8, Vec3::new(0.5, 0.5, 0.5), 0.0, None);
            } else {
                p.send_action_bar("§7The seeds do not take.");
            }
            return true;
        }
        if matches!(held, Some("brown_mushroom" | "red_mushroom")) && matches!(b, "dirt" | "grass_block" | "coarse_dirt") {
            if self.rank(p.id, Perk::ShroomThumb) == 0 || !p.sneaking {
                return false;
            }
            let inv = server::inventory(p.id);
            if !["brown_mushroom", "red_mushroom"].iter().all(|m| inv.iter().any(|s| is(s, m))) {
                p.send_action_bar("§7You need a brown and a red mushroom.");
                return true;
            }
            for m in ["minecraft:brown_mushroom", "minecraft:red_mushroom"] {
                server::take_item(p.id, m, 1);
            }
            if self.roll(p.id, Perk::ShroomThumb) {
                let _ = server::set_block(at, "minecraft:mycelium");
            } else {
                p.send_action_bar("§7The spores do not take.");
            }
            return true;
        }
        if b == "sweet_berry_bush" && prop(state, "age").is_some_and(|a| a >= "2") || b.starts_with("cave_vines") && prop(state, "berries") == Some("true") {
            // Picking berries: the bush is bare again right after.
            // (Sneaking with something in hand uses that, not the bush.)
            if self.may(p.id, Skill::Herbalism) && held != Some("bone_meal") && !(p.sneaking && item.is_some()) {
                self.earn(p, Skill::Herbalism, if b == "sweet_berry_bush" { 30.0 } else { 25.0 });
                if self.roll(p.id, Perk::HerbDoubleDrops) {
                    drop_at(at, if b == "sweet_berry_bush" { "sweet_berries" } else { "glow_berries" }, 1);
                }
            }
            return false;
        }
        if t == Tool::Fist && self.active(p.id, Ability::Berserk) {
            let cracked = match b {
                "stone_bricks" => "cracked_stone_bricks",
                "infested_stone_bricks" => "infested_cracked_stone_bricks",
                "deepslate_bricks" => "cracked_deepslate_bricks",
                "deepslate_tiles" => "cracked_deepslate_tiles",
                "nether_bricks" => "cracked_nether_bricks",
                "polished_blackstone_bricks" => "cracked_polished_blackstone_bricks",
                _ => return false,
            };
            if self.rank(p.id, Perk::BlockCracker) > 0 {
                let _ = server::set_block(at, &format!("minecraft:{cracked}"));
                server::play_sound("minecraft:block.stone.break", at.center(), 1.0, 0.8, None);
                return true;
            }
        }
        false
    }

    /// Food fills more: the bonus follows once the game has counted the meal.
    pub fn ate(&mut self, p: &Player, item: &ItemStack) {
        let perk = match base(&item.id) {
            "cod" | "salmon" | "tropical_fish" | "cooked_cod" | "cooked_salmon" => Perk::FishermansDiet,
            "bread" | "cookie" | "melon_slice" | "mushroom_stew" | "carrot" | "golden_carrot" | "potato" | "baked_potato" | "poisonous_potato" | "beetroot" | "beetroot_soup"
            | "pumpkin_pie" | "apple" | "sweet_berries" | "glow_berries" | "dried_kelp" | "chorus_fruit" => Perk::FarmersDiet,
            _ => return,
        };
        let r = self.rank(p.id, perk) as u8;
        if r > 0 {
            self.gather.meals.push((p.id, r, self.now + 1));
        }
    }

    // ----- Mining -----

    /// Blast Mining: a sneaking player uses a pickaxe (or flint and steel) while looking at
    /// TNT, near or far. True when it went off.
    pub fn detonate(&mut self, p: &Player, t: Tool, held: Option<&str>) -> bool {
        if !p.sneaking || t != Tool::Pickaxe && held.map(base) != Some("flint_and_steel") || !self.can_use(p.id, Ability::BlastMining) {
            return false;
        }
        let Some(tnt) = look_at(p, FUSE_RANGE, |s| base(s) == "tnt").filter(|at| self.allowed(p, *at, "tnt")) else { return false };
        let left = self.cooldown_left(p.id, Ability::BlastMining);
        if left > 0 {
            p.send_action_bar(&format!("§cBlast Mining on cooldown: §e{left}s"));
            return true;
        }
        self.start_cooldown(p.id, Ability::BlastMining);
        crate::advancements::used(p, Ability::BlastMining);
        let rank = self.rank(p.id, Perk::BlastMining);
        let power = 4.0 + self.rank(p.id, Perk::BiggerBombs) as f32;
        p.send_message("§a§lBOOM!");
        let _ = server::set_block(tnt, "minecraft:air");
        self.placed.take(tnt);
        self.blast_ores(p, tnt, power, rank);
        self.gather.blasts.push((p.id, self.now + 5));
        server::explode(tnt.center(), power, false, true);
        true
    }

    /// The stone and ore the blast will reach: experience for all of it, and more drops
    /// from the ores.
    fn blast_ores(&mut self, p: &Player, at: BlockPos, power: f32, rank: usize) {
        // About as far as an explosion of this power digs in stone.
        let r = (power * 0.6).round() as i32;
        let pick = ItemStack::new("minecraft:netherite_pickaxe", 1);
        let mut xp_sum = 0.0;
        for x in -r..=r {
            for y in -r..=r {
                for z in -r..=r {
                    if x * x + y * y + z * z > r * r {
                        continue;
                    }
                    let n = at.offset(x, y, z);
                    let state = server::get_block(n);
                    let Some(yld) = xp::block(&state).filter(|y| y.skill == Skill::Mining) else { continue };
                    if self.placed.has(n) || server::block_hardness(&state).is_none_or(|h| !(0.0..50.0).contains(&h)) {
                        continue;
                    }
                    xp_sum += yld.xp;
                    if base(&state).ends_with("_ore") {
                        // Up to three times as much at the top rank.
                        let extra = rank as f32 * 0.25;
                        let n_extra = extra as u32 + self.rng.hits(extra.fract()) as u32;
                        spawn_drops(n, Some(&pick), n_extra);
                    }
                }
            }
        }
        self.earn(p, Skill::Mining, xp_sum);
    }

    // ----- the world -----

    pub fn changed(&mut self, pos: BlockPos, old: &str, new: &str, cause: BlockCause) {
        let (o, n) = (base(old), base(new));
        if o == n {
            return;
        }
        match cause {
            // Stone made by lava and water can be made forever.
            BlockCause::Fluid if matches!(n, "stone" | "cobblestone" | "obsidian" | "basalt") => self.placed.add(pos),
            // `on_piston` moves marks.
            BlockCause::Piston => {}
            // Sand and gravel that fell somewhere: whoever stacked it up knew it would.
            BlockCause::Entity if xp::tracked(new) => self.placed.add(pos),
            // Gone: the mark goes too. A block that turned into another one keeps it. (What
            // a player puts down is told here as well, right after it got its mark.)
            _ if matches!(n, "air" | "water" | "cave_air") => {
                // This is told at the end of the tick: what stands there by then has a mark of its own.
                if self.placed.has(pos) && matches!(base(&server::get_block(pos)), "air" | "water" | "cave_air") {
                    self.placed.take(pos);
                }
            }
            _ => {}
        }
    }

    pub fn gather_tick(&mut self) {
        if !self.gather.falling.is_empty() {
            self.fall_tick();
        }
        let now = self.now;
        if !self.gather.replants.is_empty() {
            let due: Vec<Replant> = {
                let (due, later) = std::mem::take(&mut self.gather.replants).into_iter().partition(|r| r.due <= now);
                self.gather.replants = later;
                due
            };
            for r in due {
                if base(&server::get_block(r.at)) == "air" {
                    let _ = server::set_block(r.at, &r.block);
                }
            }
        }
        if !self.gather.meals.is_empty() {
            let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.gather.meals).into_iter().partition(|m| m.2 <= now);
            self.gather.meals = later;
            for (id, points, _) in due {
                if let Some(p) = server::get_player(id) {
                    server::set_food(id, (p.food + points).min(20));
                }
            }
        }
        self.gather.blasts.retain(|b| b.1 > now);
    }

    /// The chance of twice the drops, for the skill's page.
    pub fn drop_chances(&self, id: i32, double: Perk, triple: Perk) -> (f32, f32) {
        let l = self.level(id, double.info().skill);
        (chance(double, l), chance(triple, l))
    }

    pub fn ding(&self, p: &Player) {
        sound(p, "minecraft:entity.experience_orb.pickup", 0.5, 1.4);
    }
}

/// Log kinds that make one tree: `oak_log` and `oak_wood`; mangroves have roots.
fn family(b: &str) -> &str {
    let b = b.trim_start_matches("stripped_");
    if b.contains("mangrove") {
        return "mangrove";
    }
    for end in ["_log", "_wood", "_stem", "_hyphae"] {
        if let Some(f) = b.strip_suffix(end) {
            return f;
        }
    }
    b
}

/// The first block a player looks at within `range` that is not see-through, if it `fits`.
pub fn look_at(p: &Player, range: f64, fits: impl Fn(&str) -> bool) -> Option<BlockPos> {
    let l = p.location;
    let (yaw, pitch) = ((l.yaw as f64).to_radians(), (l.pitch as f64).to_radians());
    let dir = (-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos());
    let eye = l.offset(0.0, if p.sneaking { 1.27 } else { 1.62 }, 0.0);
    let mut last = None;
    let mut d = 0.0;
    while d < range {
        let at = eye.offset(dir.0 * d, dir.1 * d, dir.2 * d).block();
        d += 0.2;
        if last.is_some_and(|x| same_pos(x, at)) {
            continue;
        }
        last = Some(at);
        let s = server::get_block(at);
        if fits(&s) {
            return Some(at);
        }
        let b = base(&s);
        let clear = b == "air" || b == "cave_air" || b == "water" || b.contains("glass") || server::block_hardness(&s) == Some(0.0);
        if !clear {
            return None;
        }
    }
    None
}

/// Plants and snow that water washes away, of what `xp::tracked` knows.
const WASHED: [&str; 59] = [
    "allium", "azure_bluet", "bamboo", "blue_orchid", "brown_mushroom", "bush", "cactus", "cactus_flower",
    "chorus_flower", "chorus_plant", "closed_eyeblossom", "cornflower", "crimson_fungus", "crimson_roots",
    "dandelion", "dead_bush", "fern", "firefly_bush", "glow_lichen", "hanging_roots", "kelp", "kelp_plant",
    "large_fern", "lilac", "lily_of_the_valley", "lily_pad", "nether_sprouts", "open_eyeblossom", "orange_tulip",
    "oxeye_daisy", "peony", "pink_petals", "pink_tulip", "poppy", "red_mushroom", "red_tulip", "rose_bush",
    "sea_pickle", "seagrass", "short_dry_grass", "short_grass", "snow", "spore_blossom", "sugar_cane", "sunflower",
    "tall_dry_grass", "tall_grass", "tall_seagrass", "torchflower", "twisting_vines", "twisting_vines_plant", "vine",
    "warped_fungus", "warped_roots", "weeping_vines", "weeping_vines_plant", "white_tulip", "wildflowers",
    "wither_rose",
];

/// The changes of blocks that `changed` does something with. All others Flint need not send. It tells of these at the
/// end of the tick, so that it can work them out on several cores at once.
pub fn heard() -> Vec<ChangeRule> {
    let ids = |l: &[&str]| l.iter().map(|s| format!("minecraft:{s}")).collect::<Vec<_>>();
    let rule = |before: &[&str], after: &[&str], causes: &[BlockCause]| {
        ChangeRule::before(ids(before)).into_one_of(ids(after)).caused_by(causes.iter().copied()).afterwards()
    };
    use BlockCause::*;
    vec![
        rule(&[], &["stone", "cobblestone", "obsidian", "basalt"], &[Fluid]),
        rule(&[], &[], &[Entity]),
        rule(&[], &["air", "water", "cave_air"], &[RandomTick, BlockTick, Explosion, Deed, Other]),
        // Water that flows into air is most of what water does, and nothing to hear of.
        rule(&WASHED, &["water"], &[Fluid]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_are_one_kind_of_wood() {
        assert_eq!(family("stripped_oak_log"), family("oak_wood"));
        assert_ne!(family("oak_log"), family("dark_oak_log"));
        assert_eq!(family("mangrove_roots"), family("mangrove_log"));
        assert_eq!(family("crimson_stem"), family("crimson_hyphae"));
    }

    #[test]
    fn what_water_washes_away_can_have_a_mark() {
        assert!(super::WASHED.iter().all(|b| crate::xp::tracked(&format!("minecraft:{b}"))));
    }
}
