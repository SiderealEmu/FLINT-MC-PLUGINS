//! The graves. Where they are is kept in memory too; what is in them only in the database.

use flint_plugin::{DbValue, db, prelude::*};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// The slot of something that was in none.
const NO_SLOT: u8 = 255;
/// For how long an opened grave can be brought back, in seconds: a week.
const KEPT: i64 = 7 * 24 * 3600;

/// A stack in a grave, and the slot it was in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    slot: u8,
    id: String,
    count: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lore: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    enchantments: Vec<(String, u8)>,
    #[serde(default)]
    damage: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    components: Option<String>,
}

impl Kept {
    pub fn new(item: &ItemStack, slot: Option<u8>) -> Kept {
        Kept {
            slot: slot.unwrap_or(NO_SLOT),
            id: item.id.clone(),
            count: item.count,
            name: item.name.clone(),
            lore: item.lore.clone(),
            enchantments: item.enchantments.iter().map(|e| (e.id.clone(), e.level)).collect(),
            damage: item.damage,
            components: item.components.clone(),
        }
    }

    pub fn slot(&self) -> Option<u8> {
        (self.slot != NO_SLOT).then_some(self.slot)
    }

    pub fn item(&self) -> ItemStack {
        ItemStack {
            id: self.id.clone(),
            count: self.count,
            name: self.name.clone(),
            lore: self.lore.clone(),
            enchantments: self.enchantments.iter().map(|(id, level)| Enchantment { id: id.clone(), level: *level }).collect(),
            damage: self.damage,
            components: self.components.clone(),
        }
    }
}

