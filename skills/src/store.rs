//! Players' levels, in the plugin's database.

use crate::data::{ABILITIES, COUNT, Skill};
use flint_plugin::prelude::*;
use flint_plugin::warn;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS players (
    uuid TEXT PRIMARY KEY, name TEXT NOT NULL, abilities INTEGER NOT NULL DEFAULT 1, bars INTEGER NOT NULL DEFAULT 1,
    sidebar INTEGER NOT NULL DEFAULT 0, notices INTEGER NOT NULL DEFAULT 1, god INTEGER NOT NULL DEFAULT 0, cooldowns TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS players_name ON players (name COLLATE NOCASE);
CREATE TABLE IF NOT EXISTS levels (
    uuid TEXT NOT NULL, skill TEXT NOT NULL, level INTEGER NOT NULL, xp REAL NOT NULL, PRIMARY KEY (uuid, skill)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS levels_top ON levels (skill, level DESC, xp DESC);
CREATE TABLE IF NOT EXISTS placed (dim TEXT NOT NULL, x INTEGER NOT NULL, z INTEGER NOT NULL, blocks BLOB NOT NULL, PRIMARY KEY (dim, x, z)) WITHOUT ROWID;
";

pub fn open() -> Result<(), String> {
    db::batch(SCHEMA).map_err(|e| format!("cannot open the database: {e}"))
}

/// What is kept about a player.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub levels: [u32; COUNT],
    pub xp: [f64; COUNT],
    /// Abilities ready with a right-click.
    pub abilities: bool,
    pub bars: bool,
    pub sidebar: bool,
    pub notices: bool,
    pub god: bool,
    /// When each ability can be used again (seconds since 1970).
    pub cooldowns: [u64; ABILITIES],
    pub dirty: bool,
    /// The level and experience of each skill as the database has them, so that only what
    /// changed is written.
    kept: [Option<(u32, f64)>; COUNT],
}

impl Default for Profile {
    fn default() -> Profile {
        Profile { levels: [0; COUNT], xp: [0.0; COUNT], abilities: true, bars: true, sidebar: false, notices: true, god: false, cooldowns: [0; ABILITIES], dirty: false, kept: [None; COUNT] }
    }
}

impl Profile {
    pub fn power(&self) -> u32 {
        self.levels.iter().sum()
    }

    /// The profile of a player seen before.
    pub fn load(uuid: &str) -> Result<Option<Profile>, String> {
        let rows = db::query("SELECT abilities, bars, sidebar, notices, god, cooldowns FROM players WHERE uuid = ?", &[uuid.into()])?;
        let Some(r) = rows.rows.first() else { return Ok(None) };
        let flag = |i: usize| r[i].as_i64().unwrap_or(0) != 0;
        let mut p = Profile { abilities: flag(0), bars: flag(1), sidebar: flag(2), notices: flag(3), god: flag(4), ..Profile::default() };
        for (i, c) in r[5].as_str().unwrap_or("").split(',').enumerate().take(ABILITIES) {
            p.cooldowns[i] = c.parse().unwrap_or(0);
        }
        for row in db::query("SELECT skill, level, xp FROM levels WHERE uuid = ?", &[uuid.into()])?.rows {
            let Some(s) = row[0].as_str().and_then(|s| Skill::ALL.into_iter().find(|k| k.key() == s)) else { continue };
            let (level, xp) = (row[1].as_i64().unwrap_or(0).max(0) as u32, row[2].as_f64().unwrap_or(0.0).max(0.0));
            (p.levels[s.i()], p.xp[s.i()], p.kept[s.i()]) = (level, xp, Some((level, xp)));
        }
        Ok(Some(p))
    }

    /// The name of a player seen before.
    pub fn name_of(uuid: &str) -> Option<String> {
        Some(db::query_value("SELECT name FROM players WHERE uuid = ?", &[uuid.into()]).ok()??.as_str()?.to_string())
    }

    pub fn save(&mut self, uuid: &str, name: &str) {
        let r = db::transaction(|| {
            let cd: Vec<String> = self.cooldowns.iter().map(u64::to_string).collect();
            db::execute(
                "INSERT INTO players (uuid, name, abilities, bars, sidebar, notices, god, cooldowns) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (uuid) DO UPDATE SET name = ?2, abilities = ?3, bars = ?4, sidebar = ?5, notices = ?6, god = ?7, cooldowns = ?8",
                &[
                    uuid.into(),
                    name.into(),
                    (self.abilities as i64).into(),
                    (self.bars as i64).into(),
                    (self.sidebar as i64).into(),
                    (self.notices as i64).into(),
                    (self.god as i64).into(),
                    cd.join(",").as_str().into(),
                ],
            )?;
            for s in Skill::ALL.into_iter().filter(|s| self.kept[s.i()] != Some((self.levels[s.i()], self.xp[s.i()]))) {
                db::execute(
                    "INSERT OR REPLACE INTO levels (uuid, skill, level, xp) VALUES (?, ?, ?, ?)",
                    &[uuid.into(), s.key().as_str().into(), (self.levels[s.i()] as i64).into(), self.xp[s.i()].into()],
                )?;
            }
            Ok(())
        });
        match r {
            Ok(()) => {
                self.dirty = false;
                self.kept = std::array::from_fn(|i| Some((self.levels[i], self.xp[i])));
            }
            // It stays dirty: the next round tries again.
            Err(e) => warn!("cannot save {name}: {e}"),
        }
    }
}

/// The UUID and name of a player who has been here, by name.
pub fn find(name: &str) -> Option<(String, String)> {
    let rows = db::query("SELECT uuid, name FROM players WHERE name = ? COLLATE NOCASE ORDER BY rowid DESC LIMIT 1", &[name.into()]).ok()?;
    let r = rows.rows.first()?;
    Some((r[0].as_str()?.to_string(), r[1].as_str()?.to_string()))
}

pub fn forget(uuid: &str) -> Result<(), String> {
    db::transaction(|| {
        db::execute("DELETE FROM levels WHERE uuid = ?", &[uuid.into()])?;
        db::execute("DELETE FROM players WHERE uuid = ?", &[uuid.into()])?;
        Ok(())
    })
}

/// A page of the best players in a skill, or in all of them together: (name, level).
pub fn top(skill: Option<Skill>, page: u32, size: u32) -> Vec<(String, i64)> {
    let skip = (page.max(1) - 1) * size;
    let rows = match skill {
        Some(s) => db::query(
            "SELECT p.name, l.level FROM levels l JOIN players p ON p.uuid = l.uuid WHERE l.skill = ? AND l.level > 0 ORDER BY l.level DESC, l.xp DESC, p.name LIMIT ? OFFSET ?",
            &[s.key().as_str().into(), (size as i64).into(), (skip as i64).into()],
        ),
        None => db::query(
            "SELECT p.name, SUM(l.level) AS total FROM levels l JOIN players p ON p.uuid = l.uuid GROUP BY l.uuid HAVING total > 0 ORDER BY total DESC, p.name LIMIT ? OFFSET ?",
            &[(size as i64).into(), (skip as i64).into()],
        ),
    };
    match rows {
        Ok(r) => r.rows.iter().filter_map(|r| Some((r[0].as_str()?.to_string(), r[1].as_i64()?))).collect(),
        Err(e) => {
            warn!("cannot read the leaderboard: {e}");
            Vec::new()
        }
    }
}

/// A player's place in a skill, or in all of them together. None while they are at level 0.
pub fn place(uuid: &str, skill: Option<Skill>) -> Option<i64> {
    let v = match skill {
        Some(s) => db::query_value(
            "SELECT 1 + (SELECT COUNT(*) FROM levels o WHERE o.skill = l.skill AND (o.level, o.xp) > (l.level, l.xp)) FROM levels l WHERE l.uuid = ? AND l.skill = ? AND l.level > 0",
            &[uuid.into(), s.key().as_str().into()],
        ),
        None => db::query_value(
            "WITH t AS (SELECT uuid, SUM(level) AS total FROM levels GROUP BY uuid)
             SELECT 1 + (SELECT COUNT(*) FROM t o WHERE o.total > t.total) FROM t WHERE t.uuid = ? AND t.total > 0",
            &[uuid.into()],
        ),
    };
    v.ok()??.as_i64()
}

