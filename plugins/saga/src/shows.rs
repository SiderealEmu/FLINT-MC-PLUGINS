//! What the story speaks of, put into the world: a book that lies open, words on a wall, coats on
//! hooks, a hum from a stone (`[[show]]` in the story). Each is there for those players only
//! whose story has come to it, and the world keeps none of it.

use crate::land::{beside, facing, footing};
use crate::story::Show;
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log};
use std::collections::HashMap;

/// From how far it is seen.
const SEEN: f64 = 56.0;
/// How far a wall may be that is written on.
const WALL: f64 = 14.0;
/// How long a name takes to rise.
const RISE: u64 = 70;
/// Every how many seconds new snow is swept off.
const SWEEP: u64 = 5;
/// So far over the floor everything stands: Bedrock lights a block by where its entity is, and exactly
/// on the floor that is on the edge of a dark block.
const HAIR: f64 = 0.01;

/// Something that should be there, for one player.
pub struct Wanted {
    pub show: String,
    pub at: Location,
    pub player: String,
}

struct There {
    entities: Vec<i32>,
    /// What a click has to hit.
    grip: Option<i32>,
    at: Location,
    seen: Vec<String>,
}

#[derive(Default)]
pub struct Shows {
    here: HashMap<String, There>,
    /// Where in the world's own places it is, since somebody came there.
    pub spots: HashMap<String, Location>,
    /// How often no good place was found for something.
    tries: HashMap<String, u32>,
    rising: Vec<(u64, i32)>,
}

/// A block's name with its state as an entity's data has it.
fn state(block: &str) -> String {
    let (id, rest) = block.split_once('[').unwrap_or((block, ""));
    let props: Vec<String> = rest.trim_end_matches(']').split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| format!("{k}:\"{v}\"")).collect();
    if props.is_empty() { format!("{{id:\"{id}\"}}") } else { format!("{{id:\"{id}\",properties:{{{}}}}}", props.join(",")) }
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// The side of a block that looks the way a yaw does.
fn side(yaw: f32) -> &'static str {
    ["south", "west", "north", "east"][((yaw.rem_euclid(360.0) + 45.0) / 90.0) as usize % 4]
}

/// A place given to the right, up and to the front of something that looks along its yaw.
pub fn put(at: &Location, right: f64, up: f64, front: f64) -> Location {
    let a = (at.yaw as f64).to_radians();
    let (fx, fz) = (-a.sin(), a.cos());
    // (To its own left is to the right of whoever stands before it.)
    at.offset(fx * front + fz * right, up, fz * front - fx * right)
}

/// `minecraft:lantern 1 0 -0.5`: what it is, and where.
pub fn thing(line: &str) -> Option<(&str, [f64; 3])> {
    let mut w = line.split_whitespace();
    let id = w.next().filter(|i| i.contains(':'))?;
    let mut at = [0.0; 3];
    for k in &mut at {
        *k = w.next().map_or(Some(0.0), |n| n.parse().ok())?;
    }
    w.next().is_none().then_some((id, at))
}

/// `minecraft:block.x.y 0.5 1.2 4`: a sound, how loud, how high, and every how many seconds.
pub fn noise(line: &str) -> Option<(&str, f32, f32, u64)> {
    let w: Vec<&str> = line.split_whitespace().collect();
    let [id, loud, high, every] = w[..] else { return None };
    Some((id, loud.parse().ok()?, high.parse().ok()?, every.parse().ok().filter(|n| *n > 0)?))
}

impl Shows {
    /// Looks for where something may be, near a player who has just come to a place.
    pub fn settle(&mut self, s: &Show, p: &Player) {
        let clear = |l: &Location| self.spots.iter().all(|(id, o)| *id == s.id || o.dimension != l.dimension || o.distance(l) > 2.6);
        let hung = if s.wall.is_empty() { None } else { wall(&p.location, Some(p.id)).filter(clear) };
        let spot = hung.or_else(|| {
            let mut any = None;
            for (k, away) in [3.5, 5.0, 6.5].into_iter().flat_map(|r| (0..6).map(move |k| (k, r))) {
                let Some(mut l) = beside(&Location { yaw: p.location.yaw + k as f32 * 60.0, ..p.location }, away) else { continue };
                l.yaw = facing(&l, &p.location);
                if clear(&l) && stands(s, &l) {
                    return Some(l);
                }
                any = any.or(Some(l).filter(|l| !leafy(l)));
            }
            // Whoever goes on finds a better place. After half a minute any will do.
            let n = self.tries.entry(s.id.clone()).or_insert(0);
            *n += 1;
            any.filter(|_| *n > 10)
        });
        if let Some(l) = spot {
            self.drop(&s.id);
            self.tries.remove(&s.id);
            self.spots.insert(s.id.clone(), l);
        }
    }

