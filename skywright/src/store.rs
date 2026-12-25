//! What has to survive a restart, in the plugin's database: ships in the air with all their
//! blocks, and the fuel and winding of boxes, engines and springs that stand in the world.

use crate::course::Course;
use crate::flight::Motion;
use crate::hull::{Block, Cell};
use crate::world;
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::collections::HashMap;

/// A block's place, as a key.
pub type Spot = (i64, i32, i32, i32);

pub fn spot(p: &BlockPos) -> Spot {
    (world::dim_id(p.dimension), p.x, p.y, p.z)
}

/// Where a ship stood as blocks: her helm, and how far round she was turned since then.
/// (The world is only written every few minutes, this database at once. After a crash the
/// world may still hold a ship at a berth she has left.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Berth {
    pub helm: Cell,
    pub quarters: i32,
}

impl Berth {
    /// The block of the world a cell of the hull was at.
    pub fn cell(&self, c: Cell) -> Cell {
        let (x, z) = match self.quarters.rem_euclid(4) {
            0 => (c[0], c[2]),
            1 => (-c[2], c[0]),
            2 => (-c[0], -c[2]),
            _ => (c[2], -c[0]),
        };
        [self.helm[0] + x, self.helm[1] + c[1], self.helm[2] + z]
    }

    /// The same berth, told from a hull that has been turned by `quarters`.
    pub fn seen_from(&self, quarters: i32) -> Berth {
        Berth { quarters: (self.quarters - quarters).rem_euclid(4), ..*self }
    }
}

fn write_berths(b: &[Berth]) -> String {
    b.iter().map(|b| format!("{} {} {} {}", b.helm[0], b.helm[1], b.helm[2], b.quarters)).collect::<Vec<_>>().join(";")
}

fn read_berths(s: &str) -> Vec<Berth> {
    s.split(';')
        .filter_map(|b| {
            let n: Vec<i32> = b.split(' ').filter_map(|v| v.parse().ok()).collect();
            let [x, y, z, quarters] = n[..] else { return None };
            Some(Berth { helm: [x, y, z], quarters })
        })
        .collect()
}

pub struct SavedShip {
    pub id: i64,
    /// Berths she left that the saved world may still show her at.
    pub berths: Vec<Berth>,
    /// Where she docked, if that may not be in the saved world yet.
    pub docked: Option<Berth>,
    pub name: String,
    pub dimension: Dimension,
    pub motion: Motion,
    pub hull: Vec<Block>,
    pub course: Option<Course>,
}

pub fn init() -> Result<(), String> {
    db::batch(
        "CREATE TABLE IF NOT EXISTS ships (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL, dim INTEGER NOT NULL,
            x REAL NOT NULL, y REAL NOT NULL, z REAL NOT NULL, yaw REAL NOT NULL,
            berths TEXT NOT NULL, docked TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE IF NOT EXISTS ship_blocks (
            ship INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL,
            state TEXT NOT NULL, data TEXT, charge REAL NOT NULL,
            PRIMARY KEY (ship, x, y, z)
        );
        CREATE TABLE IF NOT EXISTS charges (
            dim INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL,
            charge REAL NOT NULL, PRIMARY KEY (dim, x, y, z)
        );
        CREATE TABLE IF NOT EXISTS marks (
            dim INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL,
            name TEXT NOT NULL, PRIMARY KEY (dim, x, y, z)
        );
        CREATE TABLE IF NOT EXISTS courses (ship INTEGER PRIMARY KEY, course TEXT NOT NULL)",
    )
}

fn real(v: f64) -> DbValue {
    DbValue::Real(v)
}

/// Writes a ship that is being launched, and answers its number. `was` is the entry she had
/// before she docked, if that is still kept.
pub fn add_ship(name: &str, dimension: Dimension, m: &Motion, hull: &[Block], berths: &[Berth], was: Option<i64>) -> Result<i64, String> {
    db::transaction(|| {
        if let Some(old) = was {
            remove(old)?;
        }
        db::execute(
            "INSERT INTO ships (name, dim, x, y, z, yaw, berths) VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                name.into(),
                world::dim_id(dimension).into(),
                real(m.pos[0]),
                real(m.pos[1]),
                real(m.pos[2]),
                real(m.yaw),
                write_berths(berths).as_str().into(),
            ],
        )?;
        let id = db::last_insert_id();
        for b in hull {
            db::execute(
                "INSERT INTO ship_blocks (ship, x, y, z, state, data, charge) VALUES (?, ?, ?, ?, ?, ?, ?)",
                &[
                    id.into(),
                    (b.at[0] as i64).into(),
                    (b.at[1] as i64).into(),
                    (b.at[2] as i64).into(),
                    b.state.as_str().into(),
                    b.data.as_deref().map_or(DbValue::Null, |d| d.into()),
                    real(b.charge),
                ],
            )?;
        }
        Ok(id)
    })
}

