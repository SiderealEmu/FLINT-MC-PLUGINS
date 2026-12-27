//! The events: whether a crop may take its next step, harvests, greenhouses, and what a click with
//! the plugin's things does.

use crate::climate::{self, Climate};
use crate::config::Config;
use crate::content::{ALMANAC, COMPOST, DISHES, SPRINKLER, WEATHER_GLASS, WITHERED};
use crate::crops::{self, CROPS, Crop, OWN, Place, Verdict, Why};
use crate::house::{self, Cells, Grid, Is, Room};
use crate::screens::Page;
use crate::sky::{Season, Sky};
use crate::soil::{self, Ground, Soil};
use crate::{ID, id_of};
use flint_plugin::prelude::*;
use flint_plugin::block_property;
use std::collections::{HashMap, HashSet};

/// The clock's beat, in ticks.
const BEAT: u32 = 10;
/// A greenhouse that is asked about is looked at again after this long, for changes nobody told of.
const LOOK_AGAIN: u64 = 1200;
/// How far around a weather glass a room may go: first this far, and if that is too little, that far.
const REACH: [[i32; 3]; 2] = [[9, 6, 9], [26, 14, 26]];
/// Sprinklers water so far to each side, so often.
const SPRINKLE: i32 = 6;
const SPRINKLE_EVERY: u64 = 200;
/// Right after the start, greenhouses may not be known yet. Nothing dies in that time.
const GRACE: u64 = 1200;
/// Of so many steps a tender crop would take in the frost, one kills it.
const DIES: u32 = 3;
const SOIL_SAVED_EVERY: u64 = 200;

/// A greenhouse, by the weather glass in it.
pub struct House {
    /// What was found the last time, and when.
    pub room: Option<Found>,
    looked: u64,
    /// The corners of what was looked at: a change in there may matter.
    from: BlockPos,
    to: BlockPos,
}

/// What a look at a room found.
pub enum Found {
    /// The cells are counted from the corner of what was looked at.
    Good { cells: Cells, warm: bool, glass: f32 },
    Leaks(BlockPos),
    TooLarge,
    /// So much of the ceiling is glass, which is too little.
    Dark(f32),
    /// The glass is there, but no daylight comes to it.
    NoSky,
}

enum Later {
    Look { house: BlockPos },
    /// Put `block` where nothing is, for one `seed` or for free.
    Plant { player: i32, at: BlockPos, seed: Option<&'static str>, block: String },
    /// A crop dies, if it is still there.
    Wither { at: BlockPos, crop: &'static Crop },
    Mark { player: i32, at: BlockPos, left: u8 },
}

pub struct Homegrown {
    pub cfg: Config,
    pub sky: Sky,
    pub ground: Ground,
    pub houses: HashMap<BlockPos, House>,
    sprinklers: HashSet<BlockPos>,
    later: Vec<(u64, Later)>,
    pub panels: panels::Panels,
    pub open: HashMap<i32, Page>,
    /// The last tick each player's click was answered: one click can arrive as several events.
    used: HashMap<i32, u64>,
    /// What kinds of blocks are to the air in a room.
    kinds: HashMap<String, (Is, bool)>,
    climates: HashMap<String, Climate>,
    started: u64,
    /// A harvest of this plugin's own is going on: where, and whether its drops were seen.
    reaping: Option<(BlockPos, bool)>,
    /// The withered plant somebody is breaking, and what it was.
    dead: Option<(BlockPos, String)>,
    /// Whether it is told of every block that somebody breaks, or of withered plants only.
    hears_breaks: bool,
    /// Whether it is told of every click, or only of those with [`ITEMS`] or on what [`clicked`] names.
    hears_clicks: bool,
}

/// What does something in the hand, whatever is clicked with it.
const ITEMS: [&str; 3] = [ALMANAC, COMPOST, "minecraft:bone_meal"];

/// The blocks that answer a click with anything, or with nothing, in the hand.
fn clicked() -> Vec<&'static str> {
    CROPS.iter().filter(|c| c.is_own()).map(|c| c.block).chain([WEATHER_GLASS]).collect()
}

fn is_air(block: &str) -> bool {
    matches!(id_of(block), "minecraft:air" | "minecraft:cave_air")
}

fn particles(kind: &str, at: Location, count: u32, spread: f64) {
    let _ = server::spawn_particle(kind, at, count, Vec3::new(spread, spread * 0.6, spread), 0.0, None);
}

fn chance(share: f32) -> bool {
    share >= 1.0 || random() < share
}

/// 0 to 1.
fn random() -> f32 {
    use std::hash::{BuildHasher, Hasher};
    // (The standard library's own random keys: one plugin, a few calls a second.)
    let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
    (n >> 40) as f32 / (1u64 << 24) as f32
}

impl Homegrown {
    fn after(&mut self, ticks: u64, what: Later) {
        self.later.push((server::current_tick() + ticks, what));
    }

