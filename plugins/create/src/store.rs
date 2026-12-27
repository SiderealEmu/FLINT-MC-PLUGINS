//! What machines hold, written to the database once a second at most. Every write is a
//! transaction of its own to SQLite, and a millstone or basin that works changes what it holds
//! many times a second: so the newest of each place is kept here and all of them are written
//! together, by the timer and when the plugin stops. A place's first row is written at once, so
//! that a machine just put down is never forgotten.

use crate::state::Key;
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// The tables of places: `dim, x, y, z` and two texts.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Table {
    /// Kinetic parts: their block and their state.
    Parts,
    /// Everything else: what kind of thing it is and what it holds.
    Things,
}

type Row = (String, String);

/// How many ticks may pass before what changed is written.
const EVERY: u64 = 20;
/// Rows in one statement.
const TOGETHER: usize = 100;

thread_local! {
    static WAITING: RefCell<HashMap<(Table, Key), Row>> = RefCell::default();
    /// The places written since the plugin started.
    static WRITTEN: RefCell<HashSet<(Table, Key)>> = RefCell::default();
}

/// Keeps this as what the place holds; it is written soon, or at once if it is the first.
pub fn put(table: Table, k: &Key, first: String, data: String) {
    if WRITTEN.with(|w| w.borrow_mut().insert((table, *k))) {
        write(table, &[(k, &(first, data))]);
        return;
    }
    WAITING.with(|w| w.borrow_mut().insert((table, *k), (first, data)));
}

/// What waits to be written for a place.
pub fn waiting(table: Table, k: &Key) -> Option<Row> {
    WAITING.with(|w| w.borrow().get(&(table, *k)).cloned())
}

/// The place holds nothing any more.
pub fn delete(table: Table, k: &Key) {
    WAITING.with(|w| w.borrow_mut().remove(&(table, *k)));
    WRITTEN.with(|w| w.borrow_mut().remove(&(table, *k)));
    let name = match table {
        Table::Parts => "parts",
        Table::Things => "things",
    };
    let _ = db::execute(&format!("DELETE FROM {name} WHERE dim = ? AND x = ? AND y = ? AND z = ?"), &place(k));
}

pub fn tick(tick: u64) {
    if tick % EVERY == 11 {
        flush();
    }
}

/// Writes all that waits.
pub fn flush() {
    let rows = WAITING.with(|w| std::mem::take(&mut *w.borrow_mut()));
    for table in [Table::Parts, Table::Things] {
        let rows: Vec<_> = rows.iter().filter(|((t, _), _)| *t == table).map(|((_, k), row)| (k, row)).collect();
        for some in rows.chunks(TOGETHER) {
            write(table, some);
        }
    }
}

fn write(table: Table, rows: &[(&Key, &Row)]) {
    let values: Vec<DbValue> = rows.iter().flat_map(|(k, (first, data))| place(k).into_iter().chain([first.as_str().into(), data.as_str().into()])).collect();
    if let Err(e) = db::execute(&insert(table, rows.len()), &values) {
        warn!("could not save what {} places hold: {e}", rows.len());
    }
}

fn insert(table: Table, rows: usize) -> String {
    let into = match table {
        Table::Parts => "parts (dim, x, y, z, block, data)",
        Table::Things => "things (dim, x, y, z, kind, data)",
    };
    format!("INSERT OR REPLACE INTO {into} VALUES {}", vec!["(?, ?, ?, ?, ?, ?)"; rows].join(", "))
}

fn place(k: &Key) -> [DbValue; 4] {
    [(k.0 as i64).into(), (k.1.x as i64).into(), (k.1.y as i64).into(), (k.1.z as i64).into()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinetics::Pos;

    #[test]
    fn the_newest_of_a_place_waits() {
        let k = (0, Pos::new(1, 2, 3));
        // (Not the first, which would be written at once.)
        WRITTEN.with(|w| w.borrow_mut().extend([(Table::Things, k), (Table::Parts, k)]));
        put(Table::Things, &k, "basin".into(), "a".into());
        put(Table::Things, &k, "basin".into(), "b".into());
        put(Table::Parts, &k, "create:millstone".into(), "t=4".into());
        assert_eq!(waiting(Table::Things, &k), Some(("basin".into(), "b".into())));
        assert_eq!(WAITING.with(|w| w.borrow().len()), 2);
    }

    #[test]
    fn a_statement_for_many_rows() {
        assert_eq!(insert(Table::Things, 2), "INSERT OR REPLACE INTO things (dim, x, y, z, kind, data) VALUES (?, ?, ?, ?, ?, ?), (?, ?, ?, ?, ?, ?)");
    }
}
