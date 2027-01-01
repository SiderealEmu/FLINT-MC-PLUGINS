//! One scene out of the animals' lives, right before an operator: for look tests, pictures and films. All of it
//! goes again with `/animals away test`.

use crate::habits::{self, Beast, Food, Kind};
use crate::land;
use crate::life::What;
use crate::plugin::TEST;
use crate::sky::Sky;
use crate::wild::Wild;
use flint_plugin::prelude::*;

/// What there is besides the homes.
pub const SCENES: &[&str] = &["hunt", "escape", "duel", "graze", "drink", "fish", "play"];

pub fn names() -> Vec<String> {
    Kind::ALL.iter().map(|k| k.word().to_string()).chain(SCENES.iter().map(|s| s.to_string())).collect()
}

impl Wild {
    fn actor(&mut self, id: &str, at: Location, baby: bool) -> Option<(Entity, Beast)> {
        let b = habits::named(id)?;
        let n = server::spawn_entity(&b.kind(), at, None).ok()?;
        let _ = server::set_saved(n, false);
        if baby {
            let _ = server::set_baby(n, Some(48_000));
        }
        let e = server::get_entity(n)?;
        let _ = e.set_data("brought", TEST);
        self.of(&e);
        Some((e, b))
    }

    /// Puts blocks there, which are gone after the test. `at`: the lowest corner.
    fn stage(&mut self, at: BlockPos, size: (i32, i32, i32), block: impl Fn(i32, i32, i32) -> Option<&'static str>) {
        let Some(patch) = self.homes.read(at, size) else { return };
        self.homes.remember(&patch);
        for x in 0..size.0 {
            for y in 0..size.1 {
                for z in 0..size.2 {
                    if let Some(b) = block(x, y, z) {
                        let _ = server::set_block(at.offset(x, y, z), b);
                    }
                }
            }
        }
    }

    /// Water before the player. Where its near bank is.
    fn pond(&mut self, at: BlockPos) {
        self.stage(at.offset(-7, -4, -7), (15, 4, 15), |x, y, z| {
            let far = (x - 7).pow(2) + (z - 7).pow(2);
            (y > 1 && far < 36 - (3 - y) * 9).then_some("minecraft:water")
        });
    }

    fn tree(&mut self, at: BlockPos) {
        self.stage(at.offset(-3, 0, -3), (7, 10, 7), |x, y, z| {
            let (dx, dz) = ((x - 3).abs(), (z - 3).abs());
            let wide = match y {
                5 | 6 => 2,
                7 | 8 => 1,
                _ => -1,
            };
            match () {
                _ if dx + dz == 0 && y < 8 => Some("minecraft:oak_log"),
                _ if dx.max(dz) <= wide && !(wide == 2 && dx + dz == 4) => Some("minecraft:oak_leaves[distance=1]"),
                _ => None,
            }
        });
    }