    /// The greenhouse a place is in: whether there is a fire in it. Also says which ones to look at again.
    pub fn house_at(&mut self, at: BlockPos) -> Option<bool> {
        let (mut inside, mut again) = (None, Vec::new());
        for (pos, h) in &mut self.houses {
            if at.dimension != pos.dimension || at.x < h.from.x || at.x > h.to.x || at.z < h.from.z || at.z > h.to.z || at.y < h.from.y || at.y > h.to.y {
                continue;
            }
            if let Some(Found::Good { cells, warm, .. }) = &h.room
                && cells.contains([at.x - h.from.x, at.y - h.from.y, at.z - h.from.z])
            {
                inside = Some(inside.unwrap_or(false) || *warm);
            }
            let now = server::current_tick();
            if now > h.looked + LOOK_AGAIN {
                h.looked = now;
                again.push(*pos);
            }
        }
        for house in again {
            self.after(1, Later::Look { house });
        }
        inside
    }

    /// All there is to know of a place for a crop.
    pub fn place(&mut self, at: BlockPos, crop: &Crop) -> Place {
        self.place_for(at, crop, true)
    }

    /// The same, or without `all` only what [`crops::judge`] goes by: each question to the server
    /// takes its time, and this is asked at every step of every plant.
    fn place_for(&mut self, at: BlockPos, crop: &Crop, all: bool) -> Place {
        let house = self.house_at(at);
        let below = at.offset(0, -1, 0);
        let (season, climate) = if all || crops::land_matters(crop, house) {
            let biome = server::biome(at);
            (self.sky.season_in(&biome).filter(|_| self.cfg.seasons), self.climate(biome))
        } else {
            (None, Climate::Mild)
        };
        let matters = crops::matters(crop, season, house, self.sky.has_storms());
        let wet = (all || matters.wet) && {
            let ground = server::get_block(below);
            match id_of(&ground) {
                "minecraft:farmland" => block_property(&ground, "moisture").is_some_and(|m| m != "0"),
                "minecraft:mud" => true,
                _ => !crop.field,
            }
        };
        // Glass lets all the light through, but no frost and no hail.
        let open = (all || matters.open)
            && house.is_none()
            && at.light().is_some_and(|l| l.sky == 15)
            && server::highest_block(at.dimension, at.x, at.z).is_none_or(|y| y <= at.y);
        let c = at.center();
        let tired = self.cfg.tired_soil && crop.field && self.ground.knows(below);
        Place {
            season,
            climate,
            house,
            storm: if open && self.sky.has_storms() { self.sky.storm_at(dims::id(at.dimension), c.x, c.z) } else { None },
            open,
            wet,
            wear: if tired { self.ground.at(below, server::game_time()).map_or(0, |s| s.wear_for(crop.number() as u8)) } else { 0 },
        }
    }

    /// The climate of a biome. (Its name is searched for many words, so once is enough.)
    fn climate(&mut self, biome: String) -> Climate {
        *self.climates.entry(biome).or_insert_with_key(|b| climate::of(b))
    }

    pub fn judge(&mut self, at: BlockPos, crop: &Crop) -> Verdict {
        let place = self.place_for(at, crop, false);
        self.verdict(crop, &place)
    }

    pub fn verdict(&self, crop: &Crop, place: &Place) -> Verdict {
        if !crop.is_own() && !self.cfg.game_crops {
            let wear = place.wear;
            return Verdict::Grows(1.0 - 0.15 * wear as f32);
        }
        match crops::judge(crop, place) {
            Verdict::Suffers(why) if !self.cfg.frost_kills => Verdict::Rests(why),
            Verdict::Rests(Why::Climate(_)) if !self.cfg.seasons => Verdict::Grows(1.0),
            v => v,
        }
    }

    /// A crop is about to take a step by itself.
    fn may_grow(&mut self, at: BlockPos, crop: &'static Crop) -> bool {
        match self.judge(at, crop) {
            Verdict::Grows(share) => chance(share * if crop.is_own() { self.cfg.speed } else { 1.0 }),
            Verdict::Rests(_) => false,
            Verdict::Suffers(_) => {
                let now = server::current_tick();
                if now > self.started + GRACE && chance(1.0 / DIES as f32) {
                    self.after(1, Later::Wither { at, crop });
                }
                false
            }
        }
    }

    // ----- harvests -----