/// Where a ship is now and what fuel it has left.
pub fn save_ship(id: i64, name: &str, m: &Motion, hull: &[Block]) {
    let r = db::transaction(|| {
        db::execute(
            "UPDATE ships SET name = ?, x = ?, y = ?, z = ?, yaw = ? WHERE id = ?",
            &[name.into(), real(m.pos[0]), real(m.pos[1]), real(m.pos[2]), real(m.yaw), id.into()],
        )?;
        for b in hull.iter().filter(|b| holds_charge(&b.state) || crate::blocks::id(&b.state) == crate::blocks::TELEGRAPH) {
            db::execute(
                "UPDATE ship_blocks SET charge = ?, state = ? WHERE ship = ? AND x = ? AND y = ? AND z = ?",
                &[real(b.charge), b.state.as_str().into(), id.into(), (b.at[0] as i64).into(), (b.at[1] as i64).into(), (b.at[2] as i64).into()],
            )?;
        }
        Ok(())
    });
    if let Err(e) = r {
        warn!("could not save ship {id}: {e}");
    }
}

/// Notes where the saved world may still show a ship, and where she docked.
pub fn set_berths(id: i64, berths: &[Berth], docked: Option<Berth>) -> Result<(), String> {
    let docked: Vec<Berth> = docked.into_iter().collect();
    db::execute("UPDATE ships SET berths = ?, docked = ? WHERE id = ?", &[write_berths(berths).as_str().into(), write_berths(&docked).as_str().into(), id.into()])?;
    Ok(())
}

/// Notes the course a ship flies by herself, or that she has none any more.
pub fn set_course(id: i64, course: Option<&Course>) {
    let r = match course {
        Some(c) => db::execute("INSERT OR REPLACE INTO courses (ship, course) VALUES (?, ?)", &[id.into(), c.write().as_str().into()]),
        None => db::execute("DELETE FROM courses WHERE ship = ?", &[id.into()]),
    };
    if let Err(e) = r {
        warn!("could not save the course of ship {id}: {e}");
    }
}

pub fn delete_ship(id: i64) -> Result<(), String> {
    db::transaction(|| remove(id))
}

fn remove(id: i64) -> Result<(), String> {
    db::execute("DELETE FROM ship_blocks WHERE ship = ?", &[id.into()])?;
    db::execute("DELETE FROM courses WHERE ship = ?", &[id.into()])?;
    db::execute("DELETE FROM ships WHERE id = ?", &[id.into()])?;
    Ok(())
}

pub fn ships() -> Result<Vec<SavedShip>, String> {
    let mut out = Vec::new();
    for r in &db::query("SELECT id, name, dim, x, y, z, yaw, berths, docked FROM ships", &[])?.rows {
        let f = |i: usize| r[i].as_f64().unwrap_or(0.0);
        let id = r[0].as_i64().unwrap_or(0);
        let mut hull = Vec::new();
        for b in &db::query("SELECT x, y, z, state, data, charge FROM ship_blocks WHERE ship = ?", &[id.into()])?.rows {
            let n = |i: usize| b[i].as_i64().unwrap_or(0) as i32;
            hull.push(Block {
                at: [n(0), n(1), n(2)],
                state: b[3].as_str().unwrap_or("minecraft:air").to_string(),
                data: b[4].as_str().map(String::from),
                charge: b[5].as_f64().unwrap_or(0.0),
            });
        }
        let course = db::query("SELECT course FROM courses WHERE ship = ?", &[id.into()])?;
        out.push(SavedShip {
            course: course.rows.first().and_then(|r| Course::read(r[0].as_str()?)),
            id,
            berths: read_berths(r[7].as_str().unwrap_or("")),
            docked: read_berths(r[8].as_str().unwrap_or("")).first().copied(),
            name: r[1].as_str().unwrap_or("").to_string(),
            dimension: world::dimension(r[2].as_i64().unwrap_or(0)),
            motion: Motion { pos: [f(3), f(4), f(5)], yaw: f(6), vel: [0.0; 3], spin: 0.0 },
            hull,
        });
    }
    Ok(out)
}

/// The parts something is kept about: those with a charge, and the marked ones.
pub const KEPT: [&str; 8] = {
    use crate::blocks::*;
    [EMBER_BOX, CLATTER_ENGINE, MAINSPRING, WEATHERGLASS, HELM, LOOKOUT, BELL, TELEGRAPH]
};

