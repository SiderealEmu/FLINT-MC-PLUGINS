//! What a plugin saves lies beside the world, not in it. When the owner of a server begins a new
//! world, the plugin's storage and database still hold the places of the old one.
//!
//! A plugin names what it saved about the world as the first thing in `enable`, before it reads
//! any of it: [`storage`] for keys, [`tables`] for its database. If the server has another world
//! than last time, all that is set aside, and comes back when the server goes back to that world.
//! What is about players or the server is not named, and stays.
//!
//! It is another world when its seed is another one, or when it is brand new. Without either it is
//! taken for the same world: rather keep something old than lose something. So the first start with
//! this keeps all there is, unless the world is brand new.
//!
//! (`maps` and `horizons` are built with other versions of `flint-plugin` and take this file in as
//! a module.)

use flint_plugin::{DbValue, db, info, server, storage, warn};
use std::sync::atomic::{AtomicBool, Ordering};

/// So many worlds are kept, besides the one that is running.
const KEPT: usize = 3;

/// Which world the plugin finds itself in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum World {
    /// The one it was in last time (or the first it knows of).
    Same,
    /// One it does not know. Nothing it named is there any more.
    New,
    /// One it was in before. What it named is there again.
    Back,
}

/// A world the plugin has something of: its number and its seed.
type Known = (i64, String);

#[derive(Debug, PartialEq)]
enum Step {
    Stay,
    /// This is the first world the plugin knows of. What it has belongs to it.
    Begin,
    /// Set aside what there is, and take back what belongs to that world, if any.
    Leave(Option<i64>),
}

/// `now` is the world of last time, `aside` those before, `bare` says that this one is brand new.
fn step(now: Option<&Known>, aside: &[Known], seed: &str, bare: bool) -> Step {
    match now {
        Some((_, s)) if s == seed && !bare => Step::Stay,
        None if !bare => Step::Begin,
        // A brand new world is none of those before, even with the seed of one.
        _ => Step::Leave(aside.iter().filter(|w| !bare && w.1 == seed).map(|w| w.0).max()),
    }
}

/// Which of the worlds set aside are too many.
fn too_many(mut aside: Vec<Known>) -> Vec<i64> {
    aside.sort();
    aside.truncate(aside.len().saturating_sub(KEPT));
    aside.into_iter().map(|w| w.0).collect()
}

fn seed() -> String {
    server::get_server_info().seed.to_string()
}

/// Whether the world is brand new: no time has passed and none of its land was ever saved. That is
/// also how a world comes back that was lost because the server was killed before it saved.
fn bare() -> bool {
    server::game_time() < 100 && server::online_players().is_empty() && server::dimensions().iter().all(|d| server::saved_regions(d.dimension).is_empty())
}

/// Says it once, for a plugin with both a storage and a database.
fn tell(world: World) {
    static TOLD: AtomicBool = AtomicBool::new(false);
    if world == World::Same || TOLD.swap(true, Ordering::Relaxed) {
        return;
    }
    match world {
        World::Same => {}
        World::New => info!("this is a new world: what was saved about the one before is set aside, and comes back with it"),
        World::Back => info!("this world was here before: what was saved about it is back"),
    }
}

// ----- the plugin's storage -----

const NOW: &str = "worlds/now";
const ASIDE: &str = "worlds/aside/";

fn within(n: i64) -> String {
    format!("worlds/{n}/")
}

/// Gives a key another name. The old one goes first, since the storage may be nearly full.
fn rename(from: &str, to: &str) {
    let Some(v) = storage::get(from) else { return };
    storage::delete(from);
    if let Err(e) = storage::set(to, &v) {
        warn!("{from} of another world could not be kept: {e}");
    }
}

/// For what lies in the plugin's storage. `names` are keys, or beginnings of keys if they end in
/// `/` or `:`.
pub fn storage(names: &[&str]) -> World {
    let seed = seed();
    let now: Option<Known> = storage::get(NOW).and_then(|t| t.split_once(' ').and_then(|(n, s)| Some((n.parse().ok()?, s.to_string()))));
    let aside: Vec<Known> = storage::keys(ASIDE).iter().filter_map(|k| Some((k[ASIDE.len()..].parse().ok()?, storage::get(k)?))).collect();
    let next = aside.iter().chain(&now).map(|w| w.0).max().unwrap_or(0) + 1;
    let begin = |n: i64| {
        if let Err(e) = storage::set(NOW, format!("{n} {seed}")) {
            warn!("cannot note which world this is: {e}");
        }
    };
    let world = match step(now.as_ref(), &aside, &seed, bare()) {
        Step::Stay => World::Same,
        Step::Begin => {
            begin(next);
            World::Same
        }
        Step::Leave(back) => {
            let ours: Vec<String> = names
                .iter()
                .flat_map(|n| if n.ends_with(['/', ':']) { storage::keys(n) } else { storage::get(n).map(|_| n.to_string()).into_iter().collect() })
                .collect();
            let known = now.is_some();
            let (old, was) = now.unwrap_or((next, "?".into()));
            if !ours.is_empty() {
                for k in &ours {
                    rename(k, &(within(old) + k));
                }
                if let Err(e) = storage::set(&format!("{ASIDE}{old}"), was) {
                    warn!("cannot note which world was before: {e}");
                }
            }
            if let Some(n) = back {
                for k in storage::keys(&within(n)) {
                    rename(&k, &k[within(n).len()..]);
                }
                storage::delete(&format!("{ASIDE}{n}"));
            }
            begin(back.unwrap_or(next + 1));
            let left = aside.into_iter().filter(|w| Some(w.0) != back).chain((!ours.is_empty()).then(|| (old, String::new())));
            for n in too_many(left.collect()) {
                storage::keys(&within(n)).iter().for_each(|k| storage::delete(k));
                storage::delete(&format!("{ASIDE}{n}"));
            }
            match back {
                Some(_) => World::Back,
                None if known || !ours.is_empty() => World::New,
                None => World::Same,
            }
        }
    };
    tell(world);
    world
}

