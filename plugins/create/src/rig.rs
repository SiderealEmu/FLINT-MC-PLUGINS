//! What operators, command blocks and look tests need to set up whole machines with commands:
//! places that count from where one stands (`~3`), and what otherwise takes a click with an item
//! (glue, belts, arms, starting a windmill). And the look tests themselves, for the plugin Test
//! Bench (`testbench/` in this folder).

use crate::arm::{self, Target};
use crate::kinetics::{Kind, Pos};
use crate::plugin::Create;
use crate::state::{self, Key};
use crate::{bearing, belt, cart, contraption, elevator, funnel, processing, train, world};
use flint_plugin::prelude::*;

macro_rules! looks {
    ($($name:literal),* $(,)?) => { [$(include_str!(concat!("../testbench/", $name, ".toml"))),*] };
}

/// Machines to look at, which Test Bench builds and asks about.
const LOOKS: [&str; 15] = looks![
    "gears", "harvester", "treefarm", "windmill", "drill", "crane", "elevator", "clock", "ironline", "oreworks", "brass", "steam", "arm",
    "train", "cart",
];

pub fn tell_tests() {
    LOOKS.iter().for_each(|t| server::publish("testbench:test", t));
}

/// Numbers in a command, three to a place: `~` and `~-2` count from the block the player is in.
/// Words that are no number are left out.
pub fn numbers(p: &Player, words: &[String]) -> Vec<i32> {
    let l = &p.location;
    read(words, [l.x, l.y, l.z].map(|v| v.floor() as i32))
}

fn read(words: &[String], from: [i32; 3]) -> Vec<i32> {
    let one = |(i, w): (usize, &String)| match w.strip_prefix('~') {
        Some("") => Some(from[i % 3]),
        Some(n) => n.parse::<i32>().ok().map(|n| from[i % 3] + n),
        None => w.parse().ok(),
    };
    words.iter().enumerate().filter_map(one).collect()
}

/// Most blocks of a place that `clear` empties.
const MOST: i64 = 60_000;

/// `/create <what> ...` for operators; what to answer, or none if `what` is no command of this file.
pub fn command(c: &mut Create, p: &Player, args: &[String]) -> Option<String> {
    let dim = state::dim_id(p.location.dimension);
    let n = |from: usize, to: usize| args.get(from..to).map(|w| numbers(p, w)).filter(|n| n.len() == to - from);
    let key = |n: &[i32]| (dim, Pos::new(n[0], n[1], n[2]));
    let said = match args.first()?.as_str() {
        // `/create adopt <x y z> <x y z>`: runs the parts in a box that another plugin set, of
        // which Flint tells nobody (Test Bench builds so).
        "adopt" => n(1, 7).filter(|n| volume(n) <= MOST).map(|n| adopt(c, dim, corners(&n))),
        // `/create glue <x y z> <x y z>`: super glue over a box of blocks.
        "glue" => n(1, 7).filter(|n| (0..3).all(|i| (n[i] - n[i + 3]).abs() <= contraption::GLUE_RANGE)).map(|n| {
            let (a, b) = corners(&n);
            contraption::add_glue(c, dim, a, b);
            "Glued.".to_string()
        }),
        // `/create belt <x y z> <x y z>`: a belt between two shafts.
        "belt" => n(1, 7).map(|n| match belt::lay(c, key(&n[..3]), key(&n[3..])) {
            Ok(()) => "Belt placed.".to_string(),
            Err(why) => format!("§cCan't place belt: {why}."),
        }),
        // `/create motor <x y z> <rpm>`: the speed of a creative motor or speed controller.
        "motor" => n(1, 4).zip(args.get(4).and_then(|a| a.parse::<i32>().ok())).map(|(n, rpm)| {
            if c.set_motor(key(&n), rpm) { "Motor speed updated.".to_string() } else { "§cNo motor found at that position.".to_string() }
        }),
        // `/create start <x y z>`: what an empty hand does to a windmill bearing or an elevator pulley.
        "start" => n(1, 4).map(|n| {
            let k = key(&n);
            // (What was set or changed in this tick doesn't turn yet.)
            c.solve_dirty();
            if c.bearings.get(&k).is_some_and(|b| b.windmill) {
                bearing::set_going(c, k);
                "Windmill started.".to_string()
            } else if elevator::clicked(c, p, k) {
                elevator::describe(c, &k).unwrap_or_default()
            } else {
                "§cNo windmill bearing or elevator pulley found there.".to_string()
            }
        }),
        // `/create arm <x y z> take <x y z> put <x y z> ...`: what a mechanical arm works with.
        "arm" => n(1, 4).and_then(|n| {
            let k = key(&n);
            let mut points = Vec::new();
            for w in args[4..].chunks(4) {
                let take = match w[0].as_str() {
                    "take" => true,
                    "put" => false,
                    _ => return None,
                };
                let at = numbers(p, &w[1..]);
                (at.len() == 3).then(|| points.push((take, key(&at))))?;
            }
            Some(set_arm(c, k, &points))
        }),
        // `/create burner <x y z> <smouldering|kindled|seething>`: a burner that stays as hot.
        "burner" => n(1, 4).zip(args.get(4).and_then(|h| ["smouldering", "kindled", "seething"].iter().position(|x| x == h))).map(|(n, heat)| {
            if processing::keep_hot(c, key(&n), heat as i32) { "Blaze burner heated.".to_string() } else { "§cNo blaze burner found there.".to_string() }
        }),
        // `/create extract <x y z>`: the funnel there takes out of what it is on.
        "extract" => n(1, 4).map(|n| if funnel::extract_from_now(c, key(&n)) { "Funnel set to extract.".to_string() } else { "§cNo funnel found there.".to_string() }),
        // `/create clear <x y z> <x y z>`: takes a box of blocks away with all that runs there.
        "clear" => n(1, 7).filter(|n| volume(n) <= MOST).map(|n| clear(c, dim, corners(&n))),
        _ => return None,
    };
    Some(said.unwrap_or_else(|| {
        "§cadopt <x y z> <x y z> | glue <x y z> <x y z> | belt <x y z> <x y z> | motor <x y z> <rpm> | start <x y z> | arm <x y z> take|put <x y z> ... | burner <x y z> <smouldering|kindled|seething> | extract <x y z> | clear <x y z> <x y z>".to_string()
    }))
}