/// What they leave, each with the slot of `had` it was in.
pub fn with_slots(items: &[ItemStack], had: &[Option<ItemStack>]) -> Vec<Kept> {
    let mut used = vec![false; had.len()];
    items
        .iter()
        .map(|item| {
            let slot = (0..had.len()).find(|&i| !used[i] && had[i].as_ref() == Some(item));
            if let Some(i) = slot {
                used[i] = true;
            }
            Kept::new(item, slot.map(|i| i as u8))
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct Grave {
    pub id: i64,
    pub uuid: String,
    pub name: String,
    pub at: BlockPos,
    pub facing: String,
    pub look: String,
    /// The block that was there before.
    pub was: String,
    /// The game time of the death.
    pub died: i64,
    pub experience: u32,
    /// How they died: "was slain by Zombie".
    pub how: String,
}

const COLUMNS: &str = "id, uuid, name, world, x, y, z, facing, look, was, died, experience, how";

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn read(r: &[DbValue], worlds: &[DimensionInfo]) -> Option<Grave> {
    let (n, t) = (|i: usize| r.get(i)?.as_i64(), |i: usize| Some(r.get(i)?.as_str()?.to_string()));
    // (A world that is not there now may come back: its graves stay in the database.)
    let world = t(3)?;
    let world = worlds.iter().find(|w| w.id == world)?.dimension;
    Some(Grave {
        id: n(0)?,
        uuid: t(1)?,
        name: t(2)?,
        at: BlockPos::in_dimension(world, n(4)? as i32, n(5)? as i32, n(6)? as i32),
        facing: t(7)?,
        look: t(8)?,
        was: t(9)?,
        died: n(10)?,
        experience: n(11)? as u32,
        how: t(12)?,
    })
}

fn all(rows: &[Vec<DbValue>]) -> Vec<Grave> {
    let worlds = server::dimensions();
    rows.iter().filter_map(|r| read(r, &worlds)).collect()
}

/// Makes the table, forgets what was opened long ago, and gives all graves that stand.
pub fn open() -> Result<Vec<Grave>, String> {
    worlds::tables(&["graves"])?;
    db::batch(
        "CREATE TABLE IF NOT EXISTS graves (id INTEGER PRIMARY KEY AUTOINCREMENT, uuid TEXT NOT NULL, name TEXT NOT NULL, world TEXT NOT NULL,
            x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL, facing TEXT NOT NULL, look TEXT NOT NULL, was TEXT NOT NULL,
            died INTEGER NOT NULL, experience INTEGER NOT NULL, how TEXT NOT NULL, items TEXT NOT NULL, opened INTEGER NOT NULL DEFAULT 0)",
    )?;
    db::execute("DELETE FROM graves WHERE opened > 0 AND opened < ?", &[(now() - KEPT).into()])?;
    Ok(all(&db::query(&format!("SELECT {COLUMNS} FROM graves WHERE opened = 0 ORDER BY id"), &[])?.rows))
}

/// Saves a new grave and gives it its number.
pub fn add(g: &mut Grave, items: &[Kept]) -> Result<(), String> {
    let items = serde_json::to_string(items).map_err(|e| e.to_string())?;
    db::execute(
        "INSERT INTO graves (uuid, name, world, x, y, z, facing, look, was, died, experience, how, items) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            g.uuid.as_str().into(),
            g.name.as_str().into(),
            g.at.dimension.id().into(),
            (g.at.x as i64).into(),
            (g.at.y as i64).into(),
            (g.at.z as i64).into(),
            g.facing.as_str().into(),
            g.look.as_str().into(),
            g.was.as_str().into(),
            g.died.into(),
            (g.experience as i64).into(),
            g.how.as_str().into(),
            items.into(),
        ],
    )?;
    g.id = db::last_insert_id();
    Ok(())
}

pub fn items(id: i64) -> Result<Vec<Kept>, String> {
    let text = db::query_value("SELECT items FROM graves WHERE id = ?", &[id.into()])?.ok_or("there is no such grave")?;
    serde_json::from_str(text.as_str().unwrap_or("[]")).map_err(|e| e.to_string())
}

/// Something is still in it: that much, and no more experience.
pub fn left(id: i64, items: &[Kept]) -> Result<(), String> {
    let items = serde_json::to_string(items).map_err(|e| e.to_string())?;
    db::execute("UPDATE graves SET items = ?, experience = 0 WHERE id = ?", &[items.into(), id.into()]).map(|_| ())
}

/// It was opened. What was in it stays written down for a week, for operators to bring back.
pub fn opened(id: i64) -> Result<(), String> {
    db::execute("UPDATE graves SET opened = ? WHERE id = ?", &[now().into(), id.into()]).map(|_| ())
}

/// It stands somewhere else now.
pub fn moved(g: &Grave) -> Result<(), String> {
    let (x, y, z) = (g.at.x as i64, g.at.y as i64, g.at.z as i64);
    db::execute("UPDATE graves SET x = ?, y = ?, z = ?, was = ? WHERE id = ?", &[x.into(), y.into(), z.into(), g.was.as_str().into(), g.id.into()]).map(|_| ())
}

pub fn told(id: i64, how: &str) -> Result<(), String> {
    db::execute("UPDATE graves SET how = ? WHERE id = ?", &[how.into(), id.into()]).map(|_| ())
}

/// A grave by its number, and whether it is open.
pub fn find(id: i64) -> Result<Option<(Grave, bool)>, String> {
    let rows = db::query(&format!("SELECT {COLUMNS}, opened FROM graves WHERE id = ?"), &[id.into()])?.rows;
    let open = rows.first().and_then(|r| r.last()?.as_i64()).unwrap_or(0) != 0;
    Ok(all(&rows).pop().map(|g| (g, open)))
}

/// What a player's graves of the last week were that are open, the newest first.
pub fn opened_of(name: &str) -> Result<Vec<Grave>, String> {
    let rows = db::query(&format!("SELECT {COLUMNS} FROM graves WHERE opened > 0 AND name = ? COLLATE NOCASE ORDER BY id DESC LIMIT 10"), &[name.into()])?.rows;
    Ok(all(&rows))
}

/// An open one stands again.
pub fn close(id: i64) -> Result<(), String> {
    db::execute("UPDATE graves SET opened = 0 WHERE id = ?", &[id.into()]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stack_comes_back_as_it_was() {
        let sword = ItemStack::new("minecraft:diamond_sword", 1).named("§bBite").lore("old").enchant("minecraft:sharpness", 5).components("{\"minecraft:unbreakable\":{}}");
        let kept = Kept::new(&ItemStack { damage: 12, ..sword.clone() }, Some(4));
        let text = serde_json::to_string(&kept).unwrap();
        let back: Kept = serde_json::from_str(&text).unwrap();
        assert_eq!((back.item(), back.slot()), (ItemStack { damage: 12, ..sword }, Some(4)));
    }

    #[test]
    fn like_stacks_keep_their_own_slots() {
        let dirt = ItemStack::new("minecraft:dirt", 64);
        let had = [Some(dirt.clone()), None, Some(dirt.clone())];
        let slots: Vec<_> = with_slots(&[dirt.clone(), dirt.clone(), dirt], &had).iter().map(Kept::slot).collect();
        assert_eq!(slots, [Some(0), Some(2), None]);
    }
}