// ----- the plugin's database -----

fn is_there(table: &str) -> Result<bool, String> {
    Ok(db::query_value("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?", &[table.into()])?.is_some())
}

fn is_empty(table: &str) -> Result<bool, String> {
    Ok(!is_there(table)? || db::query_value(&format!("SELECT 1 FROM {table} LIMIT 1"), &[])?.is_none())
}

/// Gives a table another name. Its indexes go, as they would keep theirs: the plugin makes them
/// again with the table.
fn rename_table(from: &str, to: &str) -> Result<(), String> {
    if !is_there(from)? {
        return Ok(());
    }
    for r in db::query("SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = ? AND sql IS NOT NULL", &[from.into()])?.rows {
        db::execute(&format!("DROP INDEX \"{}\"", r[0].as_str().unwrap_or_default()), &[])?;
    }
    db::execute(&format!("ALTER TABLE {from} RENAME TO {to}"), &[])?;
    Ok(())
}

/// For what lies in the plugin's database. To be called before the plugin makes its tables, as
/// those named are not there any more in a new world.
pub fn tables(names: &[&str]) -> Result<World, String> {
    let world = db::transaction(|| in_tables(names))?;
    tell(world);
    Ok(world)
}

fn in_tables(names: &[&str]) -> Result<World, String> {
    db::execute("CREATE TABLE IF NOT EXISTS worlds (n INTEGER PRIMARY KEY, seed TEXT NOT NULL, now INTEGER NOT NULL)", &[])?;
    let seed = seed();
    let (mut now, mut aside) = (None, Vec::new());
    for r in db::query("SELECT n, seed, now FROM worlds", &[])?.rows {
        let w: Known = (r[0].as_i64().unwrap_or(0), r[1].as_str().unwrap_or_default().to_string());
        if r[2].as_i64() == Some(1) { now = Some(w) } else { aside.push(w) }
    }
    let next = aside.iter().chain(&now).map(|w| w.0).max().unwrap_or(0) + 1;
    let begin = |n: i64| db::execute("INSERT OR REPLACE INTO worlds (n, seed, now) VALUES (?, ?, 1)", &[n.into(), seed.as_str().into()]);
    let back = match step(now.as_ref(), &aside, &seed, bare()) {
        Step::Stay => return Ok(World::Same),
        Step::Begin => {
            begin(next)?;
            return Ok(World::Same);
        }
        Step::Leave(back) => back,
    };
    let known = now.is_some();
    let (old, was) = now.unwrap_or((next, "?".into()));
    let mut full = false;
    for t in names {
        full |= !is_empty(t)?;
    }
    for t in names {
        if full {
            rename_table(t, &format!("world{old}_{t}"))?;
        } else {
            db::execute(&format!("DROP TABLE IF EXISTS {t}"), &[])?;
        }
    }
    db::execute("DELETE FROM worlds WHERE n = ?", &[old.into()])?;
    if full {
        db::execute("INSERT INTO worlds (n, seed, now) VALUES (?, ?, 0)", &[old.into(), DbValue::from(was)])?;
        aside.push((old, String::new()));
    }
    if let Some(n) = back {
        for t in names {
            rename_table(&format!("world{n}_{t}"), t)?;
        }
        aside.retain(|w| w.0 != n);
    }
    begin(back.unwrap_or(next + 1))?;
    for n in too_many(aside) {
        for t in names {
            db::execute(&format!("DROP TABLE IF EXISTS world{n}_{t}"), &[])?;
        }
        db::execute("DELETE FROM worlds WHERE n = ?", &[n.into()])?;
    }
    Ok(match back {
        Some(_) => World::Back,
        None if known || full => World::New,
        None => World::Same,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(n: i64, seed: &str) -> Known {
        (n, seed.into())
    }

    #[test]
    fn the_same_world_keeps_everything() {
        assert_eq!(step(Some(&w(1, "5")), &[], "5", false), Step::Stay);
        assert_eq!(step(None, &[], "5", false), Step::Begin, "an update on a world that is there already");
    }

    #[test]
    fn a_new_world_begins_with_nothing() {
        assert_eq!(step(Some(&w(1, "5")), &[], "6", false), Step::Leave(None));
        assert_eq!(step(Some(&w(1, "5")), &[], "5", true), Step::Leave(None), "a new world with the same seed");
        assert_eq!(step(None, &[], "5", true), Step::Leave(None), "an update and a new world at once");
        assert_eq!(step(Some(&w(2, "6")), &[w(1, "5")], "5", true), Step::Leave(None), "the seed of a world before, but new");
    }

    #[test]
    fn a_world_from_before_gets_its_own_back() {
        let aside = [w(1, "5"), w(2, "7"), w(3, "5")];
        assert_eq!(step(Some(&w(4, "6")), &aside, "5", false), Step::Leave(Some(3)));
    }

    #[test]
    fn the_oldest_go_first() {
        assert!(too_many(vec![w(3, ""), w(1, ""), w(2, "")]).is_empty());
        assert_eq!(too_many(vec![w(5, ""), w(1, ""), w(2, ""), w(4, "")]), [1]);
    }
}
