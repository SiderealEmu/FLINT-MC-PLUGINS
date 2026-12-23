//! Ships of another plugin that carry this port's parts (Tidewright's boats and submarines).
//!
//! The other plugin moves the structure; this one has to let go of its parts as they are
//! picked up, and take them back with what they held when they are put down, as it does for
//! its own contraptions. It also tells what the ship's shafts can do: while a ship is under
//! way nothing in her network is worked out anew, she runs on what she had in the harbour.
//!
//! All of it goes by messages between plugins; `<t>` is a number the asker picks:
//!
//! - `create:plant?` `<t> <dim> <cells> <cells>`: the parts the asker drives with a shaft,
//!   and the ship's blaze burners. Answered by `create:plant` `<t> <parts> <networks>
//!   <burners>`: for each part `x,y,z,rpm,network`, for each network `free,harbour,fuel` (stress
//!   units left over, how many of its own come from wheels, cranks and windmills that only
//!   work in the harbour, and 1 if burners heat it), and the burners' fuel together, in ticks
//!   (-1: it never ends).
//! - `create:lift?` `<t> <dim> <x,y,z of the middle> <cells>`: answered by `create:lifted`
//!   `<t> <entity>` or `<t> ! <why not>`.
//! - `create:land?` `<t> <entity> <fuel>`: the ticks each of her burners has left (-1: as they were).
//!   Answered by `create:landed` `<t> ok` or `<t> !`.
//!
//! Cells are `x,y,z` joined by `;`, or `-` for none.

use crate::contraption;
use crate::kinetics::{Dir, Kind, Pos};
use crate::plugin::Create;
use crate::processing;
use crate::state::{self, Key, State};
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use std::collections::{HashMap, HashSet};

/// What sits in the `things` table and means the same wherever its block is.
const KEPT: &[&str] = &["burner", "basin", "funnel", "chute", "tunnel", "sequencer", "depot"];

fn cells(s: &str) -> Vec<Pos> {
    s.split(';')
        .filter_map(|c| {
            let mut n = c.split(',').map(|v| v.parse::<i32>().ok());
            Some(Pos::new(n.next()??, n.next()??, n.next()??))
        })
        .collect()
}

fn list(items: Vec<String>) -> String {
    if items.is_empty() { "-".into() } else { items.join(";") }
}

/// A message to this plugin. False: it is about something else.
pub fn message(c: &mut Create, topic: &str, payload: &str) -> bool {
    let w: Vec<&str> = payload.split(' ').collect();
    match (topic, &w[..]) {
        ("create:plant?", [t, dim, parts, burners]) => {
            let Ok(dim) = dim.parse() else { return true };
            server::publish("create:plant", &format!("{t} {}", plant(c, dim, &cells(parts), &cells(burners))));
        }
        ("create:lift?", [t, dim, middle, blocks]) => {
            let (Ok(dim), Some(middle)) = (dim.parse(), cells(middle).first().copied()) else { return true };
            let said = match lift(c, dim, &cells(blocks), middle) {
                Ok(id) => format!("{t} {id}"),
                Err(e) => format!("{t} ! {e}"),
            };
            server::publish("create:lifted", &said);
        }
        ("create:land?", [t, id, fuel]) => {
            let done = id.parse().is_ok_and(|id| land(c, id, fuel.parse().unwrap_or(-1)));
            server::publish("create:landed", &format!("{t} {}", if done { "ok" } else { "!" }));
        }
        _ => return false,
    }
    true
}

fn plant(c: &Create, dim: u8, parts: &[Pos], burners: &[Pos]) -> String {
    // Each part takes its turning from the fastest shaft that points at it.
    let mut nets: Vec<(HashSet<Key>, f32, f32, bool)> = Vec::new();
    let mut said = Vec::new();
    for &p in parts {
        let shafts = Dir::ALL.into_iter().filter_map(|d| {
            let k = (dim, p.offset(d));
            let e = c.parts.get(&k)?;
            let back = d.opposite();
            (e.part.has_shaft_towards(back) && e.st.closed & back.bit() == 0).then(|| (k, c.speed_at(&k)))
        });
        let Some((k, rpm)) = shafts.max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).filter(|s| s.1 != 0.0) else { continue };
        let n = nets.iter().position(|n| n.0.contains(&k)).unwrap_or_else(|| {
            nets.push(network(c, k));
            nets.len() - 1
        });
        said.push(format!("{},{},{},{rpm},{n}", p.x, p.y, p.z));
    }
    let nets = nets.iter().map(|(_, free, harbour, fuel)| format!("{free},{harbour},{}", *fuel as u8)).collect();
    let mut fuel = 0i64;
    for b in burners.iter().filter_map(|p| c.burners.get(&(dim, *p))) {
        match b.fuel {
            3 if b.burn > 0 => fuel = -1,
            1 | 2 if fuel >= 0 => fuel += b.burn as i64,
            _ => {}
        }
    }
    format!("{} {} {fuel}", list(said), list(nets))
}

/// A network by one of its parts: who is in it, the stress units it has to spare, how many
/// of all it makes come from sources that need the harbour, and whether burners heat it.
fn network(c: &Create, start: Key) -> (HashSet<Key>, f32, f32, bool) {
    let members: HashSet<Key> = c.component(start.0, start.1).into_iter().map(|p| (start.0, p)).collect();
    let (capacity, used) = c.stress.get(&start).copied().unwrap_or((0.0, 0.0));
    let (mut harbour, mut fuel) = (0.0, false);
    for k in &members {
        let Some(e) = c.parts.get(k) else { continue };
        let makes = Create::capacity(e) * Create::generated(e).abs();
        if makes == 0.0 {
            continue;
        }
        match e.part.kind {
            Kind::CreativeMotor => {}
            Kind::PoweredShaft => fuel |= c.boilers.iter().any(|(t, b)| t.0 == k.0 && b.active_heat > 0 && near(t.1, k.1)),
            _ => harbour += makes,
        }
    }
    (members, (capacity - used).max(0.0), harbour, fuel)
}