fn adopt(c: &mut Create, dim: u8, (a, b): (Pos, Pos)) -> String {
    let mut parts = Vec::new();
    for x in a.x..=b.x {
        for y in a.y..=b.y {
            for z in a.z..=b.z {
                let p = Pos::new(x, y, z);
                if world::block_at(&(dim, p), p).starts_with("create:") {
                    parts.push(crate::adopt::Line::Part(p));
                }
            }
        }
    }
    format!("Adopted {} Create blocks.", crate::adopt::adopt(c, dim, &parts))
}

fn volume(n: &[i32]) -> i64 {
    (0..3).map(|i| i64::from((n[i] - n[i + 3]).abs()) + 1).product()
}

fn corners(n: &[i32]) -> (Pos, Pos) {
    (Pos::new(n[0].min(n[3]), n[1].min(n[4]), n[2].min(n[5])), Pos::new(n[0].max(n[3]), n[1].max(n[4]), n[2].max(n[5])))
}

fn within(p: Pos, a: Pos, b: Pos) -> bool {
    (a.x..=b.x).contains(&p.x) && (a.y..=b.y).contains(&p.y) && (a.z..=b.z).contains(&p.z)
}

fn set_arm(c: &mut Create, k: Key, points: &[(bool, Key)]) -> String {
    if !c.arms.contains_key(&k) {
        return "§cNo mechanical arm found there.".into();
    }
    let (mut inputs, mut outputs) = (Vec::new(), Vec::new());
    for (take, at) in points {
        let Some(point) = arm::classify(c, at) else { return format!("§cMechanical arm can't interact with the block at {} {} {}.", at.1.x, at.1.y, at.1.z) };
        if !arm::in_range(k.1, at.1) || (*take && point.deposit_only()) {
            return format!("§cInvalid target for mechanical arm at {} {} {}.", at.1.x, at.1.y, at.1.z);
        }
        if *take { &mut inputs } else { &mut outputs }.push(Target { pos: at.1, point });
    }
    let said = format!("Mechanical arm configured with {} input(s) and {} output(s).", inputs.len(), outputs.len());
    arm::set_points(c, k, inputs, outputs);
    said
}

