//! The guns that stand on the ground: what they are, what they take, how they turn, and what each keeps in its block.

use crate::own;
use flint_plugin::prelude::*;
use serde::{Deserialize, Serialize};

pub struct Piece {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// The start of its models' names.
    pub model: &'static str,
    /// What it takes, how much powder a loading needs, and how many go in at once.
    pub takes: &'static [&'static str],
    pub powder: u32,
    pub holds: u8,
    /// How far up its barrel points at rest and at least and at most, in degrees.
    pub rest: f32,
    pub up: (f32, f32),
    /// How far up it points when one looks straight ahead.
    pub ahead: f32,
    /// Degrees it turns in a tick.
    pub turns: f32,
    /// How high its barrel turns over the middle of its block, and how far the muzzle is from there, in blocks.
    pub high: f64,
    pub muzzle: f64,
    /// Whether all of it turns or only its barrel.
    pub whole: bool,
    /// How fast it shoots, in blocks a tick.
    pub speed: f64,
    /// Ticks until it can be loaded again.
    pub cools: u64,
    pub sound: &'static str,
    pub smoke: u32,
}

pub static PIECES: &[Piece] = &[
    Piece {
        id: "cannon",
        name: "Cannon",
        about: "Takes round shot, grape shot, shells and fire shot, and two gunpowder.",
        model: "cannon",
        takes: &["round_shot", "grape_shot", "shell", "fire_shot"],
        powder: 2,
        holds: 1,
        rest: 0.0,
        up: (-10.0, 28.0),
        ahead: 0.0,
        turns: 2.0,
        high: 2.6 / 16.0,
        muzzle: 15.0 / 16.0,
        whole: true,
        speed: 3.4,
        cools: 40,
        sound: "cannon",
        smoke: 15,
    },
    Piece {
        id: "mortar",
        name: "Mortar",
        about: "Throws shells and fire shot over walls. Takes two gunpowder.",
        model: "mortar",
        takes: &["shell", "fire_shot"],
        powder: 2,
        holds: 1,
        rest: 45.0,
        up: (40.0, 82.0),
        ahead: 50.0,
        turns: 2.0,
        high: 0.6 / 16.0,
        muzzle: 9.0 / 16.0,
        whole: true,
        speed: 2.1,
        cools: 50,
        sound: "mortar",
        smoke: 11,
    },
    Piece {
        id: "swivel_gun",
        name: "Swivel Gun",
        about: "Quick to turn, for a wall or a railing. Takes grape shot, scatter cartridges and grenades, and one gunpowder.",
        model: "swivel",
        takes: &["grape_shot", "scatter_cartridge", "grenade"],
        powder: 1,
        holds: 1,
        rest: 0.0,
        up: (-40.0, 45.0),
        ahead: 0.0,
        turns: 9.0,
        high: 1.4 / 16.0,
        muzzle: 9.0 / 16.0,
        whole: false,
        speed: 2.4,
        cools: 20,
        sound: "swivel",
        smoke: 7,
    },
    Piece {
        id: "rocket_rack",
        name: "Rocket Rack",
        about: "Fires up to nine war rockets, one after the other.",
        model: "rack",
        takes: &["rocket"],
        powder: 0,
        holds: 9,
        rest: 22.5,
        up: (0.0, 60.0),
        ahead: 15.0,
        turns: 3.0,
        high: 2.0 / 16.0,
        muzzle: 8.0 / 16.0,
        whole: true,
        speed: 0.6,
        cools: 30,
        sound: "rocket",
        smoke: 4,
    },
];

/// The gun a block is.
pub fn piece(block: &str) -> Option<&'static Piece> {
    let name = own(block)?;
    PIECES.iter().find(|p| p.id == name)
}

pub fn yaw_of(d: Direction) -> f32 {
    match d {
        Direction::West => 90.0,
        Direction::North => 180.0,
        Direction::East => 270.0,
        _ => 0.0,
    }
}

/// Which way the muzzle of a gun points that nobody has turned: away from its front.
pub fn rest_yaw(block: &str) -> f32 {
    let front = match block_property(block, "facing") {
        Some("east") => Direction::East,
        Some("south") => Direction::South,
        Some("west") => Direction::West,
        _ => Direction::North,
    };
    (yaw_of(front) + 180.0) % 360.0
}

/// The way from one yaw to another, -180 to 180.
pub fn between(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// One block along a way, `up` degrees above the level.
pub fn along(yaw: f32, up: f32) -> Vec3 {
    Location { yaw, pitch: -up, ..Location::new(0.0, 0.0, 0.0) }.direction()
}

/// What a gun keeps.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Held {
    /// What is in it, and how many of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load: Option<String>,
    pub n: u8,
    /// Where it points, if somebody turned it: its yaw and how far up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aim: Option<(f32, f32)>,
    /// Who loaded it last, by UUID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Until when it is too hot to load.
    pub hot: u64,
}

pub const KEY: &str = "gun";

/// Where a plugin's data is kept in what a block holds, up to ours.
const PACKED: &str = "{components:{\"minecraft:custom_data\":{\"flint:plugins\":{powderkeg:{gun:'";

impl Held {
    /// Whether it is still too hot to load. (The ticks begin anew with the server, so a time far ahead is an old one.)
    pub fn too_hot(&self, now: u64) -> bool {
        self.hot > now && self.hot < now + 400
    }

    /// What is written in a gun's block, out of all that the block holds (SNBT).
    pub fn within(data: &str) -> Held {
        let ours = data.split_once("powderkeg:{").and_then(|(_, t)| t.split_once("gun:'")).and_then(|(_, t)| t.split_once('\''));
        ours.and_then(|(t, _)| serde_json::from_str(t).ok()).unwrap_or_default()
    }

