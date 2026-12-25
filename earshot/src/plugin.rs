//! Rooms to listen in: each plays a few sounds as the game does, then the same as the walls around
//! have them, over and over, while the players walk about.

use crate::blocks::{Stuff, stuff};
use crate::trace::{self, Kind, Land, P, Play, REACH, Room, Ways};
use flint_plugin::prelude::*;
use flint_plugin::{BlockArea, storage, warn};
use std::collections::HashMap;

/// Every recording: its sound and which one of it. (Made by tools/earshot_sounds.py.)
macro_rules! recordings {
    ($($name:literal)*) => {
        [$(
            ($name, "plain", include_bytes!(concat!("../recordings/", $name, "_plain.ogg")).as_slice()),
            ($name, "dull", include_bytes!(concat!("../recordings/", $name, "_dull.ogg")).as_slice()),
            ($name, "deep", include_bytes!(concat!("../recordings/", $name, "_deep.ogg")).as_slice()),
            ($name, "room_left", include_bytes!(concat!("../recordings/", $name, "_room_left.ogg")).as_slice()),
            ($name, "room_right", include_bytes!(concat!("../recordings/", $name, "_room_right.ogg")).as_slice()),
            ($name, "cave_left", include_bytes!(concat!("../recordings/", $name, "_cave_left.ogg")).as_slice()),
            ($name, "cave_right", include_bytes!(concat!("../recordings/", $name, "_cave_right.ogg")).as_slice()),
        )*]
    };
}
const RECORDINGS: [(&str, &str, &[u8]); 28] = recordings!("anvil" "groan" "door" "step");

/// What is played in turn, and when in the round of one way to hear it.
const ROUND: [(&str, u32); 6] = [("anvil", 10), ("groan", 60), ("door", 115), ("step", 145), ("step", 153), ("step", 161)];
/// Ticks for one way to hear it.
const HALF: u32 = 200;

/// How far round a listener blocks are read.
const SIDE: i32 = 26;
const UP: i32 = 14;

const TESTS: [&str; 2] = [include_str!("../data/wall.toml"), include_str!("../data/cave.toml")];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scene {
    Wall,
    Cave,
}

impl Scene {
    fn named(name: &str) -> Option<Scene> {
        match name {
            "wall" => Some(Scene::Wall),
            "cave" => Some(Scene::Cave),
            _ => None,
        }
    }
    /// How many blocks it goes along each way.
    fn size(self) -> [u32; 3] {
        match self {
            Scene::Wall => [15, 7, 21],
            Scene::Cave => [36, 17, 36],
        }
    }
    /// Where the sounds are made, from its corner, and where the listener begins.
    fn places(self) -> (P, P) {
        match self {
            Scene::Wall => ([4.5, 2.5, 15.5], [4.5, 1.0, 5.5]),
            Scene::Cave => ([18.5, 2.5, 20.5], [18.5, 1.0, 11.5]),
        }
    }
    fn block(self, x: u32, y: u32, z: u32) -> &'static str {
        let [w, h, d] = self.size();
        let edge = x == 0 || y == 0 || z == 0 || x == w - 1 || y == h - 1 || z == d - 1;
        let (at, _) = self.places();
        let under = [x, y, z] == [at[0] as u32, at[1] as u32 - 1, at[2] as u32];
        match self {
            _ if under => "minecraft:target",
            Scene::Wall => match () {
                // Lamps in the ceiling of both rooms.
                _ if y == h - 1 && x % 5 == 2 && z % 5 == 2 => "minecraft:sea_lantern",
                _ if edge => "minecraft:oak_planks",
                // Two blocks of stone between them, open at one side.
                _ if (10..=11).contains(&z) && !((11..=12).contains(&x) && y <= 3) => "minecraft:stone_bricks",
                _ => "minecraft:air",
            },
            Scene::Cave => match () {
                _ if y == 0 && x.is_multiple_of(6) && z.is_multiple_of(6) => "minecraft:sea_lantern",
                _ if edge => "minecraft:stone",
                // Pillars.
                _ if (x == 8 || x == 27) && (z == 8 || z == 27) => "minecraft:stone",
                _ => "minecraft:air",
            },
        }
    }
}

/// A room that stands in the world.
struct Stage {
    scene: Scene,
    corner: BlockPos,
    /// Who listens, and where they were.
    guests: Vec<(i32, Location)>,
    began: u64,
}

impl Stage {
    fn source(&self) -> Location {
        let at = self.scene.places().0;
        Location::in_dimension(self.corner.dimension, self.corner.x as f64 + at[0], self.corner.y as f64 + at[1], self.corner.z as f64 + at[2])
    }
}