    /// `args`: who does it, and on which side of the player (`back`, `left`, `right`).
    pub fn scene(&mut self, p: &Player, what: &str, args: &[String], sky: &Sky) -> String {
        let side = |a: &String| match a.as_str() {
            "back" => Some(180.0),
            "left" => Some(-90.0),
            "right" => Some(90.0),
            _ => None,
        };
        let turn = args.iter().find_map(side).unwrap_or(0.0_f32);
        let who = args.iter().find(|a| side(a).is_none()).map(String::as_str);
        let now = server::current_tick();
        let yaw = f64::from(p.location.yaw + turn).to_radians();
        let (fx, fz) = (-yaw.sin(), yaw.cos());
        let spot = |ahead: f64, side: f64| Location { yaw: p.location.yaw + 180.0, pitch: 0.0, ..p.location.offset(fx * ahead - fz * side, 0.0, fz * ahead + fx * side) };
        if let Some(kind) = Kind::read(what) {
            let who = match who {
                Some(w) if habits::named(w).is_some() => w.to_string(),
                _ => match kind {
                    Kind::Cave => "bear",
                    Kind::Den => "minecraft:wolf",
                    Kind::Burrow => "minecraft:rabbit",
                    Kind::Nest => "robin",
                    Kind::Reeds => "duck",
                    Kind::Lodge => "beaver",
                }
                .to_string(),
            };
            let at = spot(if kind == Kind::Cave { 15.0 } else { 11.0 }, 0.0);
            match kind {
                Kind::Nest => self.tree(at.block()),
                Kind::Reeds | Kind::Lodge => self.pond(spot(17.0, 0.0).block()),
                _ => {}
            }
            let at = if matches!(kind, Kind::Reeds | Kind::Lodge) { self.shore(at).unwrap_or(at) } else { at };
            // (Who lives in many lands is shown in the green ones.)
            let lands = habits::named(&who).map_or(0, |b| b.lands());
            let lands = if lands & land::PLAIN != 0 { land::PLAIN } else { lands };
            // (Whatever lies before the player counts as ground here.)
            let Some(home) = self.homes.make(kind, &who, at, lands, now as u32, true) else { return format!("§cThere is no room for a {what} here: it needs open, natural land.") };
            let sq = self.homes.add_test(home.clone());
            if let Some(l) = self.homes.lair(sq) {
                l.lit = true;
            }
            self.populate(sq, &home, 5.0, &[p.location], sky, now);
            return format!("§a{what}: {who}");
        }
        match what {
            "hunt" | "escape" => {
                let (hunter, prey) = match who {
                    Some(w) => (w.to_string(), habits::named(w).and_then(|b| b.prey().first().copied()).unwrap_or("minecraft:rabbit")),
                    None => ("minecraft:wolf".to_string(), "minecraft:rabbit"),
                };
                let Some((prey, k)) = self.actor(prey, spot(12.0, 3.0), false) else { return "§cNo prey.".into() };
                let Some((hunter, b)) = self.actor(&hunter, spot(15.0, -13.0), false) else { return "§cNo hunter.".into() };
                let all = [(prey, k)];
                if self.hunt(&hunter, b, now, &all, Some(what == "hunt")) { "§aA hunt.".into() } else { "§cIt hunts nobody here.".into() }
            }
            "duel" => {
                let who = who.unwrap_or("stag");
                let (Some((a, k)), Some((b, _))) = (self.actor(who, spot(9.0, 5.0), false), self.actor(who, spot(9.0, -5.0), false)) else { return "§cNobody to fight.".into() };
                if k.duels().is_none() {
                    return format!("§cA {who} does not fight.");
                }
                self.duel(&a, &b, k, now);
                "§aA duel.".into()
            }
            "graze" => {
                let who = who.unwrap_or("doe");
                let at = spot(10.0, 0.0).block();
                self.stage(at.offset(-6, 0, -6), (13, 2, 13), |x, y, z| match (x * 7 + z * 11 + x * z) % 5 {
                    0 | 1 if y == 0 => Some("minecraft:short_grass"),
                    _ => None,
                });
                for side in [-3.0, 0.0, 3.5] {
                    let Some((e, b)) = self.actor(who, spot(10.0 + side * 0.4, side), false) else { continue };
                    let food = b.foods().first().copied().unwrap_or(Food::Graze);
                    if let Some(at) = self.food(&e.location, b, food) {
                        self.begin(&e, b, What::Eat { food, at, bites: 0 }, now, 400);
                    }
                }
                "§aGrazing.".into()
            }
            "drink" | "fish" => {
                let fish = what == "fish";
                let who = who.unwrap_or(if fish { "bear" } else { "doe" });
                self.pond(spot(13.0, 0.0).block());
                let Some((e, b)) = self.actor(who, spot(6.0, 6.0), false) else { return "§cNobody.".into() };
                let Some(at) = self.water(&e.location) else { return "§cNo water.".into() };
                self.begin(&e, b, What::Drink { at, fish, bites: 0 }, now, 600);
                "§aAt the water.".into()
            }
            "play" => {
                let who = who.unwrap_or("bear");
                let _ = self.actor(who, spot(12.0, 0.0), false);
                let (Some((a, k)), Some((b, _))) = (self.actor(who, spot(8.0, 2.0), true), self.actor(who, spot(8.0, -2.0), true)) else { return "§cNobody.".into() };
                self.begin(&a, k, What::Play { with: b.id, first: true }, now, 400);
                self.begin(&b, k, What::Play { with: a.id, first: false }, now, 400);
                "§aAt play.".into()
            }
            _ => format!("§cWhich scene? {}", names().join(", ")),
        }
    }
}