    /// The same for a spot of the village or the story: on the wall nearest to it.
    pub fn hang(&mut self, s: &Show, at: Location) {
        if !self.spots.contains_key(&s.id) && server::is_loaded(at.block()) {
            self.spots.insert(s.id.clone(), wall(&at, None).unwrap_or(at));
        }
    }

    /// Or on the ground round the middle of a place, looking there.
    pub fn set_round(&mut self, s: &Show, middle: &Location, angle: f64) {
        if self.spots.contains_key(&s.id) || !server::is_loaded(middle.block()) {
            return;
        }
        let l = [7.5, 6.0, 9.0, 4.5].into_iter().find_map(|r| footing(&middle.offset(angle.sin() * r, 0.0, angle.cos() * r), 5));
        if let Some(mut l) = l {
            l.yaw = facing(&l, middle);
            self.spots.insert(s.id.clone(), l);
        }
    }

    /// Whether where it is, is near one of these.
    pub fn settled(&self, id: &str, players: &[&Player]) -> bool {
        self.spots.get(id).is_some_and(|l| players.iter().any(|p| l.dimension == p.location.dimension && l.distance(&p.location) < 90.0))
    }

    pub fn who(&self, entity: i32) -> Option<&str> {
        self.here.iter().find(|(_, t)| t.grip == Some(entity)).map(|(k, _)| k.as_str())
    }

    /// All that is up, with its place and the way it looks.
    pub fn list(&self) -> Vec<(&str, f64, f64, f64, f32)> {
        self.here.iter().map(|(k, t)| (k.as_str(), t.at.x, t.at.y, t.at.z, t.at.yaw)).collect()
    }

    fn drop(&mut self, id: &str) {
        for e in self.here.remove(id).map(|t| t.entities).unwrap_or_default() {
            server::remove_entity(e);
        }
    }

    /// Puts up what is missing and takes away what nobody is to see. Once a second.
    pub fn arrange(&mut self, wanted: Vec<Wanted>, players: &[Player], look: &dyn Fn(&str) -> Option<Show>, second: u64) {
        let mut want: HashMap<String, (Location, Vec<String>)> = HashMap::new();
        for w in wanted {
            if players.iter().any(|p| p.uuid == w.player && p.location.dimension == w.at.dimension && p.location.distance(&w.at) < SEEN) {
                want.entry(w.show).or_insert((w.at, Vec::new())).1.push(w.player);
            }
        }
        let gone: Vec<String> = self
            .here
            .iter()
            .filter(|(k, t)| want.get(*k).is_none_or(|w| w.0.distance(&t.at) > 0.1) || t.entities.iter().any(|e| server::get_entity(*e).is_none()))
            .map(|(k, _)| k.clone())
            .collect();
        for k in gone {
            self.drop(&k);
        }
        for (k, (at, mut seen)) in want {
            seen.sort();
            let Some(s) = look(&k) else { continue };
            let mut fresh = false;
            if let Some(t) = self.here.get_mut(&k) {
                if t.seen != seen {
                    for e in &t.entities {
                        let _ = server::set_seen_by(*e, Some(&seen));
                    }
                    t.seen = seen.clone();
                }
            } else {
                if !server::is_loaded(at.block()) {
                    continue;
                }
                let t = build(&s, at, &seen);
                self.here.insert(k, t);
                fresh = true;
            }
            if fresh || second.is_multiple_of(SWEEP) {
                sweep(&s, &at, &seen);
            }
            self.stir(&s, &at, players.iter().filter(|p| seen.contains(&p.uuid)), &seen, second, fresh);
        }
        let now = server::current_tick();
        self.rising.retain(|(due, e)| {
            if *due > now {
                return true;
            }
            server::remove_entity(*e);
            false
        });
    }

