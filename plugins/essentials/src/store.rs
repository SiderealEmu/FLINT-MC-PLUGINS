//! What stays between restarts, in the plugin's own SQLite database.

use crate::items::Saved;
use flint_plugin::{Dimension, Location, db};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Seconds since 1970.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Loc {
    /// 0 overworld, 1 nether, 2 the end.
    pub d: u8,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

impl From<Location> for Loc {
    fn from(l: Location) -> Loc {
        Loc { d: dim_number(l.dimension), x: l.x, y: l.y, z: l.z, yaw: l.yaw, pitch: l.pitch }
    }
}

impl From<Loc> for Location {
    fn from(l: Loc) -> Location {
        Location { dimension: dim_from(l.d), x: l.x, y: l.y, z: l.z, yaw: l.yaw, pitch: l.pitch }
    }
}

pub fn dim_number(d: Dimension) -> u8 {
    dims::code(d)
}

pub fn dim_from(d: u8) -> Dimension {
    dims::from_code(d)
}

impl std::fmt::Display for Loc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.0} {:.0} {:.0} in {}", self.x.floor(), self.y.floor(), self.z.floor(), crate::world::dim_title(dim_from(self.d)))
    }
}

/// A mute or a stay in jail.
#[derive(Clone, Serialize, Deserialize)]
pub struct Sentence {
    /// Seconds since 1970, 0 for no end.
    pub until: i64,
    #[serde(default)]
    pub reason: String,
    pub by: String,
    /// Which jail (empty for a mute).
    #[serde(default)]
    pub jail: String,
}

impl Sentence {
    pub fn over(&self) -> bool {
        self.until != 0 && self.until <= now()
    }
}

