//! What rolls, saved: the loads of minecarts, trains, and the couplings between carts. Each has
//! a row under a name that lasts (the uuid of its structure; entity numbers don't), with all
//! that the world doesn't know of it, and goes on with it after a restart, where its entities
//! are.
//!
//! When the server is killed, the world comes back older than these rows. So a row stays for a
//! while after its structure was put down: if the structure is on its way again, so is its row.

use crate::contraption;
use crate::plugin::Create;
use crate::{cart, coupling, train};
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::collections::{HashMap, HashSet};

/// How long a row stays after its end, in ticks. The world is saved more often than that.
const KEPT: u64 = 18_000;
/// How long to look after land was loaded, in ticks.
const LOOK: u64 = 100;
/// How often what changes all the time is written.
const EVERY: u64 = 100;

/// A row that waits for its entities.
#[derive(Clone, Debug)]
pub struct Waiting {
    pub name: String,
    pub data: String,
    /// For how long one of them was there without the others, with players about.
    pub alone: u32,
}

fn write(name: &str, data: &str, gone: u64) {
    if let Err(e) = db::execute("INSERT OR REPLACE INTO rides (name, data, gone) VALUES (?, ?, ?)", &[name.into(), data.into(), (gone as i64).into()]) {
        warn!("a cart or train could not be saved: {e}");
    }
}

/// Reads what was under way; after a server was killed also what had ended shortly before.
pub fn load(c: &mut Create) -> Result<(), String> {
    db::batch("CREATE TABLE IF NOT EXISTS rides (name TEXT PRIMARY KEY, data TEXT NOT NULL, gone INTEGER NOT NULL)")?;
    if !c.killed {
        db::batch("DELETE FROM rides WHERE gone > 0")?;
    }
    for r in db::query("SELECT name, data FROM rides", &[])?.rows {
        let (Some(name), Some(data)) = (r[0].as_str(), r[1].as_str()) else { continue };
        if name.starts_with(coupling::ROW) {
            coupling::load(data);
        } else {
            c.ride_orphans.push(Waiting { name: name.to_string(), data: data.to_string(), alone: 0 });
        }
    }
    c.ride_until = LOOK;
    Ok(())
}

/// Land was loaded: what waits may be there.
pub fn land_loaded(c: &mut Create) {
    c.ride_until = c.tick + LOOK;
}

/// Every uuid that something waits for.
pub fn awaited(c: &Create) -> HashSet<String> {
    c.ride_orphans.iter().flat_map(|w| std::iter::once(w.name.clone()).chain(train::uuids_of(&w.data))).collect()
}

/// Whether the load of this cart may still turn up.
pub fn awaits_load(c: &Create, cart: &str) -> bool {
    c.tick <= c.ride_until && c.ride_orphans.iter().any(|w| cart::is_row_of(&w.data, cart))
}

pub fn tick(c: &mut Create) {
    if !c.ride_orphans.is_empty() && c.tick <= c.ride_until && c.tick % 2 == 0 {
        find(c);
    }
    sync(c, c.tick % EVERY == 0);
    if c.tick % 1200 == 700 {
        let now = server::game_time() as i64;
        // (Those that still wait after a crash stay until the next start.)
        let waits: HashSet<&String> = c.ride_orphans.iter().map(|w| &w.name).collect();
        if waits.is_empty() {
            let _ = db::execute("DELETE FROM rides WHERE gone > 0 AND gone < ?", &[(now - KEPT as i64).into()]);
        }
    }
}

fn find(c: &mut Create) {
    let here: HashMap<String, i32> = server::structures().into_iter().map(|id| (contraption::uuid(id), id)).collect();
    if here.is_empty() {
        return;
    }
    for mut w in std::mem::take(&mut c.ride_orphans) {
        let found = if w.data.starts_with(train::ROW) { train::resume(c, &mut w, &here) } else { cart::resume(c, &mut w, &here) };
        if found {
            write(&w.name, &w.data, 0);
            c.rolling.insert(w.name, w.data);
        } else {
            c.ride_orphans.push(w);
        }
    }
}

/// Writes what began, ended or (if `all`) changed since the last time.
pub fn sync(c: &mut Create, all: bool) {
    let mut now: HashMap<String, Option<String>> = HashMap::new();
    for m in c.mounts.values() {
        let new = all || !c.rolling.contains_key(&m.name);
        now.insert(m.name.clone(), new.then(|| cart::row(m)));
    }
    for t in c.trains.values() {
        let Some(name) = t.uuids.first() else { continue };
        let new = all || !c.rolling.contains_key(name);
        now.insert(name.clone(), new.then(|| train::row(t, c.tick)));
    }
    now.extend(coupling::rows().into_iter().map(|(name, data)| {
        let new = all || !c.rolling.contains_key(&name);
        (name, new.then_some(data))
    }));
    let ended: Vec<String> = c.rolling.keys().filter(|n| !now.contains_key(*n)).cloned().collect();
    for name in ended {
        if let Some(data) = c.rolling.remove(&name) {
            write(&name, &data, server::game_time().max(1));
        }
    }
    for (name, data) in now {
        let Some(data) = data else { continue };
        if c.rolling.get(&name) != Some(&data) {
            write(&name, &data, 0);
            c.rolling.insert(name, data);
        }
    }
}