    /// A ripe crop was taken from a place. `seen` is whoever did it.
    fn harvested(&mut self, seen: Option<&Player>, at: BlockPos, crop: &'static Crop) -> Option<(Soil, bool)> {
        let below = at.offset(0, -1, 0);
        let on_field = crop.field && matches!(id_of(&server::get_block(below)), "minecraft:farmland" | "minecraft:mud");
        let soil = (on_field && self.cfg.tired_soil).then(|| self.ground.harvest(below, crop.number() as u8, server::game_time()));
        let Some(p) = seen else { return soil };
        if let Some((s, _)) = soil
            && s.wear >= 3
        {
            p.send_action_bar(&format!("§eThis soil is tired of {}. Plant something else, or work in compost.", crop.name.to_lowercase()));
            if s.wear >= soil::MOST {
                feats::give(p, "homegrown:tired");
            }
        }
        if crop.is_own() {
            feats::give(p, "homegrown:harvest");
            feats::step(p, "homegrown:every", crop.short());
        }
        let biome = server::biome(at);
        if self.house_at(at).is_some() && self.sky.season_in(&biome).is_some_and(|s| !crop.seasons[s as usize]) {
            feats::give(p, "homegrown:winter");
        }
        soil
    }

    /// What a harvest drops on this soil: one more fruit with compost in it, less when it is tired.
    fn weigh(drops: &mut Drops, crop: &Crop, soil: Soil, fed: bool) {
        let Some(fruit) = drops.items.iter_mut().find(|i| i.id == crop.fruit) else { return };
        if fed {
            fruit.count = fruit.count.saturating_add(1);
        } else if soil.wear >= 3 && fruit.count > 1 {
            fruit.count -= 1;
        }
    }

    /// A click on a ripe crop of ours. What bears again is picked, the others are planted anew.
    fn pick(&mut self, p: &Player, at: BlockPos, crop: &'static Crop) {
        self.reaping = Some((at, false));
        // Broken as if they did it, so that whoever guards the place or counts harvests knows.
        let broken = p.break_block(at);
        let seen = self.reaping.take().is_some_and(|r| r.1);
        if broken.is_err() {
            return;
        }
        if !seen {
            self.harvested(Some(p), at, crop);
        }
        let _ = server::swing_arm(p.id, Hand::MainHand);
        let again = crop.again;
        self.after(2, Later::Plant { player: p.id, at, seed: (!again).then_some(crop.block), block: format!("{}[age={}]", crop.block, if again { 1 } else { 0 }) });
    }

    /// Plant again what was harvested, with a seed of what dropped or of their own.
    fn plant(&self, player: i32, at: BlockPos, seed: Option<&str>, block: &str) {
        // Something kept it, or planted it already, or the ground is gone.
        if !is_air(&server::get_block(at)) || !matches!(id_of(&server::get_block(at.offset(0, -1, 0))), "minecraft:farmland" | "minecraft:mud" | "minecraft:grass_block") {
            return;
        }
        let paid = seed.is_none_or(|seed| {
            let dropped = server::entities_near(at.center(), 2.0).into_iter().find_map(|e| Some((e.id, e.item.filter(|i| i.id == seed)?)));
            match dropped {
                Some((id, stack)) if stack.count <= 1 => server::remove_entity(id),
                Some((id, mut stack)) => {
                    stack.count -= 1;
                    server::set_item_entity(id, &stack).is_ok()
                }
                None => server::take_item(player, seed, 1) == 1 || server::get_player(player).is_some_and(|p| p.game_mode == GameMode::Creative),
            }
        });
        if paid && server::set_block(at, block).is_ok() {
            server::play_sound("minecraft:item.crop.plant", at.center(), 0.7, 1.0, None);
        }
    }

    fn wither(&mut self, at: BlockPos, crop: &'static Crop) {
        if id_of(&server::get_block(at)) != crop.block {
            return;
        }
        if let Err(e) = server::set_block(at, WITHERED).and_then(|_| at.set_data("crop", crop.block)) {
            flint_plugin::warn!("a crop could not wither: {e}");
        }
        particles("minecraft:snowflake", at.center(), 6, 0.3);
    }

    /// What somebody breaks matters only while there is a greenhouse, but for withered plants.
    fn listen(&mut self) {
        let all = !self.houses.is_empty();
        if all == self.hears_breaks {
            return;
        }
        match server::hear_on("on_block_break", if all { &[] } else { &[WITHERED] }) {
            Ok(()) => self.hears_breaks = all,
            Err(e) => flint_plugin::warn!("which broken blocks matter can't be said: {e}"),
        }
    }