/// What was worked out for a listener who has not moved since.
struct Ear {
    block: BlockPos,
    until: u64,
    land: Land,
    ways: Ways,
    room: Room,
}

pub struct Earshot {
    stage: Option<Stage>,
    ears: HashMap<i32, Ear>,
    stuffs: HashMap<String, Stuff>,
}

fn point(l: &Location) -> P {
    [l.x, l.y, l.z]
}

fn id(name: &str, kind: Kind) -> String {
    let kind = match kind {
        Kind::Plain => "plain",
        Kind::Dull => "dull",
        Kind::Deep => "deep",
        Kind::Room => "room",
        Kind::Cave => "cave",
    };
    format!("earshot:{name}_{kind}")
}

/// Where to put a recording and how loud to play it, so that it is `loud` at the ear and comes from
/// the right side. Both games let sounds fade evenly to nothing at `REACH`, so it is put near.
fn placed(ear: P, play: &Play) -> (P, f64) {
    let Some(from) = play.from else { return (ear, play.loud) };
    let way = [0, 1, 2].map(|i| from[i] - ear[i]);
    let far = way.iter().map(|v| v * v).sum::<f64>().sqrt();
    let near = far.min(5.0);
    let at = if far < 1e-3 { ear } else { [0, 1, 2].map(|i| ear[i] + way[i] / far * near) };
    (at, (play.loud / (1.0 - near / REACH)).min(1.0))
}

impl Earshot {
    fn stuff(&mut self, state: &str) -> Stuff {
        if let Some(s) = self.stuffs.get(state) {
            return *s;
        }
        let (solid, full) = server::get_block_info(state).map_or((false, false), |i| (i.solid, i.full_cube));
        let s = stuff(state, solid, full);
        self.stuffs.insert(state.into(), s);
        s
    }

    /// Reads the blocks round a listener, unless that was just done.
    fn listen(&mut self, player: i32, at: &Location) -> Result<(), String> {
        let (block, now) = (at.block(), server::current_tick());
        if self.ears.get(&player).is_some_and(|e| e.block == block && e.until > now) {
            return Ok(());
        }
        let area = BlockArea::read(block.offset(-SIDE, -UP, -SIDE), block.offset(SIDE, UP, SIDE))?;
        let kinds = area.palette.iter().map(|s| self.stuff(s)).collect();
        let land = Land {
            from: [block.x - SIDE, block.y - UP, block.z - SIDE],
            size: [area.width as i32, area.height as i32, area.depth as i32],
            cells: area.blocks,
            kinds,
        };
        let ear = point(at);
        let (ways, room) = (Ways::from(&land, ear), trace::room(&land, ear));
        self.ears.insert(player, Ear { block, until: now + 40, land, ways, room });
        Ok(())
    }

    /// One sound for one listener, as the walls have it.
    fn play(&mut self, player: i32, name: &str, source: &Location) {
        let Some(at) = server::eye_location(player).filter(|a| a.dimension == source.dimension) else { return };
        if let Err(e) = self.listen(player, &at) {
            warn!("the blocks round a listener cannot be read: {e}");
            return;
        }
        let (Some(e), ear) = (self.ears.get(&player), point(&at)) else { return };
        for play in trace::hear(&e.land, &e.ways, &e.room, ear, point(source)) {
            let put = |sound: &str, from: Option<P>| {
                let (p, loud) = placed(ear, &Play { from, ..play });
                server::play_sound(sound, Location::in_dimension(at.dimension, p[0], p[1], p[2]), loud as f32, 1.0, Some(player));
            };
            let sound = id(name, play.kind);
            if play.from.is_some() {
                put(&sound, play.from);
                continue;
            }
            // From all around: one recording at each ear.
            let yaw = f64::from(at.yaw).to_radians();
            let left = [yaw.cos(), 0.0, yaw.sin()];
            for (side, by) in [("left", 3.0), ("right", -3.0)] {
                put(&format!("{sound}_{side}"), Some([0, 1, 2].map(|i| ear[i] + left[i] * by)));
            }
        }
    }

