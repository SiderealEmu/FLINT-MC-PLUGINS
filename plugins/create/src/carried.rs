//! What goes along with a moving structure besides its blocks: the sticky sides of its chassis
//! and its patches of glue (`SuperGlueEntity` rides with the contraption). Saved as long as it
//! is under way, by its entity's uuid, so that it is put down with its glue after a restart too.
//!
//! The database keeps every step at once, the world only every few minutes. When the server is
//! killed, the world comes back as it was a while ago, and the database does not. So each row
//! also says where the blocks were picked up, and stays a while after they were put down: after
//! a crash, blocks that stand where they stood before get their glue again, and a structure
//! that is in the air again has what it had there.

use crate::contraption::{self, Chassis, Glue};
use crate::kinetics::Pos;
use crate::plugin::Create;
use crate::state::Key;
use crate::world;
use flint_plugin::prelude::*;
use flint_plugin::warn;

/// For so long (in ticks) a row stays after its structure was put down. The world is saved
/// more often than that.
const KEPT: u64 = 18_000;
/// The world is saved at least this often, in ticks.
const SAVED: u64 = 7_000;
/// So many of its blocks tell whether a structure's blocks stand where they were picked up.
const TELLING: usize = 8;
/// The row that says that the server stopped as it should.
const CLEAN: &str = "clean";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carried {
    /// Places are counted from the block the structure turns round.
    pub chassis: Vec<(Pos, Chassis)>,
    pub glue: Vec<(Pos, Pos)>,
    /// Create's own blocks among them, which it knows by where they stand.
    pub own: Vec<(Pos, String)>,
    /// Where that block was picked up, and some of the blocks.
    pub home: Option<Key>,
    pub telling: Vec<(Pos, String)>,
}

/// One that has been put down.
#[derive(Clone, Debug, PartialEq)]
pub struct Landed {
    pub uuid: String,
    pub was: Carried,
    /// The game's time then.
    pub when: u64,
    /// The glue and the chassis that came of it in the world.
    pub glue: Vec<Glue>,
    pub chassis: Vec<Key>,
    /// Where Create's own blocks came to stand.
    pub laid: Vec<(Key, String)>,
}