    /// Clicks that can't do anything are not told of. For a moment after one that did, all are:
    /// the same click may come again as another event, which is then stopped.
    fn listen_to_clicks(&mut self, all: bool) {
        if all == self.hears_clicks {
            return;
        }
        let said = if all {
            server::hear_with("on_interact", &[]).and_then(|_| server::hear_on("on_interact", &[]))
        } else {
            server::hear_with("on_interact", &ITEMS).and_then(|_| server::hear_on("on_interact", &clicked()))
        };
        match said {
            Ok(()) => self.hears_clicks = all,
            Err(e) => flint_plugin::warn!("which clicks matter can't be said: {e}"),
        }
    }

    // ----- greenhouses -----

    /// Reads the land round a weather glass and finds its room.
    fn explore(&mut self, glass: BlockPos) -> Result<(Found, BlockPos, BlockPos), String> {
        let mut last = Err("nothing was read".to_string());
        for reach in REACH {
            let (from, to) = (glass.offset(-reach[0], -4, -reach[2]), glass.offset(reach[0], reach[1], reach[2]));
            let area = BlockArea::read(from, to)?;
            let kinds = area.palette.iter().map(|b| self.kind(b)).collect();
            let snow: Vec<bool> = area.palette.iter().map(|b| id_of(b) == "minecraft:snow").collect();
            let grid = Grid { size: [area.width as i32, area.height as i32, area.depth as i32], kinds, blocks: area.blocks };
            let there = |c: [i32; 3]| from.offset(c[0], c[1], c[2]);
            let start = [reach[0], 4, reach[2]];
            let room = house::explore(&grid, start, self.cfg.greenhouse_size, |c| {
                let p = there(c);
                server::highest_block(p.dimension, p.x, p.z).is_some_and(|y| y > p.y)
            });
            // Not even daylight comes through a layer of snow, so a greenhouse keeps its glass free of it.
            let mut swept = false;
            if let Room::Closed(f) = &room
                && f.glass >= house::GLASS
            {
                for c in &f.panes {
                    let over = [c[0], c[1] + 2, c[2]];
                    if grid.id(over).is_some_and(|n| snow[n as usize]) {
                        swept |= server::set_block(there(over), "minecraft:air").is_ok();
                    }
                }
            }
            let found = match room {
                Room::TooLarge => Found::TooLarge,
                Room::Leaks(c) => Found::Leaks(there(c)),
                Room::Closed(f) if f.glass < house::GLASS => Found::Dark(f.glass),
                Room::Closed(f) if !f.panes.iter().any(|c| there(*c).light().is_some_and(|l| l.sky >= 12)) => {
                    // The light takes a moment to come back. What was known goes on until then.
                    if swept {
                        self.after(10, Later::Look { house: glass });
                        return Err("the light is coming back".into());
                    }
                    Found::NoSky
                }
                Room::Closed(f) => Found::Good { cells: f.cells, warm: f.warm, glass: f.glass },
            };
            let done = !matches!(found, Found::TooLarge);
            last = Ok((found, from, to));
            if done {
                break;
            }
        }
        last
    }

    fn kind(&mut self, block: &str) -> (Is, bool) {
        if let Some(k) = self.kinds.get(block) {
            return *k;
        }
        let is = house::by_name(block).unwrap_or_else(|| {
            let boxes: Vec<[f64; 6]> = server::block_boxes(block, BlockBoxesKind::Solid).unwrap_or_default().iter().map(|b| [b.from.x, b.from.y, b.from.z, b.to.x, b.to.y, b.to.z]).collect();
            house::by_shape(&boxes)
        });
        let k = (is, house::warms(block));
        self.kinds.insert(block.to_string(), k);
        k
    }

    /// Looks at a greenhouse, and shows the outcome on its weather glass.
    pub fn look(&mut self, glass: BlockPos) {
        let block = server::get_block(glass);
        if id_of(&block) != WEATHER_GLASS {
            if is_air(&block) {
                self.houses.remove(&glass);
            }
            return;
        }
        // (Where part of the land is not in play, what was known goes on.)
        let Ok((found, from, to)) = self.explore(glass) else { return };
        let shows = match &found {
            Found::Good { warm: true, .. } => "warm",
            Found::Good { .. } => "mild",
            _ => "nothing",
        };
        let was_good = self.houses.get(&glass).is_some_and(|h| matches!(h.room, Some(Found::Good { .. })));
        let is_good = shows != "nothing";
        let words = tell(&found);
        self.houses.insert(glass, House { room: Some(found), looked: server::current_tick(), from, to });
        if block_property(&block, "shows") != Some(shows)
            && let Err(e) = server::set_block_property(glass, "shows", shows)
        {
            flint_plugin::warn!("a weather glass can't show what it finds: {e}");
        }
        if was_good != is_good {
            for p in server::online_players().into_iter().filter(|p| p.location.dimension == glass.dimension && p.location.distance(&glass.center()) < 24.0) {
                p.send_action_bar(&words);
                if is_good {
                    feats::give(&p, "homegrown:greenhouse");
                }
            }
            if is_good {
                server::play_sound("minecraft:block.amethyst_block.chime", glass.center(), 1.0, 1.2, None);
                particles("minecraft:happy_villager", glass.center(), 12, 0.6);
            }
        }
    }