/// Blocks with a number of their own: fuel, winding, or the height a weatherglass holds.
pub fn holds_charge(state: &str) -> bool {
    use crate::blocks::*;
    matches!(id(state), EMBER_BOX | CLATTER_ENGINE | MAINSPRING | WEATHERGLASS)
}

pub fn set_charge(s: Spot, charge: f64) {
    let at = [s.0.into(), (s.1 as i64).into(), (s.2 as i64).into(), (s.3 as i64).into()];
    let [d, x, y, z] = at;
    let r = db::execute("INSERT OR REPLACE INTO charges (dim, x, y, z, charge) VALUES (?, ?, ?, ?, ?)", &[d, x, y, z, real(charge)]);
    if let Err(e) = r {
        warn!("could not save fuel: {e}");
    }
}

pub fn drop_charge(s: Spot) {
    let _ = db::execute(
        "DELETE FROM charges WHERE dim = ? AND x = ? AND y = ? AND z = ?",
        &[s.0.into(), (s.1 as i64).into(), (s.2 as i64).into(), (s.3 as i64).into()],
    );
}

pub fn charges() -> Result<HashMap<Spot, f64>, String> {
    let rows = db::query("SELECT dim, x, y, z, charge FROM charges", &[])?;
    Ok(rows
        .rows
        .iter()
        .map(|r| {
            let n = |i: usize| r[i].as_i64().unwrap_or(0);
            ((n(0), n(1) as i32, n(2) as i32, n(3) as i32), r[4].as_f64().unwrap_or(0.0))
        })
        .collect())
}

/// Blocks whose places have to be known without looking for them: helms, so that a harbour
/// bell finds the ships around it, lookouts, which have to keep watch, and the parts that
/// obey redstone.
pub fn is_marked(state: &str) -> bool {
    use crate::blocks::*;
    matches!(id(state), HELM | LOOKOUT | BELL | TELEGRAPH)
}

/// Remembers where a marked block stands. `name` is the ship's, for a helm that has one.
pub fn set_mark(s: Spot, name: &str) {
    let r = db::execute(
        "INSERT OR REPLACE INTO marks (dim, x, y, z, name) VALUES (?, ?, ?, ?, ?)",
        &[s.0.into(), (s.1 as i64).into(), (s.2 as i64).into(), (s.3 as i64).into(), name.into()],
    );
    if let Err(e) = r {
        warn!("could not note a helm or lookout: {e}");
    }
}

pub fn drop_mark(s: Spot) {
    let _ = db::execute(
        "DELETE FROM marks WHERE dim = ? AND x = ? AND y = ? AND z = ?",
        &[s.0.into(), (s.1 as i64).into(), (s.2 as i64).into(), (s.3 as i64).into()],
    );
}

pub fn marks() -> Result<HashMap<Spot, String>, String> {
    let rows = db::query("SELECT dim, x, y, z, name FROM marks", &[])?;
    Ok(rows
        .rows
        .iter()
        .map(|r| {
            let n = |i: usize| r[i].as_i64().unwrap_or(0);
            ((n(0), n(1) as i32, n(2) as i32, n(3) as i32), r[4].as_str().unwrap_or("").to_string())
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight;

    #[test]
    fn berths_are_where_docking_puts_the_blocks() {
        for quarters in 0..4 {
            let b = Berth { helm: [10, 64, -7], quarters };
            let m = Motion { pos: [10.5, 64.5, -6.5], yaw: quarters as f64 * 90.0, vel: [0.0; 3], spin: 0.0 };
            for c in [[0, 0, 0], [3, 2, -5], [-4, -1, 6]] {
                assert_eq!(b.cell(c), world::cell_of(flight::place(&m, c)));
            }
        }
    }

    #[test]
    fn a_berth_stays_put_when_the_hull_is_counted_anew() {
        // She left `old`, docked a quarter turn round, and is surveyed again there.
        let old = Berth { helm: [0, 70, 0], quarters: 0 };
        let turned = Berth { helm: [0; 3], quarters: 1 };
        for c in [[1, 0, 0], [2, 5, -3]] {
            assert_eq!(old.seen_from(1).cell(turned.cell(c)), old.cell(c));
        }
    }

    #[test]
    fn berths_read_back_as_written() {
        let b = vec![Berth { helm: [-1, 2, -3], quarters: 3 }, Berth { helm: [4, 5, 6], quarters: 0 }];
        assert_eq!(read_berths(&write_berths(&b)), b);
        assert!(read_berths("").is_empty());
    }
}