/// The same from the console, as `execute positioned ... run create clear ~ ~ ~ ~5 ~5 ~5`: how a
/// look test ends.
pub fn console(c: &mut Create, args: &[String]) -> Option<String> {
    let at = server::command_place().filter(|_| args.first().is_some_and(|a| a == "clear"))?;
    let n = read(&args[1..], [at.x, at.y, at.z].map(|v| v.floor() as i32));
    (n.len() == 6 && volume(&n) <= MOST).then(|| clear(c, state::dim_id(at.dimension), corners(&n)))
}

/// Takes away all blocks and machines in a box, those that move too, with the items that lie there.
fn clear(c: &mut Create, dim: u8, (a, b): (Pos, Pos)) -> String {
    let inside = |l: &Location, more: f64| {
        let within = |v: f64, lo: i32, hi: i32| v >= f64::from(lo) - more && v <= f64::from(hi) + 1.0 + more;
        state::dim_id(l.dimension) == dim && within(l.x, a.x, b.x) && within(l.y, a.y, b.y) && within(l.z, a.z, b.z)
    };
    // What rides or rolls doesn't come down when a block of its machine goes.
    train::land_where(c, &|l| inside(l, 1.0));
    cart::land_where(c, &|l| inside(l, 1.0));
    let mut gone = 0;
    // What a machine moved comes down as blocks when the machine goes, so it takes a second look.
    for _ in 0..4 {
        let mut any = false;
        for x in a.x..=b.x {
            for z in a.z..=b.z {
                // (From the top, so that nothing falls or runs down into what is empty already.)
                for y in (a.y..=b.y).rev() {
                    let k = (dim, Pos::new(x, y, z));
                    let pos = state::block_pos(&k);
                    let s = server::get_block(pos);
                    if world::is_air(&s) || server::set_block(pos, "minecraft:air").is_err() {
                        continue;
                    }
                    (any, gone) = (true, gone + 1);
                    if s.starts_with("create:") {
                        c.changed(pos, &s, "minecraft:air");
                    }
                }
            }
        }
        if !any {
            break;
        }
    }
    c.drop_glue(dim, a, b);
    // (Else what is between two crushing wheels falls out at the next tick.)
    c.crushers.retain(|k, _| k.0 != dim || !within(k.1, a, b));
    for id in server::structures() {
        if c.carried.contains_key(&contraption::uuid(id)) && server::get_structure(id).is_some_and(|s| inside(&s.at, 1.0)) {
            crate::carried::forget(c, &contraption::uuid(id));
            server::remove_entity(id);
        }
    }
    let middle = state::block_pos(&(dim, Pos::new((a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2))).center();
    let reach = f64::from((b.x - a.x).pow(2) + (b.y - a.y).pow(2) + (b.z - a.z).pow(2)).sqrt() / 2.0 + 2.0;
    for e in server::entities_near(middle, reach) {
        if (matches!(e.kind.as_str(), "minecraft:item" | "minecraft:experience_orb") || e.kind.ends_with("minecart")) && inside(&e.location, 1.0) {
            server::remove_entity(e.id);
        }
    }
    format!("{gone} blocks are gone.")
}

impl Create {
    /// Sets the speed of a creative motor or speed controller, as its form does.
    fn set_motor(&mut self, k: Key, rpm: i32) -> bool {
        let Some(e) = self.parts.get_mut(&k).filter(|e| matches!(e.part.kind, Kind::CreativeMotor | Kind::SpeedController)) else { return false };
        e.st.motor_speed = rpm.clamp(-256, 256);
        state::save(&k, e.part, &e.st);
        self.dirty.insert(k);
        true
    }

    /// Takes the glue away that lies in a box.
    fn drop_glue(&mut self, dim: u8, a: Pos, b: Pos) {
        self.glue.retain(|g| {
            let stays = g.dim != dim || !within(g.min, a, b) || !within(g.max, a, b);
            if !stays {
                contraption::forget_glue(g);
            }
            stays
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_count_from_the_player() {
        let words = |t: &str| t.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(read(&words("~ ~-1 ~2 5 -6 ~"), [10, 64, -3]), [10, 63, -1, 5, -6, -3]);
        assert_eq!(read(&words("~x 1 2"), [0, 0, 0]).len(), 2);
    }

    #[test]
    fn a_box_has_two_corners() {
        assert_eq!(corners(&[3, 1, 2, 0, 5, 2]), (Pos::new(0, 1, 2), Pos::new(3, 5, 2)));
        assert_eq!(volume(&[3, 1, 2, 0, 5, 2]), 20);
    }
}