    /// Something was built or broken: greenhouses it may be part of are looked at again.
    fn stirred(&mut self, at: BlockPos) {
        if self.houses.is_empty() {
            return;
        }
        let near: Vec<BlockPos> = self
            .houses
            .iter()
            .filter(|(g, h)| g.dimension == at.dimension && at.x >= h.from.x && at.x <= h.to.x && at.z >= h.from.z && at.z <= h.to.z && at.y >= h.from.y && at.y <= h.to.y)
            .map(|(g, _)| *g)
            .collect();
        for house in near {
            if !self.later.iter().any(|(_, l)| matches!(l, Later::Look { house: h } if *h == house)) {
                self.after(10, Later::Look { house });
            }
        }
    }

    /// A click on a weather glass: how the greenhouse does, and where the air gets out.
    fn ask_glass(&mut self, p: &Player, glass: BlockPos) {
        self.look(glass);
        if let Some(House { room: Some(Found::Leaks(at)), .. }) = self.houses.get(&glass) {
            let at = *at;
            self.after(0, Later::Mark { player: p.id, at, left: 16 });
        }
        self.show(p, Page::House(glass));
    }

    // ----- water -----

    /// A sprinkler works with water beside or below it.
    fn has_water(at: BlockPos) -> bool {
        let wet = |b: &str| matches!(id_of(b), "minecraft:water" | "minecraft:water_cauldron") || block_property(b, "waterlogged") == Some("true");
        [Direction::Down, Direction::North, Direction::South, Direction::East, Direction::West].into_iter().any(|d| wet(&server::get_block(at.next(d))))
    }

    /// Those whose turn it is: each has its own place in the round, so that a hundred of them never work at once.
    fn sprinkle(&mut self, now: u64) {
        let turn = |p: &BlockPos| p.x.wrapping_mul(7).wrapping_add(p.z.wrapping_mul(3)).wrapping_add(p.y).rem_euclid((SPRINKLE_EVERY / BEAT as u64) as i32) as u64;
        let these: Vec<BlockPos> = self.sprinklers.iter().filter(|p| turn(p) == now % SPRINKLE_EVERY / BEAT as u64).copied().collect();
        for at in these {
            if !server::is_loaded(at) || !Self::has_water(at) {
                continue;
            }
            // From one above it (it may stand in a hole) to four below, for one that hangs.
            let from = at.offset(-SPRINKLE, -4, -SPRINKLE);
            let Ok(area) = BlockArea::read(from, at.offset(SPRINKLE, 1, SPRINKLE)) else { continue };
            let dry: Vec<bool> = area.palette.iter().map(|b| id_of(b) == "minecraft:farmland" && block_property(b, "moisture") != Some("7")).collect();
            for (i, _) in area.blocks.iter().enumerate().filter(|(_, b)| dry[**b as usize]) {
                let [x, y, z] = area.position(i);
                let _ = server::set_block_property(from.offset(x as i32, y as i32, z as i32), "moisture", "7");
            }
            particles("minecraft:splash", at.center().offset(0.0, 0.5, 0.0), 40, 2.5);
        }
    }

    // ----- clicks -----