    fn begin(&mut self, player: &Player, scene: Scene) -> Result<(), String> {
        self.end();
        let [w, h, d] = scene.size();
        let mut room = BlockArea::new(w, h, d);
        for (y, z, x) in (0..h).flat_map(|y| (0..d).flat_map(move |z| (0..w).map(move |x| (y, z, x)))) {
            room.set(x, y, z, scene.block(x, y, z));
        }
        // High up, where nothing is.
        let here = player.location.block();
        let free = |y: i32| -> Option<BlockPos> {
            let corner = BlockPos::in_dimension(here.dimension, here.x - w as i32 / 2, y, here.z - d as i32 / 2);
            let there = BlockArea::read(corner, corner.offset(w as i32 - 1, h as i32 - 1, d as i32 - 1)).ok()?;
            let air = |s: &String| s.is_empty() || s.ends_with(":air") || s.ends_with("_air");
            there.blocks.iter().all(|b| there.palette.get(*b as usize).is_some_and(air)).then_some(corner)
        };
        let corner = (1..=8).map(|i| here.y + 30 * i).find_map(free).ok_or("There is no free place in the sky above you. Go somewhere open.")?;
        // (Should the server stop meanwhile, it is taken away at the next start.)
        let dim = here.dimension;
        let first = storage::set("stage", note(corner, scene));
        if let Err(e) = first {
            warn!("cannot remember the listening room: {e}");
        }
        room.place(corner).map_err(|e| format!("The room cannot be built: {e}"))?;
        let at = scene.places().1;
        let mut to = Location::in_dimension(dim, corner.x as f64 + at[0], corner.y as f64 + at[1], corner.z as f64 + at[2]);
        to.yaw = 0.0;
        let stage = Stage { scene, corner, guests: vec![(player.id, player.location)], began: server::current_tick() };
        player.teleport(to);
        self.stage = Some(stage);
        Ok(())
    }

    /// Everybody goes back, and the room goes away.
    fn end(&mut self) {
        let Some(stage) = self.stage.take() else { return };
        for (id, was) in &stage.guests {
            server::teleport(*id, *was);
        }
        clear(stage.corner, stage.scene);
        self.ears.clear();
        storage::delete("stage");
    }

    fn tick(&mut self) {
        let Some(stage) = &self.stage else { return };
        let guests: Vec<i32> = stage.guests.iter().map(|g| g.0).collect();
        let t = (server::current_tick().saturating_sub(stage.began) as u32) % (HALF * 2);
        let (real, t, source) = (t >= HALF, t % HALF, stage.source());
        if t == 0 {
            let (title, below) = if real { ("§a§lRealistic", "§7the walls count") } else { ("§e§lNormal", "§7as the game plays it") };
            for id in &guests {
                server::send_title(*id, title, below, 0, 30, 10);
            }
        }
        for (name, _) in ROUND.iter().filter(|(_, at)| *at == t) {
            for id in &guests {
                if real {
                    self.play(*id, name, &source);
                } else {
                    server::play_sound(&crate::plugin::id(name, Kind::Plain), source, 1.0, 1.0, Some(*id));
                }
            }
        }
    }
}

/// The room's place, as it is remembered: dimension, corner, scene.
fn note(c: BlockPos, scene: Scene) -> String {
    let dim = match c.dimension {
        Dimension::Overworld => 0,
        Dimension::Nether => 1,
        Dimension::TheEnd => 2,
        Dimension::Other(n) => n,
    };
    format!("{dim} {} {} {} {}", c.x, c.y, c.z, if scene == Scene::Wall { "wall" } else { "cave" })
}

fn remembered(text: &str) -> Option<(BlockPos, Scene)> {
    let mut w = text.split(' ');
    let dim = match w.next()?.parse().ok()? {
        0 => Dimension::Overworld,
        1 => Dimension::Nether,
        2 => Dimension::TheEnd,
        n => Dimension::Other(n),
    };
    let mut n = || w.next()?.parse().ok();
    let at = BlockPos::in_dimension(dim, n()?, n()?, n()?);
    Some((at, Scene::named(w.next()?)?))
}

/// Takes away the blocks of a room, and only those.
fn clear(corner: BlockPos, scene: Scene) -> bool {
    let [w, h, d] = scene.size();
    let to = corner.offset(w as i32 - 1, h as i32 - 1, d as i32 - 1);
    let Ok(mut area) = BlockArea::read(corner, to) else { return false };
    let air = area.kind("minecraft:air");
    let ours = ["minecraft:target", "minecraft:sea_lantern", "minecraft:oak_planks", "minecraft:stone_bricks", "minecraft:stone"];
    let mine: Vec<bool> = area.palette.iter().map(|s| ours.contains(&s.split('[').next().unwrap_or(s))).collect();
    area.fill_with(|_, _, _, b| if mine.get(b as usize).copied().unwrap_or(false) { air } else { b });
    area.place(corner).is_ok()
}

impl Plugin for Earshot {
    fn content() -> Content {
        RECORDINGS.iter().fold(Content::new(), |c, (name, kind, ogg)| c.sound(CustomSound::new(&format!("{name}_{kind}"), ogg)))
    }