    /// The same way back: what a block with this in it holds.
    pub fn packed(&self) -> String {
        format!("{PACKED}{}'}}}}}}}}}}", serde_json::to_string(self).unwrap_or_default())
    }

    pub fn read(holder: DataHolder) -> Held {
        server::get_data(holder, KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn write(&self, holder: DataHolder) {
        let text = serde_json::to_string(self).unwrap_or_default();
        if let Err(e) = server::set_data(holder, KEY, Some(&text)) {
            flint_plugin::warn!("a gun cannot keep what is in it: {e}");
        }
    }
}

impl Piece {
    /// How far up it points when somebody looks so far down (the game's pitch).
    pub fn raised(&self, pitch: f32) -> f32 {
        (self.ahead - pitch).clamp(self.up.0, self.up.1)
    }

    /// How far up it has to point to hit something so far off and so much higher, and how many ticks the shot flies.
    pub fn lays(&self, flat: f64, high: f64) -> Option<(f32, f64)> {
        // How high a shot is when it has got there, and when that is.
        let there = |up: f32| {
            let v = along(0.0, up);
            let (mut y, mut z, mut vy, mut vz) = (v.y * self.muzzle, v.z * self.muzzle, v.y * self.speed, v.z * self.speed);
            for t in 0..200 {
                if z + vz >= flat {
                    let part = ((flat - z) / vz).max(0.0);
                    return Some((y + vy * part, t as f64 + part));
                }
                (y, z) = (y + vy, z + vz);
                (vy, vz) = ((vy - 0.045) * 0.995, vz * 0.995);
            }
            None
        };
        let (mut low, mut top) = (self.up.0, self.up.1.min(40.0));
        if there(top)?.0 < high {
            return None;
        }
        for _ in 0..18 {
            let mid = (low + top) / 2.0;
            if there(mid).is_none_or(|t| t.0 < high) { low = mid } else { top = mid }
        }
        Some((top, there(top)?.1))
    }

    /// About how far a shot lands on level ground from there.
    pub fn reaches(&self, up: f32, load: &str) -> f64 {
        let (mut v, pull, drag) = match load {
            "rocket" => (along(0.0, up), 0.02, 1.0),
            _ => (along(0.0, up), 0.045, 0.995),
        };
        let speed = if load == "rocket" { 1.9 } else { self.speed };
        (v.y, v.z) = (v.y * speed, v.z * speed);
        let (mut y, mut z) = (0.8 + self.high, 0.0);
        for _ in 0..400 {
            if y <= 0.0 {
                break;
            }
            (y, z) = (y + v.y, z + v.z);
            (v.y, v.z) = ((v.y - pull) * drag, v.z * drag);
        }
        z
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muzzles_point_away_from_the_front() {
        assert_eq!(rest_yaw("powderkeg:cannon[bare=false,facing=north]"), 0.0);
        assert_eq!(rest_yaw("powderkeg:cannon[bare=false,facing=east]"), 90.0);
        assert_eq!(rest_yaw("powderkeg:cannon[facing=south]"), 180.0);
        assert!(piece("powderkeg:cannon[facing=south]").is_some() && piece("powderkeg:powder_keg").is_none());
        let west = along(90.0, 0.0);
        assert!((west.x + 1.0).abs() < 1e-6 && west.z.abs() < 1e-6);
        assert!(along(0.0, 30.0).y > 0.49);
    }

    #[test]
    fn turning_takes_the_short_way() {
        assert_eq!(between(350.0, 10.0), 20.0);
        assert_eq!(between(10.0, 350.0), -20.0);
    }

    #[test]
    fn a_mortar_throws_less_far_the_higher_it_points() {
        let p = |id: &str| PIECES.iter().find(|p| p.id == id).unwrap();
        let m = p("mortar");
        assert!(m.reaches(45.0, "shell") > 70.0 && m.reaches(82.0, "shell") < 40.0);
        let c = p("cannon");
        assert!((10.0..40.0).contains(&c.reaches(0.0, "round_shot")), "{}", c.reaches(0.0, "round_shot"));
        assert!(c.reaches(20.0, "round_shot") > 120.0);
        assert_eq!((m.raised(0.0), m.raised(-60.0), m.raised(60.0)), (50.0, 82.0, 40.0));
    }

    #[test]
    fn a_gun_is_laid_on_what_it_can_reach() {
        let c = PIECES.iter().find(|p| p.id == "cannon").unwrap();
        let (up, t) = c.lays(30.0, -1.0).unwrap();
        assert!((-3.0..8.0).contains(&up) && (8.0..11.0).contains(&t), "{up} {t}");
        assert!(c.lays(60.0, 0.0).unwrap().0 > up && c.lays(5000.0, 0.0).is_none());
    }

    #[test]
    fn what_a_gun_keeps_is_read_again() {
        let h = Held { load: Some("shell".into()), n: 1, aim: Some((12.5, 3.0)), by: None, hot: 7 };
        assert_eq!(serde_json::from_str::<Held>(&serde_json::to_string(&h).unwrap()).unwrap(), h);
        assert_eq!(Held::within(&h.packed()), h);
        assert_eq!(h.packed().matches('{').count(), h.packed().matches('}').count());
        assert_eq!(Held::within("{components:{},id:\"powderkeg:cannon\"}"), Held::default());
        assert!(h.too_hot(3) && !h.too_hot(7) && !Held { hot: 90_000, ..Held::default() }.too_hot(3));
        assert_eq!(serde_json::from_str::<Held>("{}").unwrap(), Held::default());
    }
}