    /// What it does while it is there: sounds, a glow, names.
    fn stir<'a>(&mut self, s: &Show, at: &Location, near: impl Iterator<Item = &'a Player> + Clone, seen: &[String], second: u64, fresh: bool) {
        for (id, loud, high, every) in s.sound.iter().filter_map(|l| noise(l)) {
            // A whole piece of music begins with it, and not twice at a time.
            let music = every > 60;
            if second.is_multiple_of(every) || music && fresh {
                for p in near.clone() {
                    if music {
                        p.stop_sound(id);
                    }
                    server::play_sound(id, *at, loud, high, Some(p.id));
                }
            }
        }
        // What can be read shows that it can.
        let glow = if s.glow.is_empty() && !s.pages.is_empty() { "minecraft:wax_on" } else { &s.glow };
        if !glow.is_empty() {
            for p in near.clone() {
                let glow = if p.edition == Edition::Bedrock { on_bedrock(glow) } else { glow };
                let _ = server::spawn_particle(glow, at.offset(0.0, 1.1, 0.0), 3, Vec3::new(0.35, 0.3, 0.35), 0.0, Some(p.id));
            }
        }
        if !s.names.is_empty() {
            let n = &s.names[second as usize % s.names.len()];
            let a = second as f64 * 2.4;
            let from = at.offset(a.cos() * 1.6, 1.2, a.sin() * 1.6);
            let data = format!("{{text:{{text:{}}},billboard:\"center\",background:0,text_opacity:-60b,teleport_duration:{}}}", quoted(&format!("§e§o{n}")), RISE.min(59));
            if let Ok(e) = server::spawn_entity("minecraft:text_display", from, Some(&data)) {
                let _ = server::set_saved(e, false);
                let _ = server::set_seen_by(e, Some(seen));
                self.rising.push((server::current_tick() + RISE, e));
                server::teleport(e, from.offset(0.0, 3.2, 0.0));
            }
        }
    }

    pub fn clear(&mut self) {
        for k in self.here.keys().cloned().collect::<Vec<_>>() {
            self.drop(&k);
        }
        for (_, e) in self.rising.drain(..) {
            server::remove_entity(e);
        }
    }
}

/// Bedrock's own particles of these kinds take their colour from whatever block or item makes them, and are
/// black when a plugin does.
fn on_bedrock(glow: &str) -> &str {
    if matches!(glow, "minecraft:wax_on" | "minecraft:note") { "minecraft:end_rod" } else { glow }
}

/// How large a thing is at its foot.
fn width(id: &str) -> f64 {
    if ["item:", "hung:", "model:"].iter().any(|k| id.starts_with(k)) {
        return 0.6;
    }
    id.split_once('*').and_then(|(_, n)| n.parse().ok()).unwrap_or(1.0)
}

/// The blocks something this wide stands in, from its middle.
fn under(l: &Location, wide: f64) -> Vec<BlockPos> {
    // (What only touches the next block is not in it.)
    let half = wide / 2.0 - 0.05;
    let span = |v: f64| (v - half).floor() as i32..=(v + half).floor() as i32;
    let y = l.y.floor() as i32;
    span(l.x).flat_map(|x| span(l.z).map(move |z| l.dimension.block(x, y, z))).collect()
}

/// Sweeps the snow away from what stands on the ground. It would stand in it up to its knees, and
/// Bedrock draws an entity black whose place is in a block of snow, however thin.
fn sweep(s: &Show, at: &Location, seen: &[String]) {
    let mut cells: Vec<BlockPos> = Vec::new();
    for (id, [x, y, z]) in s.things.iter().filter_map(|l| thing(l)).filter(|t| t.1[1] < 1.0) {
        cells.extend(under(&put(at, x, y + HAIR, z), width(id)));
    }
    if !s.wall.is_empty() && at.y.fract() == 0.0 {
        let square = Location { yaw: (at.yaw / 90.0).round() * 90.0, ..*at };
        let wide = slab_size(s).0;
        for k in 0..wide {
            cells.extend(under(&put(&square, k as f64 - (wide - 1) as f64 / 2.0, 0.0, 0.0), 1.0));
        }
    }
    cells.sort_by_key(|c| (c.x, c.y, c.z));
    cells.dedup();
    for c in cells {
        let snow = server::is_loaded(c) && crate::land::short(&server::get_block(c)) == "snow";
        if snow && seen.iter().any(|p| claims::player(p, c)) {
            let _ = server::set_block(c, "minecraft:air");
        }
    }
}