    fn enable() -> Result<Self, String> {
        Command::new("earshot").description("Rooms to hear realistic sounds in").usage("/earshot <wall | cave | stop>").op_level(2).register()?;
        server::schedule(1, 1);
        if let Some((corner, scene)) = storage::get("stage").and_then(|s| remembered(&s)) {
            clear(corner, scene);
            storage::delete("stage");
        }
        for t in TESTS {
            server::publish("testbench:test", t);
        }
        Ok(Earshot { stage: None, ears: HashMap::new(), stuffs: HashMap::new() })
    }

    fn disable(&mut self) {
        self.end();
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.tick();
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.ears.remove(&player.id);
        if let Some(stage) = &mut self.stage {
            // Not left in the sky.
            if let Some((id, was)) = stage.guests.iter().find(|g| g.0 == player.id).copied() {
                server::teleport(id, was);
            }
            stage.guests.retain(|g| g.0 != player.id);
            if stage.guests.is_empty() {
                self.end();
            }
        }
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, _payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            for t in TESTS {
                server::publish("testbench:test", t);
            }
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let word = args.first().map_or("", String::as_str);
        match (Scene::named(word), sender.player()) {
            (Some(scene), Some(p)) => match self.begin(p, scene) {
                Ok(()) => server::reply("§aListen: first as the game plays it, then with the walls."),
                Err(why) => server::reply(&format!("§c{why}")),
            },
            (Some(_), None) => server::reply("Only a player can listen."),
            _ if word == "stop" => self.end(),
            _ => server::reply("Use /earshot wall, /earshot cave or /earshot stop."),
        }
        Outcome::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_near_is_as_loud_as_it_should_be() {
        for (from, loud) in [([10.0, 0.0, 0.0], 0.375), ([3.0, 0.0, 0.0], 0.8), ([15.0, 0.0, 0.0], 0.06)] {
            let (at, v) = placed([0.0; 3], &Play { kind: Kind::Plain, from: Some(from), loud });
            let heard = v * (1.0 - at[0] / REACH);
            assert!((heard - loud).abs() < 1e-6, "{at:?} {v}");
        }
        assert_eq!(placed([1.0; 3], &Play { kind: Kind::Cave, from: None, loud: 0.3 }), ([1.0; 3], 0.3));
    }

    #[test]
    fn a_room_is_found_again() {
        for scene in [Scene::Wall, Scene::Cave] {
            let at = BlockPos::in_dimension(Dimension::Other(7), -3, 120, 9);
            assert_eq!(remembered(&note(at, scene)), Some((at, scene)));
        }
        assert_eq!(remembered("nothing"), None);
    }

    /// What is to be heard in the rooms, from where one begins.
    #[test]
    fn the_rooms_show_what_they_are_for() {
        let heard = |scene: Scene, ear: P| {
            let size = scene.size();
            let mut kinds: Vec<Stuff> = Vec::new();
            let mut names: Vec<&str> = Vec::new();
            let mut cells = Vec::new();
            for (y, z, x) in (0..size[1]).flat_map(|y| (0..size[2]).flat_map(move |z| (0..size[0]).map(move |x| (y, z, x)))) {
                let b = scene.block(x, y, z);
                let i = names.iter().position(|n| *n == b).unwrap_or_else(|| {
                    names.push(b);
                    kinds.push(stuff(b, b != "minecraft:air", b != "minecraft:air"));
                    names.len() - 1
                });
                cells.push(i as u16);
            }
            let land = Land { from: [0; 3], size: size.map(|s| s as i32), cells, kinds };
            let all = trace::hear(&land, &Ways::from(&land, ear), &trace::room(&land, ear), ear, scene.places().0);
            println!("{scene:?} {ear:?} {:?} {all:?}", trace::room(&land, ear));
            all
        };
        let behind = heard(Scene::Wall, [4.5, 2.6, 5.5]);
        assert!(behind.iter().any(|p| p.kind == Kind::Deep) && behind.iter().any(|p| p.from.is_some_and(|f| f[0] > 10.0)));
        let opening = heard(Scene::Wall, [11.5, 2.6, 8.5]);
        assert!(opening.iter().any(|p| matches!(p.kind, Kind::Plain | Kind::Dull) && p.loud > 0.3));
        let with = heard(Scene::Wall, [8.5, 2.6, 15.5]);
        assert_eq!(with[0].kind, Kind::Plain);
        let cave = heard(Scene::Cave, [18.5, 2.6, 11.5]);
        assert!(cave.iter().any(|p| p.kind == Kind::Cave && p.loud > 0.25));
    }
}
