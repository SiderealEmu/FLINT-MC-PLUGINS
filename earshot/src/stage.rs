//! Rooms to listen in: each plays a few sounds as the game does, then the same as the walls around
//! have them, over and over, while the players walk about.

use crate::engine::Engine;
use crate::land::P;
use flint_plugin::prelude::*;
use flint_plugin::{BlockArea, storage, warn};

/// What is played in turn, and when in the round of one way to hear it.
const ROUND: [(&str, u32); 6] = [
    ("minecraft:block.anvil.land", 10),
    ("minecraft:entity.zombie.ambient", 60),
    ("minecraft:block.wooden_door.close", 115),
    ("minecraft:entity.zombie.step", 145),
    ("minecraft:entity.zombie.step", 153),
    ("minecraft:entity.zombie.step", 161),
];
/// Ticks for one way to hear it.
const HALF: u32 = 200;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    Wall,
    Cave,
}

impl Scene {
    pub fn named(name: &str) -> Option<Scene> {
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
pub struct Stage {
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

    pub fn has(&self, player: i32) -> bool {
        self.guests.iter().any(|g| g.0 == player)
    }

    pub fn build(player: &Player, scene: Scene) -> Result<Stage, String> {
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
        if let Err(e) = storage::set("stage", note(corner, scene)) {
            warn!("cannot remember the listening room: {e}");
        }
        room.place(corner).map_err(|e| format!("The room cannot be built: {e}"))?;
        let at = scene.places().1;
        let mut to = Location::in_dimension(dim, corner.x as f64 + at[0], corner.y as f64 + at[1], corner.z as f64 + at[2]);
        to.yaw = 0.0;
        player.teleport(to);
        Ok(Stage { scene, corner, guests: vec![(player.id, player.location)], began: server::current_tick() })
    }

    /// Everybody goes back, and the room goes away.
    pub fn end(self) {
        for (id, was) in &self.guests {
            server::teleport(*id, *was);
        }
        clear(self.corner, self.scene);
        storage::delete("stage");
    }

    /// Who leaves is not left in the sky. Tells whether nobody is there any more.
    pub fn leaves(&mut self, player: i32) -> bool {
        if let Some((id, was)) = self.guests.iter().find(|g| g.0 == player).copied() {
            server::teleport(id, was);
        }
        self.guests.retain(|g| g.0 != player);
        self.guests.is_empty()
    }

    pub fn tick(&self, engine: &mut Engine) {
        let t = (server::current_tick().saturating_sub(self.began) as u32) % (HALF * 2);
        let (real, t, source) = (t >= HALF, t % HALF, self.source());
        if t == 0 {
            let (title, below) = if real { ("§a§lRealistic", "§7the walls count") } else { ("§e§lNormal", "§7as the game plays it") };
            for (id, _) in &self.guests {
                server::send_title(*id, title, below, 0, 30, 10);
            }
        }
        for (name, _) in ROUND.iter().filter(|(_, at)| *at == t) {
            for (id, _) in &self.guests {
                if real {
                    engine.play(*id, name, &source);
                } else {
                    server::play_sound_as(SoundCategory::Block, name, source, 1.0, 1.0, Some(*id));
                }
            }
        }
    }
}

/// Takes away a room that a server which stopped at once has left standing.
pub fn tidy() {
    if let Some((corner, scene)) = storage::get("stage").and_then(|s| remembered(&s)) {
        clear(corner, scene);
        storage::delete("stage");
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

#[cfg(test)]
mod tests {
    use super::*;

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
        use crate::trace::{Finder, Hearing, hear, room, walled};
        let heard = |scene: Scene, ear: P| -> Hearing {
            let size = scene.size().map(|s| s as i32);
            let land = crate::land::tests::land(ear, |c| {
                let inside = c.iter().zip(size).all(|(v, s)| (0..s).contains(v));
                match if inside { scene.block(c[0] as u32, c[1] as u32, c[2] as u32) } else { "minecraft:air" } {
                    "minecraft:air" => 0,
                    "minecraft:oak_planks" => 2,
                    _ => 1,
                }
            });
            let p = scene.places().0;
            let wall = walled(&land, ear, p);
            let way = wall.and_then(|(p, _)| Finder::default().way(&land, ear, p, 32.0));
            hear(&room(&land, ear), ear, p, 1.0, 16.0, wall.map(|w| w.1), way)
        };
        let behind = heard(Scene::Wall, [4.5, 2.6, 5.5]).instead.unwrap();
        assert!(behind.from[0] > 10.0 && behind.loud < 0.3, "{behind:?}");
        let opening = heard(Scene::Wall, [11.5, 2.6, 8.5]);
        assert!(opening.instead.is_none_or(|p| p.loud > 0.3), "{opening:?}");
        assert!(heard(Scene::Wall, [8.5, 2.6, 15.5]).instead.is_none());
        let cave = heard(Scene::Cave, [18.5, 2.6, 11.5]);
        assert!(cave.instead.is_none() && cave.echoes.len() == 3 && cave.hum > 0.5, "{cave:?}");
    }
}