    /// What a click on a block does. True when it did something.
    fn click(&mut self, p: &Player, item: Option<&ItemStack>, at: BlockPos) -> bool {
        let held = item.map_or("", |i| i.id.as_str());
        if p.sneaking && !matches!(held, ALMANAC | COMPOST | "minecraft:bone_meal") {
            return false;
        }
        let block = server::get_block(at);
        let crop = crops::find(&block);
        match held {
            ALMANAC => {
                let on = crop.or_else(|| crops::find(&server::get_block(at.offset(0, 1, 0))));
                match on {
                    Some(c) => self.show(p, Page::Crop(c.number(), Some(if crop.is_some() { at } else { at.offset(0, 1, 0) }))),
                    None if id_of(&block) == WEATHER_GLASS => self.ask_glass(p, at),
                    None => self.show(p, Page::Ours),
                }
                return true;
            }
            COMPOST => {
                let ground = if crop.is_some() { at.offset(0, -1, 0) } else { at };
                if !matches!(id_of(&server::get_block(ground)), "minecraft:farmland" | "minecraft:mud") {
                    return false;
                }
                if !self.ground.feed(ground, server::game_time()) {
                    p.send_action_bar("§7This soil has plenty of compost.");
                } else {
                    if p.game_mode != GameMode::Creative {
                        server::take_item(p.id, COMPOST, 1);
                    }
                    let _ = server::swing_arm(p.id, Hand::MainHand);
                    particles("minecraft:composter", ground.center().offset(0.0, 0.7, 0.0), 12, 0.4);
                    server::play_sound("minecraft:item.bone_meal.use", ground.center(), 1.0, 0.8, None);
                    p.send_action_bar("§aThe soil is as good as new.");
                    feats::give(p, "homegrown:compost");
                }
                return true;
            }
            "minecraft:bone_meal" => {
                let Some(c) = crop.filter(|c| !crops::is_ripe(c, &block)) else { return false };
                let Some(why) = self.judge(at, c).why() else { return false };
                p.send_action_bar(&format!("§e{}", crops::say(c, why)));
                return true;
            }
            _ => {}
        }
        if p.sneaking {
            return false;
        }
        if id_of(&block) == WEATHER_GLASS {
            self.ask_glass(p, at);
            return true;
        }
        if let Some(c) = crop.filter(|c| c.is_own() && crops::is_ripe(c, &block)) {
            self.pick(p, at, c);
            return true;
        }
        false
    }

    /// Seeds of a crop that fits the place, for whoever cuts grass.
    fn seeds_in_grass(&self, at: BlockPos) -> &'static str {
        let biome = server::biome(at);
        let (climate, season) = (climate::of(&biome), self.sky.season_in(&biome));
        let fits: Vec<&Crop> = CROPS[..OWN].iter().filter(|c| c.climates[climate as usize] || season.is_some_and(|s| c.seasons[s as usize])).collect();
        fits[(random() * fits.len() as f32) as usize % fits.len()].block
    }

    fn here(&self) {
        server::publish("homegrown:here", env!("CARGO_PKG_VERSION"));
    }
}

/// What a look at a greenhouse found, in a line.
pub fn tell(found: &Found) -> String {
    match found {
        Found::Good { warm: true, .. } => "§aThis greenhouse is closed and warm: everything grows in here.".into(),
        Found::Good { .. } => "§aThis greenhouse is closed. (Chilies and coffee want a fire in here while it is cold outside.)".into(),
        Found::Leaks(p) => format!("§eNo greenhouse: it is open at {} {} {}.", p.x, p.y, p.z),
        Found::TooLarge => "§eNo greenhouse: the room is too large, or open to a cave.".into(),
        Found::Dark(share) => format!("§eNo greenhouse yet: {:.0}% of the ceiling is glass, and it takes half.", share * 100.0),
        Found::NoSky => "§eNo greenhouse: no daylight comes through the glass.".into(),
    }
}

/// `spring` in a biome, or what the land is like where there are no seasons.
pub fn time_and_land(season: Option<Season>, climate: Climate) -> String {
    match season {
        Some(s) => s.name().to_string(),
        None => format!("{} land without seasons", climate.name()),
    }
}

impl Plugin for Homegrown {
    fn enable() -> Result<Self, String> {
        worlds::tables(&[soil::TABLE])?;
        let cfg = Config::load()?;
        let ground = Ground::load(server::game_time())?;
        server::hear_changes(&[
            // Every step a crop takes by itself.
            ChangeRule::before(CROPS.iter().map(|c| c.block)).with_turns().caused_by([BlockCause::RandomTick]),
            ChangeRule::after(["minecraft:melon", "minecraft:pumpkin"]).caused_by([BlockCause::RandomTick]),
        ])?;
        server::follow_blocks(&[WEATHER_GLASS, SPRINKLER], false)?;
        Command::new("crops").description("The farmer's almanac: what grows when and where").usage("/crops").register()?;
        server::schedule(BEAT, BEAT);
        let mut me = Homegrown {
            cfg,
            sky: Sky::default(),
            ground,
            houses: HashMap::new(),
            sprinklers: HashSet::new(),
            later: Vec::new(),
            panels: Default::default(),
            open: HashMap::new(),
            used: HashMap::new(),
            kinds: HashMap::new(),
            climates: HashMap::new(),
            started: server::current_tick(),
            reaping: None,
            dead: None,
            hears_breaks: true,
            hears_clicks: true,
        };
        me.listen();
        me.listen_to_clicks(false);
        me.here();
        server::publish("seasons:ask", "");
        server::publish("tempest:ask", "");
        server::publish("testbench:test", include_str!("../data/test_farm.toml"));
        Ok(me)
    }

