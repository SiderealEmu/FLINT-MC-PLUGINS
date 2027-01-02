//! What the machines of moving structures hold, by the structure's uuid: vaults, tanks, belts,
//! deployers' hands. In the database, which has a thing as soon as it is written. (The plugin's
//! storage, where this was until 0.1.27, is written only now and then: when the server was
//! killed, a vault that had just been picked up was neither in the world nor there.)
//!
//! The first time something is kept it is written at once, then once a second at most.

use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// The names that were in the plugin's storage.
pub const OLD: [&str; 3] = ["cargo/", "cargofluid/", "cargobelt/"];
/// How many ticks may pass before what changed is written.
const EVERY: u64 = 20;

#[derive(Default)]
struct Kept {
    all: HashMap<String, String>,
    waiting: HashSet<String>,
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::default();
}

fn write(name: &str, data: &str) -> bool {
    let done = db::execute("INSERT OR REPLACE INTO kept (name, data) VALUES (?, ?)", &[name.into(), data.into()]);
    if let Err(e) = &done {
        warn!("what a moving structure holds could not be saved: {e}");
    }
    done.is_ok()
}

pub fn load() -> Result<(), String> {
    db::batch("CREATE TABLE IF NOT EXISTS kept (name TEXT PRIMARY KEY, data TEXT NOT NULL)")?;
    for name in OLD.iter().flat_map(|p| storage::keys(p)) {
        if storage::get(&name).is_some_and(|v| write(&name, &v)) {
            storage::delete(&name);
        }
    }
    let rows = db::query("SELECT name, data FROM kept", &[])?.rows;
    KEPT.with(|k| k.borrow_mut().all.extend(rows.iter().filter_map(|r| Some((r[0].as_str()?.to_string(), r[1].as_str()?.to_string())))));
    Ok(())
}

pub fn get(name: &str) -> Option<String> {
    KEPT.with(|k| k.borrow().all.get(name).cloned())
}

pub fn set(name: &str, data: String) {
    let first = KEPT.with(|k| {
        let mut k = k.borrow_mut();
        let first = k.all.insert(name.to_string(), data.clone()).is_none();
        if !first {
            k.waiting.insert(name.to_string());
        }
        first
    });
    if first {
        write(name, &data);
    }
}

pub fn delete(name: &str) {
    let was = KEPT.with(|k| {
        let mut k = k.borrow_mut();
        k.waiting.remove(name);
        k.all.remove(name).is_some()
    });
    if was {
        let _ = db::execute("DELETE FROM kept WHERE name = ?", &[name.into()]);
    }
}

pub fn names(prefix: &str) -> Vec<String> {
    KEPT.with(|k| k.borrow().all.keys().filter(|n| n.starts_with(prefix)).cloned().collect())
}

pub fn tick(tick: u64) {
    if tick % EVERY == 7 {
        flush();
    }
}

/// Writes all that waits.
pub fn flush() {
    let waiting = KEPT.with(|k| std::mem::take(&mut k.borrow_mut().waiting));
    for name in waiting {
        if let Some(data) = get(&name) {
            write(&name, &data);
        }
    }
}