fn near(a: Pos, b: Pos) -> bool {
    (a.x - b.x).abs() < 6 && (a.y - b.y).abs() < 40 && (a.z - b.z).abs() < 6
}

fn key_of(id: i32) -> String {
    format!("guest/{}", contraption::uuid(id))
}

fn lift(c: &mut Create, dim: u8, blocks: &[Pos], middle: Pos) -> Result<i32, String> {
    // What parts hold and how they are set goes along. It is taken out first: what is left
    // in a part drops as its block goes.
    let mut kept: Vec<String> = Vec::new();
    let mut back: Vec<(Key, State)> = Vec::new();
    let mut rows: Vec<(Key, String, String)> = Vec::new();
    for p in blocks {
        let k = (dim, *p);
        let r = format!("{} {} {}", p.x - middle.x, p.y - middle.y, p.z - middle.z);
        if let Some(e) = c.parts.get_mut(&k) {
            kept.push(format!("{r} part {}", state::encode(&e.st)));
            back.push((k, e.st.clone()));
            (e.st.input, e.st.outputs) = (None, Vec::new());
        }
        // Burners are written down only now and then, so they are asked themselves.
        let row = match c.burners.remove(&k) {
            Some(b) => Some(("burner".to_string(), format!("{}|{}", b.fuel, b.burn))),
            None => processing::saved(&k).filter(|r| KEPT.contains(&r.0.as_str())),
        };
        if let Some((kind, data)) = row {
            kept.push(format!("{r} {kind} {data}"));
            c.basins.remove(&k);
            c.chutes.remove(&k);
            c.tunnels.remove(&k);
            if let Some(d) = c.depots.remove(&k) {
                crate::belt::hide(d.shown);
            }
            rows.push((k, kind, data));
        }
    }
    match contraption::lift(c, dim, blocks, middle) {
        Ok(id) => {
            if !kept.is_empty() {
                if let Err(e) = storage::set(&key_of(id), kept.join("\n")) {
                    warn!("what a ship's machines hold cannot be saved: {e}");
                }
            }
            Ok(id)
        }
        Err(e) => {
            for (k, st) in back {
                if let Some(e) = c.parts.get_mut(&k) {
                    e.st = st;
                }
            }
            for (k, kind, data) in rows {
                processing::load_one(c, k, &kind, &data);
            }
            Err(e)
        }
    }
}

fn land(c: &mut Create, id: i32, fuel: i32) -> bool {
    let Some(st) = server::get_structure(id) else { return false };
    let key = key_of(id);
    if !contraption::land(c, id) {
        return false;
    }
    let dim = state::dim_id(st.at.dimension);
    let mut at: HashMap<Pos, Pos> = HashMap::new();
    for line in storage::get(&key).unwrap_or_default().lines() {
        let mut w = line.splitn(5, ' ');
        let mut n = || w.next().and_then(|v| v.parse::<i32>().ok());
        let (Some(x), Some(y), Some(z)) = (n(), n(), n()) else { continue };
        let (Some(kind), data) = (w.next(), w.next().unwrap_or("")) else { continue };
        let p = *at.entry(Pos::new(x, y, z)).or_insert_with(|| {
            let v = st.turn.apply(Vec3::new(x as f64, y as f64, z as f64));
            Pos::new((st.at.x + v.x).floor() as i32, (st.at.y + v.y).floor() as i32, (st.at.z + v.z).floor() as i32)
        });
        let k = (dim, p);
        if kind == "part" {
            // The block may have been changed on the way.
            let Some(part) = c.parts.get(&k).map(|e| e.part) else { continue };
            let was = state::decode(data);
            let e = c.parts.get_mut(&k).unwrap();
            // Which sides are closed and where chains run was worked out for the way it
            // stands now; everything else is as it was.
            let (chain, closed, powered, signal) = (e.st.chain, e.st.closed, e.st.powered, e.st.signal);
            e.st = State { chain, closed, powered, signal, ..was };
            state::save(&k, part, &e.st);
            c.dirty.insert(k);
            continue;
        }
        let held = server::get_block(state::block_pos(&k));
        if !held.starts_with("create:") {
            continue;
        }
        let data = match (kind, data.split_once('|')) {
            ("burner", Some((was, _))) if fuel >= 0 && was != "3" => format!("{}|{fuel}", if fuel == 0 { "0" } else { "1" }),
            _ => data.to_string(),
        };
        processing::save_thing(&k, kind, data.clone());
        processing::load_one(c, k, kind, &data);
        if kind == "burner" {
            processing::burner_changed(c, k);
        }
    }
    storage::delete(&key);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_read_as_they_are_written() {
        assert_eq!(cells("1,-2,3;0,0,0"), [Pos::new(1, -2, 3), Pos::new(0, 0, 0)]);
        assert!(cells("-").is_empty() && cells("").is_empty());
        assert_eq!((list(Vec::new()), list(vec!["a".into(), "b".into()])), ("-".to_string(), "a;b".to_string()));
    }
}