fn add(a: Pos, b: Pos) -> Pos {
    Pos::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

impl Carried {
    pub fn is_empty(&self) -> bool {
        self.chassis.is_empty() && self.glue.is_empty() && self.own.is_empty()
    }

    /// Notes where it was picked up.
    pub fn from(&mut self, home: Key, blocks: &[(Pos, String)]) {
        self.home = Some(home);
        self.own = blocks.iter().filter(|(_, s)| s.starts_with("create:")).map(|(p, s)| (*p, world::id(s).to_string())).collect();
        let step = blocks.len().div_ceil(TELLING).max(1);
        self.telling = blocks.iter().step_by(step).map(|(p, s)| (*p, world::id(s).to_string())).collect();
    }
}

fn encode(c: &Carried, landed: Option<&Landed>) -> String {
    let at = |p: &Pos| format!("{} {} {}", p.x, p.y, p.z);
    let mut out = Vec::new();
    if let Some(h) = &c.home {
        out.push(format!("home {} {}", h.0, at(&h.1)));
    }
    out.extend(c.telling.iter().map(|(p, id)| format!("block {} {id}", at(p))));
    out.extend(c.own.iter().map(|(p, id)| format!("own {} {id}", at(p))));
    out.extend(c.chassis.iter().map(|(p, ch)| format!("chassis {} {} {}", at(p), ch.sticky, ch.range)));
    out.extend(c.glue.iter().map(|(a, b)| format!("glue {} {}", at(a), at(b))));
    if let Some(l) = landed {
        out.push(format!("landed {}", l.when));
        out.extend(l.glue.iter().map(|g| format!("put {} {} {}", g.dim, at(&g.min), at(&g.max))));
        out.extend(l.chassis.iter().map(|k| format!("set {} {}", k.0, at(&k.1))));
        out.extend(l.laid.iter().map(|(k, id)| format!("laid {} {} {id}", k.0, at(&k.1))));
    }
    out.join("\n")
}

fn decode(uuid: &str, text: &str) -> (Carried, Option<Landed>) {
    let mut c = Carried::default();
    let mut landed: Option<Landed> = None;
    for line in text.lines() {
        let Some((what, rest)) = line.split_once(' ') else { continue };
        if what == "landed" {
            landed = Some(Landed { uuid: uuid.to_string(), was: Carried::default(), when: rest.parse().unwrap_or(0), glue: Vec::new(), chassis: Vec::new(), laid: Vec::new() });
            continue;
        }
        let words: Vec<&str> = rest.split(' ').collect();
        let n: Vec<i32> = words.iter().map_while(|w| w.parse().ok()).collect();
        match (what, &n[..]) {
            ("home", &[d, x, y, z]) => c.home = Some((d as u8, Pos::new(x, y, z))),
            ("block", &[x, y, z]) => c.telling.push((Pos::new(x, y, z), words.get(3).unwrap_or(&"").to_string())),
            ("own", &[x, y, z]) => c.own.push((Pos::new(x, y, z), words.get(3).unwrap_or(&"").to_string())),
            ("chassis", &[x, y, z, sticky, range]) => c.chassis.push((Pos::new(x, y, z), Chassis { sticky: sticky as u8, range: range as u8 })),
            ("glue", &[x, y, z, a, b, d]) => c.glue.push((Pos::new(x, y, z), Pos::new(a, b, d))),
            ("put", &[dim, x, y, z, a, b, d]) => landed.iter_mut().for_each(|l| l.glue.push(Glue { dim: dim as u8, min: Pos::new(x, y, z), max: Pos::new(a, b, d) })),
            ("set", &[dim, x, y, z]) => landed.iter_mut().for_each(|l| l.chassis.push((dim as u8, Pos::new(x, y, z)))),
            ("laid", &[dim, x, y, z]) => landed.iter_mut().for_each(|l| l.laid.push(((dim as u8, Pos::new(x, y, z)), words.get(4).unwrap_or(&"").to_string()))),
            _ => {}
        }
    }
    if let Some(l) = &mut landed {
        l.was = c.clone();
    }
    (c, landed)
}

fn write(uuid: &str, text: String) {
    if let Err(e) = db::execute("INSERT OR REPLACE INTO carried (uuid, data) VALUES (?, ?)", &[uuid.into(), text.into()]) {
        warn!("the glue of a moving structure could not be saved: {e}");
    }
}

fn delete(uuid: &str) {
    contraption::forget_cargo(uuid);
    let _ = db::execute("DELETE FROM carried WHERE uuid = ?", &[uuid.into()]);
}

/// Reads what was under way when the server stopped.
pub fn load(c: &mut Create) -> Result<(), String> {
    db::batch("CREATE TABLE IF NOT EXISTS carried (uuid TEXT PRIMARY KEY, data TEXT NOT NULL)")?;
    let mut clean = false;
    for r in db::query("SELECT uuid, data FROM carried", &[])?.rows {
        let (Some(uuid), Some(data)) = (r[0].as_str(), r[1].as_str()) else { continue };
        if uuid == CLEAN {
            clean = true;
            continue;
        }
        match decode(uuid, data) {
            (_, Some(l)) => c.landed.push(l),
            (was, None) => drop(c.carried.insert(uuid.to_string(), was)),
        }
    }
    delete(CLEAN);
    c.killed = !clean;
    c.look_until = 100;
    if clean {
        // The world is as it was left.
        std::mem::take(&mut c.landed).iter().for_each(|l| delete(&l.uuid));
    } else {
        // (The newest first: what a machine held comes back from the first one that fits.)
        c.landed.sort_by_key(|l| std::cmp::Reverse(l.when));
        let all = c.carried.iter().map(|(u, w)| (u, w)).chain(c.landed.iter().map(|l| (&l.uuid, &l.was)));
        c.unsure = all.filter(|(_, w)| w.home.is_some() && !w.telling.is_empty()).map(|(u, w)| (u.clone(), w.clone())).collect();
        c.ghosts = c.landed.iter().map(|l| l.laid.clone()).filter(|l| !l.is_empty()).collect();
    }
    Ok(())
}

/// The server stops as it should: the world is saved after this.
pub fn stop() {
    write(CLEAN, String::new());
}

/// A structure has just been lifted.
pub fn lifted(c: &mut Create, uuid: String, was: Carried) {
    if !was.is_empty() {
        write(&uuid, encode(&was, None));
    }
    c.carried.insert(uuid, was);
}

/// What goes along with a structure. One that is in the air again although it had been put down
/// takes back what it left in the world then.
pub fn of(c: &mut Create, uuid: &str) -> Carried {
    if let Some(i) = c.landed.iter().position(|l| l.uuid == uuid) {
        let l = c.landed.remove(i);
        for g in &l.glue {
            if c.glue.contains(g) {
                c.glue.retain(|o| o != g);
                contraption::forget_glue(g);
            }
        }
        for k in &l.chassis {
            contraption::forget_chassis(c, k);
        }
        lifted(c, l.uuid, l.was);
    }
    c.carried.get(uuid).cloned().unwrap_or_default()
}

/// A structure has been put down, and that came of what it carried.
pub fn landed(c: &mut Create, uuid: &str, glue: Vec<Glue>, chassis: Vec<Key>, laid: Vec<(Key, String)>) {
    let Some(was) = c.carried.remove(uuid).filter(|w| !w.is_empty()) else { return };
    // (One that goes to and fro all day leaves one row for each end, and those since the world was last saved.)
    let now = server::game_time();
    let same = |l: &Landed| l.was == was && now.abs_diff(l.when) > SAVED;
    c.landed.iter().filter(|l| same(l)).for_each(|l| delete(&l.uuid));
    c.landed.retain(|l| !same(l));
    let l = Landed { uuid: uuid.to_string(), was, when: now, glue, chassis, laid };
    write(uuid, encode(&l.was, Some(&l)));
    c.landed.push(l);
}

/// A structure is gone for good.
pub fn forget(c: &mut Create, uuid: &str) {
    if c.carried.remove(uuid).is_some_and(|w| !w.is_empty()) {
        delete(uuid);
    }
}

/// A structure goes on as another one, in another dimension.
pub fn rename(c: &mut Create, old: &str, new: &str) {
    if let Some(mut was) = c.carried.remove(old) {
        if !was.is_empty() {
            // (After a crash it may be back under its old name.)
            let l = Landed { uuid: old.to_string(), was: was.clone(), when: server::game_time(), glue: Vec::new(), chassis: Vec::new(), laid: Vec::new() };
            write(old, encode(&l.was, Some(&l)));
            c.landed.push(l);
        }
        was.home = None;
        was.telling.clear();
        was.own.clear();
        lifted(c, new.to_string(), was);
    }
}

/// Whether something is noted for the block at `k`.
fn known(c: &Create, k: &Key) -> bool {
    c.parts.contains_key(k) || c.vault_of.contains_key(k) || c.tank_of.contains_key(k) || crate::processing::saved(k).is_some()
}

/// Before the machines move: after a crash, blocks that stand where they were picked up get
/// their glue and slime again.
pub fn tick(c: &mut Create) {
    if c.tick % 1200 == 600 && !c.landed.is_empty() {
        let now = server::game_time();
        let (old, young): (Vec<Landed>, Vec<Landed>) = std::mem::take(&mut c.landed).into_iter().partition(|l| now.abs_diff(l.when) > KEPT);
        old.iter().for_each(|l| delete(&l.uuid));
        c.landed = young;
    }
    for laid in std::mem::take(&mut c.ghosts) {
        if !laid.iter().all(|(k, _)| world::loaded(k)) {
            c.ghosts.push(laid);
            continue;
        }
        let ghosts: Vec<(Key, String)> = laid.into_iter().filter(|(k, id)| world::id(&contraption::block(k.0, k.1)) != id && known(c, k)).collect();
        contraption::forget_ghosts(c, &ghosts);
    }
    for (uuid, w) in std::mem::take(&mut c.unsure) {
        let Some((dim, home)) = w.home else { continue };
        if !w.telling.iter().all(|(p, _)| world::loaded(&(dim, add(home, *p)))) {
            c.unsure.push((uuid, w));
            continue;
        }
        if !w.telling.iter().all(|(p, id)| world::id(&contraption::block(dim, add(home, *p))) == id) {
            continue;
        }
        // Its machines stand there again too, and were forgotten when they were picked up.
        let fresh: std::collections::HashSet<Pos> = w.own.iter().map(|o| o.0).filter(|p| !known(c, &(dim, add(home, *p)))).collect();
        for (p, id) in &w.own {
            let k = (dim, add(home, *p));
            let s = contraption::block(dim, k.1);
            if world::id(&s) == id && fresh.contains(p) {
                c.changed(crate::state::block_pos(&k), "minecraft:air", &s);
            }
        }
        if !fresh.is_empty() {
            contraption::unpack(c, &uuid, dim, &|r| add(home, r), &|r| fresh.contains(&r));
        }
        for (a, b) in &w.glue {
            contraption::add_glue(c, dim, add(home, *a), add(home, *b));
        }
        for (p, ch) in &w.chassis {
            contraption::set_chassis(c, (dim, add(home, *p)), *ch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_read_as_they_are_written() {
        let p = Pos::new;
        let mut was = Carried { chassis: vec![(p(0, 1, 0), Chassis { sticky: 5, range: 3 })], glue: vec![(p(-1, -2, 0), p(1, 5, 0))], ..Carried::default() };
        was.from((1, p(7, -3, 9)), &(0..20).map(|i| (p(0, i, 0), if i == 7 { "create:mechanical_drill[facing=up]" } else { "minecraft:oak_log[axis=y]" }.to_string())).collect::<Vec<_>>());
        assert!(was.telling.len() <= TELLING && was.telling[0] == (p(0, 0, 0), "minecraft:oak_log".into()));
        assert_eq!(was.own, [(p(0, 7, 0), "create:mechanical_drill".to_string())]);
        assert_eq!(decode("a", &encode(&was, None)), (was.clone(), None));
        let l = Landed { uuid: "a".into(), was: was.clone(), when: 77, glue: vec![Glue { dim: 1, min: p(6, 0, 9), max: p(8, 7, 9) }], chassis: vec![(1, p(2, 2, 2))], laid: vec![((1, p(7, 4, 9)), "create:mechanical_drill".into())] };
        assert_eq!(decode("a", &encode(&was, Some(&l))), (was, Some(l)));
    }
}