/// How wide and how tall a slab of stone the words need.
fn slab_size(s: &Show) -> (i32, i32) {
    let size = if s.size > 0.0 { s.size } else { 1.0 };
    let long = s.wall.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f64 * 0.15 * size;
    (((long + 0.3).ceil() as i32).clamp(1, 7), ((s.wall.len() as f64 * 0.25 * size + 0.4).ceil() as i32).clamp(2, 5))
}

/// Whether it stands on the ground there with all of its width, and not in the top of a tree.
fn stands(s: &Show, l: &Location) -> bool {
    let half = if s.wall.is_empty() { 0.0 } else { (slab_size(s).0 - 1) as f64 / 2.0 };
    let at = if s.wall.is_empty() { *l } else { Location { yaw: (l.yaw / 90.0).round() * 90.0, ..*l } };
    let slab = (0..=(half * 2.0) as i32).map(|k| (k as f64 - half, 0.0));
    let low = s.things.iter().filter_map(|t| thing(t)).filter(|t| t.1[1] < 0.5).map(|t| (t.1[0], t.1[2]));
    slab.chain(low).all(|(x, z)| footing(&put(&at, x, 0.0, z), 0).is_some_and(|f| !leafy(&f)))
}

/// Whether one stands in a tree there.
fn leafy(l: &Location) -> bool {
    let id = server::get_block(l.offset(0.0, -1.0, 0.0).block());
    id.contains("leaves") || id.contains("_log")
}

/// The nearest wall round a place, at the height of the eyes: where, and which way it looks.
fn wall(from: &Location, but: Option<i32>) -> Option<Location> {
    let eyes = from.offset(0.0, 1.55, 0.0);
    let mut best: Option<(f64, Location)> = None;
    for k in 0..16 {
        let a = k as f64 * std::f64::consts::TAU / 16.0;
        let Some(h) = server::raycast(eyes, Vec3::new(a.sin(), 0.0, a.cos()), WALL, RayStops::BLOCKS, but) else { continue };
        let RayTarget::Block(b) = &h.target else { continue };
        let yaw = match b.face {
            Direction::South => 0.0,
            Direction::West => 90.0,
            Direction::North => 180.0,
            Direction::East => 270.0,
            _ => continue,
        };
        // It takes a wall, not a post: the blocks beside it are there, too.
        let solid = |dx: i32, dy: i32, dz: i32| server::get_block_info(&server::get_block(b.pos.offset(dx, dy, dz))).is_some_and(|i| i.solid);
        let (dx, dz) = if matches!(b.face, Direction::North | Direction::South) { (1, 0) } else { (0, 1) };
        if h.distance < 1.2 || server::get_block(b.pos).contains("leaves") || !solid(dx, 0, dz) || !solid(-dx, 0, -dz) || !solid(0, 1, 0) {
            continue;
        }
        if best.as_ref().is_none_or(|b| h.distance < b.0) {
            let at = Location { x: h.x, y: h.y, z: h.z, yaw, pitch: 0.0, ..*from };
            best = Some((h.distance, put(&at, 0.0, 0.0, 0.04)));
        }
    }
    best.map(|b| b.1)
}