/// What the plugin remembers of a player.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct User {
    #[serde(skip)]
    pub uuid: String,
    #[serde(skip)]
    pub name: String,
    #[serde(skip)]
    pub ip: Option<String>,
    pub nick: Option<String>,
    pub first_join: i64,
    pub last_join: i64,
    pub last_quit: i64,
    /// Seconds spent online.
    pub playtime: i64,
    /// Where they were last seen.
    pub loc: Option<Loc>,
    /// Where /back goes.
    pub back: Option<Loc>,
    pub ignores: BTreeSet<String>,
    pub mute: Option<Sentence>,
    pub jail: Option<Sentence>,
    /// Kit name to when it was last taken.
    pub kits: BTreeMap<String, i64>,
    /// Item id to the commands it runs.
    pub powertools: BTreeMap<String, Vec<String>>,
    pub powertools_off: bool,
    /// Items that never run out when placed.
    pub unlimited: BTreeSet<String>,
    pub god: bool,
    pub socialspy: bool,
    /// Flies outside creative mode, and how fast (1 when unset).
    pub fly: bool,
    pub fly_speed: Option<f32>,
    /// Hidden from other players since then.
    pub vanished: Option<i64>,
    pub msg_off: bool,
    pub tp_off: bool,
    pub tp_auto: bool,
    pub pay_off: bool,
    pub pay_confirm: bool,
    pub clear_confirm: bool,
    /// /r answers whoever wrote last, instead of whoever was written to last.
    pub reply_last_sender: bool,
    /// What [Trade] signs that are gone still held: goods and how many times.
    pub owed: Vec<(String, u32)>,
    /// Whether they could not be punished when they left.
    pub exempt: bool,
}

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users (
    uuid TEXT PRIMARY KEY, name TEXT NOT NULL, nick TEXT, ip TEXT,
    money INTEGER NOT NULL DEFAULT 0, seen INTEGER NOT NULL DEFAULT 0, data TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS users_name ON users (name COLLATE NOCASE);
CREATE INDEX IF NOT EXISTS users_nick ON users (nick COLLATE NOCASE);
CREATE INDEX IF NOT EXISTS users_ip ON users (ip);
CREATE INDEX IF NOT EXISTS users_money ON users (money DESC);
CREATE TABLE IF NOT EXISTS homes (uuid TEXT NOT NULL, name TEXT NOT NULL COLLATE NOCASE, loc TEXT NOT NULL, PRIMARY KEY (uuid, name));
CREATE TABLE IF NOT EXISTS places (kind TEXT NOT NULL, name TEXT NOT NULL COLLATE NOCASE, loc TEXT NOT NULL, by TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (kind, name));
CREATE TABLE IF NOT EXISTS mail (id INTEGER PRIMARY KEY, uuid TEXT NOT NULL, sender TEXT NOT NULL, at INTEGER NOT NULL, until INTEGER NOT NULL DEFAULT 0, seen INTEGER NOT NULL DEFAULT 0, text TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS mail_uuid ON mail (uuid);
CREATE TABLE IF NOT EXISTS bans (kind TEXT NOT NULL, target TEXT NOT NULL, name TEXT NOT NULL, by TEXT NOT NULL, reason TEXT NOT NULL, at INTEGER NOT NULL, until INTEGER NOT NULL, PRIMARY KEY (kind, target));
CREATE TABLE IF NOT EXISTS history (id INTEGER PRIMARY KEY, uuid TEXT NOT NULL, what TEXT NOT NULL, by TEXT NOT NULL, reason TEXT NOT NULL, at INTEGER NOT NULL, until INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS history_uuid ON history (uuid);
CREATE TABLE IF NOT EXISTS kits (name TEXT PRIMARY KEY, cooldown INTEGER NOT NULL, items TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS worth (item TEXT PRIMARY KEY, price INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS signs (d INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL, owner TEXT NOT NULL, lines TEXT NOT NULL, PRIMARY KEY (d, x, y, z));
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

fn text(row: &[flint_plugin::DbValue], i: usize) -> String {
    row[i].as_str().unwrap_or_default().to_string()
}

fn int(row: &[flint_plugin::DbValue], i: usize) -> i64 {
    row[i].as_i64().unwrap_or(0)
}

fn loc(s: &str) -> Option<Loc> {
    serde_json::from_str(s).ok()
}

fn to_json<T: Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

// ----- players -----

const USER: &str = "SELECT uuid, name, ip, data FROM users";

fn users(sql: &str, params: &[flint_plugin::DbValue]) -> Result<Vec<User>, String> {
    let rows = db::query(sql, params)?;
    rows.rows
        .iter()
        .map(|r| {
            let mut u: User = serde_json::from_str(r[3].as_str().unwrap_or("{}")).map_err(|e| format!("the record of {} is damaged: {e}", text(r, 1)))?;
            u.uuid = text(r, 0);
            u.name = text(r, 1);
            u.ip = r[2].as_str().map(String::from);
            Ok(u)
        })
        .collect()
}

pub fn user(uuid: &str) -> Result<Option<User>, String> {
    Ok(users(&format!("{USER} WHERE uuid = ?"), &[uuid.into()])?.pop())
}

/// The player last seen under this name, or with this nickname.
pub fn user_named(name: &str) -> Result<Option<User>, String> {
    let mut found = users(&format!("{USER} WHERE name = ? COLLATE NOCASE ORDER BY seen DESC LIMIT 1"), &[name.into()])?;
    if found.is_empty() {
        found = users(&format!("{USER} WHERE nick = ? COLLATE NOCASE ORDER BY seen DESC LIMIT 1"), &[name.into()])?;
    }
    Ok(found.pop())
}

pub fn users_at(ip: &str) -> Result<Vec<User>, String> {
    users(&format!("{USER} WHERE ip = ? ORDER BY seen DESC LIMIT 50"), &[ip.into()])
}

pub fn save_user(u: &User, starting_money: i64) -> Result<(), String> {
    let nick = u.nick.as_deref().map(crate::text::plain);
    db::execute(
        "INSERT INTO users (uuid, name, nick, ip, money, seen, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (uuid) DO UPDATE SET name = ?2, nick = ?3, ip = ?4, seen = ?6, data = ?7",
        &[
            u.uuid.as_str().into(),
            u.name.as_str().into(),
            nick.into(),
            u.ip.clone().into(),
            starting_money.into(),
            u.last_join.max(u.last_quit).into(),
            to_json(u).into(),
        ],
    )?;
    Ok(())
}

/// Where players were last, and where /back takes them, was in another world.
pub fn forget_spots() -> Result<(), String> {
    db::execute("UPDATE users SET data = json_remove(data, '$.loc', '$.back')", &[])?;
    Ok(())
}

/// What was read before, by player, so that the database is not asked again. Only this file
/// writes to the tables behind it, and every write there forgets the player's entry.
struct Known<T>(RefCell<HashMap<String, T>>);

impl<T: Clone> Known<T> {
    fn new() -> Known<T> {
        Known(RefCell::new(HashMap::new()))
    }

    fn get(&self, uuid: &str) -> Option<T> {
        self.0.borrow().get(uuid).cloned()
    }

    fn keep(&self, uuid: &str, v: T) {
        let mut known = self.0.borrow_mut();
        if known.len() >= 1000 {
            known.clear();
        }
        known.insert(uuid.into(), v);
    }

    fn forget(&self, uuid: &str) {
        self.0.borrow_mut().remove(uuid);
    }
}

thread_local! {
    static MONEY: Known<i64> = Known::new();
    static HOMES: Known<Vec<(String, Loc)>> = Known::new();
}

// ----- money -----

pub fn balance(uuid: &str) -> Result<i64, String> {
    if let Some(cents) = MONEY.with(|m| m.get(uuid)) {
        return Ok(cents);
    }
    let cents = db::query_value("SELECT money FROM users WHERE uuid = ?", &[uuid.into()])?.and_then(|v| v.as_i64());
    if let Some(cents) = cents {
        MONEY.with(|m| m.keep(uuid, cents));
    }
    Ok(cents.unwrap_or(0))
}

/// Add to a balance (or take, below 0), if it stays between `min` and `max`. False when it
/// would not, or when there is no such player.
pub fn add_money(uuid: &str, cents: i64, min: i64, max: i64) -> Result<bool, String> {
    MONEY.with(|m| m.forget(uuid));
    // Taking money may not go below the least, but giving it is fine from anywhere.
    let sql = if cents < 0 {
        "UPDATE users SET money = money + ?2 WHERE uuid = ?1 AND money + ?2 >= ?3"
    } else {
        "UPDATE users SET money = money + ?2 WHERE uuid = ?1 AND money + ?2 <= ?3"
    };
    Ok(db::execute(sql, &[uuid.into(), cents.into(), if cents < 0 { min } else { max }.into()])? == 1)
}

pub fn set_money(uuid: &str, cents: i64) -> Result<(), String> {
    MONEY.with(|m| m.forget(uuid));
    db::execute("UPDATE users SET money = ? WHERE uuid = ?", &[cents.into(), uuid.into()])?;
    Ok(())
}

/// (name, cents) of the richest, `n` from the `skip`-th on, and everyone's money together.
pub fn richest(skip: i64, n: i64) -> Result<(Vec<(String, i64)>, i64, i64), String> {
    let rows = db::query("SELECT name, money FROM users WHERE money > 0 ORDER BY money DESC, name LIMIT ? OFFSET ?", &[n.into(), skip.into()])?;
    let sum = db::query("SELECT TOTAL(money), COUNT(*) FROM users WHERE money > 0", &[])?;
    let (total, count) = sum.rows.first().map_or((0, 0), |r| (r[0].as_f64().unwrap_or(0.0) as i64, int(r, 1)));
    Ok((rows.rows.iter().map(|r| (text(r, 0), int(r, 1))).collect(), total, count))
}

// ----- homes -----

pub fn homes(uuid: &str) -> Result<Vec<(String, Loc)>, String> {
    if let Some(homes) = HOMES.with(|h| h.get(uuid)) {
        return Ok(homes);
    }
    let rows = db::query("SELECT name, loc FROM homes WHERE uuid = ? ORDER BY name", &[uuid.into()])?;
    let homes: Vec<(String, Loc)> = rows.rows.iter().filter_map(|r| Some((text(r, 0), loc(r[1].as_str()?)?))).collect();
    HOMES.with(|h| h.keep(uuid, homes.clone()));
    Ok(homes)
}

pub fn set_home(uuid: &str, name: &str, l: Loc) -> Result<(), String> {
    HOMES.with(|h| h.forget(uuid));
    db::execute("INSERT OR REPLACE INTO homes VALUES (?, ?, ?)", &[uuid.into(), name.into(), to_json(&l).into()])?;
    Ok(())
}

pub fn delete_home(uuid: &str, name: &str) -> Result<bool, String> {
    HOMES.with(|h| h.forget(uuid));
    Ok(db::execute("DELETE FROM homes WHERE uuid = ? AND name = ?", &[uuid.into(), name.into()])? > 0)
}

pub fn rename_home(uuid: &str, from: &str, to: &str) -> Result<bool, String> {
    HOMES.with(|h| h.forget(uuid));
    Ok(db::execute("UPDATE homes SET name = ? WHERE uuid = ? AND name = ?", &[to.into(), uuid.into(), from.into()])? > 0)
}

// ----- warps, jails and spawns -----

#[derive(Clone)]
pub struct Place {
    /// As it was typed when it was made.
    pub name: String,
    pub loc: Loc,
    pub by: String,
    pub at: i64,
}

/// Every place of a kind (`warp`, `jail`, `spawn`), by its lowercase name.
pub fn places(kind: &str) -> Result<BTreeMap<String, Place>, String> {
    let rows = db::query("SELECT name, loc, by, at FROM places WHERE kind = ?", &[kind.into()])?;
    Ok(rows
        .rows
        .iter()
        .filter_map(|r| Some((text(r, 0).to_lowercase(), Place { name: text(r, 0), loc: loc(r[1].as_str()?)?, by: text(r, 2), at: int(r, 3) })))
        .collect())
}

pub fn set_place(kind: &str, p: &Place) -> Result<(), String> {
    db::execute(
        "INSERT OR REPLACE INTO places VALUES (?, ?, ?, ?, ?)",
        &[kind.into(), p.name.as_str().into(), to_json(&p.loc).into(), p.by.as_str().into(), p.at.into()],
    )?;
    Ok(())
}

pub fn delete_place(kind: &str, name: &str) -> Result<(), String> {
    db::execute("DELETE FROM places WHERE kind = ? AND name = ?", &[kind.into(), name.into()])?;
    Ok(())
}

// ----- mail -----

pub struct Mail {
    pub from: String,
    pub at: i64,
    pub text: String,
    pub seen: bool,
}

pub fn send_mail(uuid: &str, from: &str, text: &str, until: i64) -> Result<(), String> {
    db::execute("INSERT INTO mail (uuid, sender, at, until, text) VALUES (?, ?, ?, ?, ?)", &[uuid.into(), from.into(), now().into(), until.into(), text.into()])?;
    // A mailbox holds the newest 100.
    db::execute("DELETE FROM mail WHERE uuid = ?1 AND id NOT IN (SELECT id FROM mail WHERE uuid = ?1 ORDER BY id DESC LIMIT 100)", &[uuid.into()])?;
    Ok(())
}

pub fn send_mail_all(from: &str, text: &str) -> Result<u64, String> {
    db::execute("INSERT INTO mail (uuid, sender, at, text) SELECT uuid, ?, ?, ? FROM users", &[from.into(), now().into(), text.into()])
}

pub fn mail(uuid: &str) -> Result<Vec<Mail>, String> {
    db::execute("DELETE FROM mail WHERE until > 0 AND until < ?", &[now().into()])?;
    let rows = db::query("SELECT sender, at, text, seen FROM mail WHERE uuid = ? ORDER BY id DESC", &[uuid.into()])?;
    Ok(rows.rows.iter().map(|r| Mail { from: text(r, 0), at: int(r, 1), text: text(r, 2), seen: int(r, 3) != 0 }).collect())
}

pub fn unread(uuid: &str) -> Result<i64, String> {
    Ok(db::query_value("SELECT COUNT(*) FROM mail WHERE uuid = ? AND seen = 0 AND (until = 0 OR until > ?)", &[uuid.into(), now().into()])?
        .and_then(|v| v.as_i64())
        .unwrap_or(0))
}

pub fn read_mail(uuid: &str) -> Result<(), String> {
    db::execute("UPDATE mail SET seen = 1 WHERE uuid = ?", &[uuid.into()])?;
    Ok(())
}

pub fn clear_mail(uuid: &str) -> Result<u64, String> {
    db::execute("DELETE FROM mail WHERE uuid = ?", &[uuid.into()])
}

// ----- bans and the record of punishments -----

#[derive(Clone)]
pub struct Ban {
    pub target: String,
    pub name: String,
    pub by: String,
    pub reason: String,
    pub at: i64,
    pub until: i64,
}

/// `kind` is `player` (target: a UUID) or `ip`.
pub fn ban(kind: &str, target: &str) -> Result<Option<Ban>, String> {
    let rows = db::query("SELECT target, name, by, reason, at, until FROM bans WHERE kind = ? AND target = ? AND (until = 0 OR until > ?)", &[kind.into(), target.into(), now().into()])?;
    Ok(rows.rows.first().map(|r| ban_row(r)))
}

fn ban_row(r: &[flint_plugin::DbValue]) -> Ban {
    Ban { target: text(r, 0), name: text(r, 1), by: text(r, 2), reason: text(r, 3), at: int(r, 4), until: int(r, 5) }
}

pub fn bans(kind: &str) -> Result<Vec<Ban>, String> {
    let rows = db::query("SELECT target, name, by, reason, at, until FROM bans WHERE kind = ? AND (until = 0 OR until > ?) ORDER BY at DESC LIMIT 1000", &[kind.into(), now().into()])?;
    Ok(rows.rows.iter().map(|r| ban_row(r)).collect())
}

pub fn set_ban(kind: &str, b: &Ban) -> Result<(), String> {
    db::execute(
        "INSERT OR REPLACE INTO bans (kind, target, name, by, reason, at, until) VALUES (?, ?, ?, ?, ?, ?, ?)",
        &[kind.into(), b.target.as_str().into(), b.name.as_str().into(), b.by.as_str().into(), b.reason.as_str().into(), b.at.into(), b.until.into()],
    )?;
    Ok(())
}

/// Lift a ban by its target or the name it was made under.
pub fn unban(kind: &str, target: &str) -> Result<bool, String> {
    Ok(db::execute("DELETE FROM bans WHERE kind = ?1 AND (target = ?2 OR name = ?2 COLLATE NOCASE)", &[kind.into(), target.into()])? > 0)
}

pub fn record(uuid: &str, what: &str, by: &str, reason: &str, until: i64) -> Result<(), String> {
    db::execute("INSERT INTO history (uuid, what, by, reason, at, until) VALUES (?, ?, ?, ?, ?, ?)", &[uuid.into(), what.into(), by.into(), reason.into(), now().into(), until.into()])?;
    Ok(())
}

/// (what, by, reason, at, until), newest first.
pub fn history(uuid: &str) -> Result<Vec<(String, String, String, i64, i64)>, String> {
    let rows = db::query("SELECT what, by, reason, at, until FROM history WHERE uuid = ? ORDER BY id DESC LIMIT 200", &[uuid.into()])?;
    Ok(rows.rows.iter().map(|r| (text(r, 0), text(r, 1), text(r, 2), int(r, 3), int(r, 4))).collect())
}

// ----- kits and prices made in the game -----

pub fn kits() -> Result<Vec<(String, i64, Vec<Saved>)>, String> {
    let rows = db::query("SELECT name, cooldown, items FROM kits", &[])?;
    Ok(rows.rows.iter().filter_map(|r| Some((text(r, 0), int(r, 1), serde_json::from_str(r[2].as_str()?).ok()?))).collect())
}

pub fn set_kit(name: &str, cooldown: i64, items: &[Saved]) -> Result<(), String> {
    db::execute("INSERT OR REPLACE INTO kits VALUES (?, ?, ?)", &[name.into(), cooldown.into(), to_json(&items).into()])?;
    Ok(())
}

pub fn delete_kit(name: &str) -> Result<bool, String> {
    Ok(db::execute("DELETE FROM kits WHERE name = ?", &[name.into()])? > 0)
}

pub fn worth() -> Result<Vec<(String, i64)>, String> {
    let rows = db::query("SELECT item, price FROM worth", &[])?;
    Ok(rows.rows.iter().map(|r| (text(r, 0), int(r, 1))).collect())
}

pub fn set_worth(item: &str, cents: i64) -> Result<(), String> {
    db::execute("INSERT OR REPLACE INTO worth VALUES (?, ?)", &[item.into(), cents.into()])?;
    Ok(())
}

// ----- signs -----

pub type SignPos = (u8, i32, i32, i32);

#[derive(Clone)]
pub struct Sign {
    pub owner: String,
    pub lines: Vec<String>,
}

pub fn signs() -> Result<Vec<(SignPos, Sign)>, String> {
    let rows = db::query("SELECT d, x, y, z, owner, lines FROM signs", &[])?;
    Ok(rows
        .rows
        .iter()
        .filter_map(|r| {
            let pos = (int(r, 0) as u8, int(r, 1) as i32, int(r, 2) as i32, int(r, 3) as i32);
            Some((pos, Sign { owner: text(r, 4), lines: serde_json::from_str(r[5].as_str()?).ok()? }))
        })
        .collect())
}

pub fn set_sign((d, x, y, z): SignPos, s: &Sign) -> Result<(), String> {
    db::execute("INSERT OR REPLACE INTO signs VALUES (?, ?, ?, ?, ?, ?)", &[(d as i64).into(), x.into(), y.into(), z.into(), s.owner.as_str().into(), to_json(&s.lines).into()])?;
    Ok(())
}

pub fn delete_sign((d, x, y, z): SignPos) -> Result<(), String> {
    db::execute("DELETE FROM signs WHERE d = ? AND x = ? AND y = ? AND z = ?", &[(d as i64).into(), x.into(), y.into(), z.into()])?;
    Ok(())
}

// ----- odds and ends -----

pub fn setting(key: &str) -> Option<String> {
    db::query_value("SELECT value FROM settings WHERE key = ?", &[key.into()]).ok()?.and_then(|v| v.as_str().map(String::from))
}

pub fn set_setting(key: &str, value: &str) -> Result<(), String> {
    db::execute("INSERT OR REPLACE INTO settings VALUES (?, ?)", &[key.into(), value.into()])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_until_forgotten() {
        let k = Known::new();
        assert_eq!(k.get("a"), None);
        k.keep("a", 5);
        k.keep("b", 6);
        assert_eq!(k.get("a"), Some(5));
        k.forget("a");
        assert_eq!((k.get("a"), k.get("b")), (None, Some(6)));
    }

    #[test]
    fn known_stays_small() {
        let k = Known::new();
        (0..5000).for_each(|n| k.keep(&n.to_string(), n));
        assert!(k.0.borrow().len() <= 1000 && k.get("4999") == Some(4999));
    }
}