    fn disable(&mut self) {
        if let Err(e) = self.ground.save() {
            flint_plugin::warn!("what the soil remembers is lost: {e}");
        }
    }

    fn content() -> Content {
        crate::content::content()
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        let read = match topic.as_str() {
            "seasons:now" => {
                if self.sky.season().is_none() {
                    self.here();
                }
                self.sky.seasons(&payload)
            }
            "tempest:storms" => self.sky.storms(&payload),
            "tempest:ask" if from != ID => {
                self.here();
                Ok(())
            }
            "testbench:tests?" => {
                server::publish("testbench:test", include_str!("../data/test_farm.toml"));
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = read {
            flint_plugin::warn!("{from} said something that can't be read: {e}");
        }
        Outcome::Allow
    }

    fn on_plugin_stop(&mut self, id: String, _why: PluginEnd) -> Outcome {
        match id.as_str() {
            "seasons" => self.sky.no_seasons(),
            "tempest" => self.sky.no_storms(),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_block_change(&mut self, pos: BlockPos, old: String, new: String, _cause: BlockCause) -> Outcome {
        let Some(crop) = crops::of_change(&old, &new) else { return Outcome::Allow };
        // A crop that goes is not one that grows.
        if is_air(&new) || id_of(&new) == "minecraft:dirt" {
            return Outcome::Allow;
        }
        Outcome::allow_if(self.may_grow(pos, crop))
    }

    fn on_block_drops(&mut self, player: Option<Player>, pos: BlockPos, block: String, mut drops: Drops) -> DropsOutcome {
        let id = id_of(&block);
        if id == WITHERED {
            // The dead plant is good for compost, and one seed is left of it.
            let Some((_, seed)) = self.dead.take().filter(|d| d.0 == pos) else { return DropsOutcome::Allow };
            drops.items.push(ItemStack::new(&seed, 1));
            return DropsOutcome::Change(drops);
        }
        if matches!(id, "minecraft:short_grass" | "minecraft:tall_grass" | "minecraft:fern" | "minecraft:large_fern") {
            let Some(p) = &player else { return DropsOutcome::Allow };
            let shears = p.held_item.as_ref().is_some_and(|i| i.id == "minecraft:shears");
            if shears || block_property(&block, "half") == Some("upper") || random() >= self.cfg.grass_seeds {
                return DropsOutcome::Allow;
            }
            drops.items.push(ItemStack::new(self.seeds_in_grass(pos), 1));
            feats::give(p, "homegrown:seeds");
            return DropsOutcome::Change(drops);
        }
        let Some(crop) = crops::find(&block).filter(|c| crops::is_ripe(c, &block)) else { return DropsOutcome::Allow };
        if let Some(r) = &mut self.reaping
            && r.0 == pos
        {
            r.1 = true;
        }
        match self.harvested(player.as_ref(), pos, crop) {
            Some((soil, fed)) => {
                Self::weigh(&mut drops, crop, soil, fed);
                DropsOutcome::Change(drops)
            }
            None => DropsOutcome::Allow,
        }
    }

    fn on_block_place(&mut self, player: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        self.stirred(pos);
        let Some(crop) = crops::find(&block) else {
            if id_of(&block) == SPRINKLER {
                feats::give(&player, "homegrown:sprinkler");
                if !Self::has_water(pos) {
                    player.send_action_bar("§eA sprinkler needs water beside or below it.");
                }
            }
            return Outcome::Allow;
        };
        if crop.is_own() && player.game_mode != GameMode::Creative && id_of(&server::get_block(pos.offset(0, -1, 0))) == "minecraft:grass_block" {
            player.send_action_bar("§eSeeds want farmland: till the ground with a hoe first.");
            return Outcome::Cancel;
        }
        if let Some(why) = self.judge(pos, crop).why() {
            player.send_action_bar(&format!("§e{}", crops::say(crop, why)));
        }
        Outcome::Allow
    }

    fn on_block_break(&mut self, _player: Player, pos: BlockPos, block: String) -> Outcome {
        if id_of(&block) == WITHERED {
            // (What it keeps is gone with it, by the time its drops are asked for.)
            self.dead = pos.data("crop").filter(|c| crops::find(c).is_some()).map(|c| (pos, c));
        }
        self.stirred(pos);
        Outcome::Allow
    }

    fn on_followed_blocks(&mut self, blocks: Vec<FollowedBlock>) -> Outcome {
        for b in blocks {
            let glass = id_of(&b.block) == WEATHER_GLASS;
            match b.news {
                BlockNews::Here if glass => {
                    self.houses.entry(b.pos).or_insert(House { room: None, looked: 0, from: b.pos, to: b.pos });
                    self.after(5, Later::Look { house: b.pos });
                }
                BlockNews::Here => _ = self.sprinklers.insert(b.pos),
                // (The rest of the greenhouse may still be in play.)
                BlockNews::Away if glass => {}
                BlockNews::Gone if glass => _ = self.houses.remove(&b.pos),
                BlockNews::Gone | BlockNews::Away => _ = self.sprinklers.remove(&b.pos),
                BlockNews::Turned => {}
            }
        }
        self.listen();
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if player.game_mode == GameMode::Spectator {
            return Outcome::Allow;
        }
        if self.used.get(&player.id).is_some_and(|t| server::current_tick() <= t + 1) {
            return Outcome::Cancel;
        }
        if hand == Hand::OffHand {
            return Outcome::Allow;
        }
        let did = match block {
            Some(at) => self.click(&player, item.as_ref(), at),
            None if item.as_ref().is_some_and(|i| i.id == ALMANAC) => {
                self.show(&player, Page::Ours);
                true
            }
            None => false,
        };
        if did {
            self.used.insert(player.id, server::current_tick());
            self.listen_to_clicks(true);
        }
        Outcome::allow_if(!did)
    }

    fn on_consume(&mut self, player: Player, item: ItemStack) -> Outcome {
        if let Some(d) = item.id.strip_prefix("homegrown:").and_then(|id| DISHES.iter().find(|d| d.id == id)) {
            feats::give(&player, "homegrown:dish");
            feats::step(&player, "homegrown:dishes", d.id);
            if d.id == "coffee" {
                feats::give(&player, "homegrown:coffee");
            }
        }
        Outcome::Allow
    }

    /// A wandering trader who is met for the first time turns out to have seeds as well.
    fn on_interact_entity(&mut self, _player: Player, entity: Entity, _hand: Hand) -> Outcome {
        if entity.kind != "minecraft:wandering_trader" || !self.cfg.trader_seeds {
            return Outcome::Allow;
        }
        let Ok(mut offers) = entity.trades() else { return Outcome::Allow };
        if offers.iter().any(|o| CROPS[..OWN].iter().any(|c| c.block == o.gives.id)) {
            return Outcome::Allow;
        }
        let first = (random() * OWN as f32) as usize;
        for n in [0, 4, 9] {
            let seeds = ItemStack::new(CROPS[(first + n) % OWN].block, 3);
            offers.push(TradeOffer::new(ItemStack::new("minecraft:emerald", 1), seeds).times(6).experience());
        }
        if let Err(e) = entity.set_trades(&offers) {
            flint_plugin::warn!("a trader could not take seeds along: {e}");
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, _args: Vec<String>) -> Outcome {
        match sender {
            CommandSender::Player(p) => self.show(&p, Page::Ours),
            _ => server::reply(&format!("{} crops, {} greenhouses in play, {}.", CROPS.len(), self.houses.len(), self.sky.season().map_or("no seasons", |s| s.name()))),
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        if let Some(press) = self.panels.clicked(&player, menu, slot) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }
    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        if let Some(press) = self.panels.closed(&player, menu) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }
    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&player, form, &response) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.panels.forget(player.id);
        self.open.remove(&player.id);
        self.used.remove(&player.id);
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        let now = server::current_tick();
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.later).into_iter().partition(|(at, _)| *at <= now);
        self.later = later;
        for (_, what) in due {
            match what {
                Later::Look { house } => self.look(house),
                Later::Plant { player, at, seed, block } => self.plant(player, at, seed, &block),
                Later::Wither { at, crop } => self.wither(at, crop),
                Later::Mark { player, at, left } => {
                    let _ = server::spawn_particle("minecraft:end_rod", at.center(), 6, Vec3::new(0.25, 0.25, 0.25), 0.0, Some(player));
                    if left > 0 {
                        self.after(10, Later::Mark { player, at, left: left - 1 });
                    }
                }
            }
        }
        self.sprinkle(now);
        self.listen();
        if self.hears_clicks && self.used.values().all(|t| now > t + 1) {
            self.listen_to_clicks(false);
        }
        if now % SOIL_SAVED_EVERY < BEAT as u64
            && let Err(e) = self.ground.save()
        {
            flint_plugin::warn!("what the soil remembers can't be saved: {e}");
        }
        Outcome::Allow
    }
}