fn build(s: &Show, mut at: Location, seen: &[String]) -> There {
    // On a wall it is as high as the eyes; on the ground it stands on a slab of stone, and blocks
    // stand square to the world.
    let slab = !s.wall.is_empty() && at.y.fract() == 0.0 && footing(&at, 0).is_some();
    if slab {
        at.yaw = (at.yaw / 90.0).round() * 90.0;
    }
    let mut t = There { entities: Vec::new(), grip: None, at, seen: seen.to_vec() };
    let mut add = |kind: &str, l: Location, data: &str| match server::spawn_entity(kind, l, Some(data)) {
        Ok(id) => {
            let _ = server::set_seen_by(id, Some(seen));
            let _ = server::set_saved(id, false);
            t.entities.push(id);
            Some(id)
        }
        Err(e) => {
            log(LogLevel::Warn, &format!("{} cannot be shown: {e}", s.id));
            None
        }
    };
    let mut own = Vec::new();
    let still = |l: Location| Location { yaw: 0.0, pitch: 0.0, ..l };
    for (id, [x, y, z]) in s.things.iter().filter_map(|l| thing(l)) {
        let l = put(&at, x, y + HAIR, z);
        if let Some(model) = id.strip_prefix("model:") {
            match server::spawn_model(model, l, ModelPose::new(0.0, at.yaw + 180.0)) {
                Ok(id) => own.push(id),
                Err(e) => log(LogLevel::Warn, &format!("{} cannot be shown: {e}", s.id)),
            }
        } else if let Some(item) = id.strip_prefix("item:") {
            // It lies flat.
            let data = format!("{{item:{{id:\"{item}\",count:1}},item_display:\"fixed\",transformation:{{translation:[0f,0.03f,0f],left_rotation:[0.7071f,0f,0f,0.7071f],scale:[0.7f,0.7f,0.7f],right_rotation:[0f,0f,0f,1f]}}}}");
            add("minecraft:item_display", l, &data);
        } else if let Some(item) = id.strip_prefix("hung:") {
            let (item, dye) = item.split_once('#').unwrap_or((item, ""));
            let dye = u32::from_str_radix(dye, 16).map_or(String::new(), |c| format!(",components:{{\"minecraft:dyed_color\":{c}}}"));
            let data = format!("{{item:{{id:\"{item}\",count:1{dye}}},item_display:\"fixed\",Rotation:[{}f,0f],transformation:{{translation:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],scale:[0.8f,0.8f,0.8f],right_rotation:[0f,0f,0f,1f]}}}}", at.yaw);
            add("minecraft:item_display", l, &data);
        } else {
            let (id, scale) = id.split_once('*').map_or((id, 1.0), |(i, n)| (i, n.parse::<f64>().unwrap_or(1.0)));
            let block = id.replace("{front}", side(at.yaw)).replace("{back}", side(at.yaw + 180.0)).replace("{along}", if matches!(side(at.yaw), "north" | "south") { "x" } else { "z" });
            let size = if scale == 1.0 { String::new() } else { format!(",transformation:{{translation:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],scale:[{scale}f,{scale}f,{scale}f],right_rotation:[0f,0f,0f,1f]}}") };
            add("minecraft:block_display", still(l.offset(-0.5 * scale, 0.0, -0.5 * scale)), &format!("{{block_state:{}{size}}}", state(&block)));
        }
    }
    if let Some([wide, up, front]) = s.ring {
        // A little askew, as somebody would draw it.
        for k in 0..28 {
            let a = k as f64 * std::f64::consts::TAU / 28.0;
            let r = wide * (1.0 + 0.05 * (a * 2.0).sin());
            let l = put(&at, a.cos() * r, up + a.sin() * r * 0.55, front + a.sin() * r * 0.8);
            add("minecraft:block_display", still(l), "{block_state:{id:\"minecraft:pearlescent_froglight\"},brightness:{sky:15,block:15},transformation:{translation:[-0.2f,0f,-0.2f],left_rotation:[0f,0f,0f,1f],scale:[0.4f,0.4f,0.4f],right_rotation:[0f,0f,0f,1f]}}");
        }
    }
    if !s.wall.is_empty() {
        let size = if s.size > 0.0 { s.size } else { 1.0 };
        let colour = if s.colour.is_empty() { "§f" } else { &s.colour };
        let words: Vec<String> = s.wall.iter().map(|l| format!("{colour}{l}")).collect();
        let high = -(words.len() as f64) * 0.125 * size;
        let data = format!(
            "{{text:{{text:{}}},billboard:\"fixed\",background:0,line_width:400,Rotation:[{}f,0f],brightness:{{sky:12,block:12}},transformation:{{translation:[0f,0f,0f],left_rotation:[0f,0f,0f,1f],scale:[{size}f,{size}f,{size}f],right_rotation:[0f,0f,0f,1f]}}}}",
            quoted(&words.join("\n")),
            at.yaw
        );
        let (wide, tall) = slab_size(s);
        if slab {
            for k in 0..wide * tall {
                let l = put(&at, (k % wide) as f64 - (wide - 1) as f64 / 2.0, (k / wide) as f64, 0.0);
                add("minecraft:block_display", still(l.offset(-0.5, 0.0, -0.5)), "{block_state:{id:\"minecraft:stone_bricks\"}}");
            }
        }
        add("minecraft:text_display", if slab { put(&at, 0.0, tall as f64 / 2.0 + high, 0.52) } else { at.offset(0.0, high, 0.0) }, &data);
    }
    if !s.pages.is_empty() {
        let l = if s.wall.is_empty() { at } else { at.offset(0.0, -0.8, 0.0) };
        t.grip = add("minecraft:interaction", still(l), "{width:1.1f,height:1.3f,response:1b}");
    }
    for id in own {
        let _ = server::set_seen_by(id, Some(seen));
        let _ = server::set_saved(id, false);
        t.entities.push(id);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read() {
        assert_eq!(thing("minecraft:lantern 1 0 -0.5"), Some(("minecraft:lantern", [1.0, 0.0, -0.5])));
        assert_eq!(thing("item:minecraft:paper"), Some(("item:minecraft:paper", [0.0; 3])));
        assert_eq!(thing("lantern 1"), None);
        assert_eq!(noise("minecraft:block.bell.use 0.5 1.2 4"), Some(("minecraft:block.bell.use", 0.5, 1.2, 4)));
        assert_eq!(noise("minecraft:block.bell.use 0.5 1.2 0"), None);
    }

    #[test]
    fn a_front_is_a_front() {
        // Yaw 0 looks south, 90 west.
        assert_eq!([0.0, 90.0, 180.0, -90.0].map(side), ["south", "west", "north", "east"]);
        let at = Location { yaw: 90.0, ..Location::in_dimension(Dimension::Overworld, 0.0, 0.0, 0.0) };
        let l = put(&at, 0.0, 0.0, 2.0);
        assert!((l.x + 2.0).abs() < 1e-6 && l.z.abs() < 1e-6);
        // Whoever stands to the west and looks east has the south on the right.
        let r = put(&at, 1.0, 0.0, 0.0);
        assert!((r.z - 1.0).abs() < 1e-6, "{r:?}");
    }

    #[test]
    fn what_stands_between_blocks_is_in_all_of_them() {
        let at = |x: f64, z: f64| Location::in_dimension(Dimension::Overworld, x, 65.01, z);
        let cells = |l: Location, wide: f64| under(&l, wide).iter().map(|c| (c.x, c.y, c.z)).collect::<Vec<_>>();
        assert_eq!(cells(at(2.5, -3.5), 1.0), [(2, 65, -4)]);
        assert_eq!(cells(at(-2.5, -4.1), 1.0), [(-3, 65, -5), (-3, 65, -4)]);
        assert_eq!(cells(at(2.5, 0.5), 0.6), [(2, 65, 0)]);
        assert_eq!([width("minecraft:barrel[facing=up]*0.8"), width("minecraft:lectern"), width("item:minecraft:paper")], [0.8, 1.0, 0.6]);
    }

    #[test]
    fn nothing_stands_in_the_floor() {
        // (There Bedrock draws it black.)
        for s in &crate::story::Story::load().unwrap().shows {
            let hung = !s.wall.is_empty();
            for (id, [_, y, _]) in s.things.iter().filter_map(|l| thing(l)) {
                assert!(hung || y >= 0.0, "{}: {id} is {y} in the ground", s.id);
            }
        }
    }

    #[test]
    fn a_state_is_written() {
        assert_eq!(state("minecraft:stone"), "{id:\"minecraft:stone\"}");
        assert_eq!(state("minecraft:lectern[facing=north,has_book=true]"), "{id:\"minecraft:lectern\",properties:{facing:\"north\",has_book:\"true\"}}");
    }
}
