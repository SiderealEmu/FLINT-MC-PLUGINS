//! The files: `mobs/<id>.toml` with one mob each, and `looks/` with their skins and shapes.

use crate::def::{self, Mob};
use flint_plugin::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

/// Written into an empty folder, as something to begin with.
const EXAMPLES: [(&str, &str); 3] = [
    ("bandit", include_str!("../examples/bandit.toml")),
    ("frostking", include_str!("../examples/frostking.toml")),
    ("slaghulk", include_str!("../examples/slaghulk.toml")),
];
const PICTURES: [(&str, &[u8]); 4] = [
    ("frostking.png", include_bytes!("../assets/frostking.png")),
    ("slaghulk.geo.json", include_bytes!("../assets/slaghulk.geo.json")),
    ("slaghulk.png", include_bytes!("../assets/slaghulk.png")),
    ("slaghulk.animation.json", include_bytes!("../assets/slaghulk.animation.json")),
];

fn folder(name: &str) -> PathBuf {
    flint_plugin::data_dir().join(name)
}

fn path(id: &str) -> PathBuf {
    folder("mobs").join(format!("{id}.toml"))
}

/// Makes the folders, with the examples in them the first time.
pub fn begin() -> Result<(), String> {
    let (mobs, looks) = (folder("mobs"), folder("looks"));
    if mobs.exists() {
        return std::fs::create_dir_all(looks).map_err(|e| e.to_string());
    }
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(&looks)?;
        for (name, bytes) in PICTURES {
            std::fs::write(looks.join(name), bytes)?;
        }
        std::fs::create_dir_all(&mobs)?;
        EXAMPLES.iter().try_for_each(|(id, text)| std::fs::write(path(id), text))
    };
    write().map_err(|e| format!("the example mobs cannot be written: {e}"))
}

/// All mobs there are, and what is wrong with the others.
pub fn load() -> (Vec<Rc<Mob>>, Vec<String>) {
    let mut ids: Vec<String> = std::fs::read_dir(folder("mobs")).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".toml").map(str::to_string)).collect();
    ids.sort();
    let (mut mobs, mut problems) = (Vec::new(), Vec::new());
    for id in ids {
        match std::fs::read_to_string(path(&id)).map_err(|e| e.to_string()).and_then(|t| Mob::read(&id, &t)) {
            Ok(m) => mobs.push(Rc::new(m)),
            Err(e) => problems.push(format!("mobs/{id}.toml: {}", e.trim())),
        }
    }
    (mobs, problems)
}

// ---------- looks ----------

fn picture(name: &str) -> Result<(Vec<u8>, u32, u32), String> {
    let bytes = std::fs::read(folder("looks").join(name)).map_err(|_| format!("there is no looks/{name}"))?;
    let info = png::Decoder::new(std::io::Cursor::new(&bytes)).read_info().map_err(|e| format!("looks/{name} is no PNG: {e}"))?;
    let (w, h) = (info.info().width, info.info().height);
    drop(info);
    Ok((bytes, w, h))
}

fn json(name: &str) -> Result<(String, serde_json::Value), String> {
    let text = std::fs::read_to_string(folder("looks").join(name)).map_err(|_| format!("there is no looks/{name}"))?;
    let read = serde_json::from_str(&text).map_err(|e| format!("looks/{name}: {e}"))?;
    Ok((text, read))
}

/// Whether the server takes a shape: one bad file must not keep all the others away.
fn check_shape(geo: &serde_json::Value) -> Result<(), String> {
    let bones = geo["minecraft:geometry"][0]["bones"].as_array().ok_or("it has no `minecraft:geometry` with `bones`: export it from Blockbench as a Bedrock Entity")?;
    let boxes: usize = bones.iter().map(|b| b["cubes"].as_array().map_or(0, Vec::len)).sum();
    if bones.is_empty() || bones.len() > 64 || boxes == 0 || boxes > 512 {
        return Err(format!("it has {} bones and {boxes} boxes; 64 and 512 are the most", bones.len()));
    }
    Ok(())
}

/// A mob with a look of its own, as the server is told of it before it starts.
fn content_of(m: &Mob) -> Result<CustomMob, String> {
    let name: String = def::plain(&m.name).chars().take(48).collect();
    let c = CustomMob::new(&m.id, &name, &m.kind).data("{IsBaby:0b}").burns_in_daylight(m.burns);
    if let Some(skin) = &m.skin {
        let (png, w, h) = picture(skin)?;
        if (w, h) != (64, 64) {
            return Err(format!("looks/{skin} is {w} by {h} pixels, and a skin is 64 by 64"));
        }
        return Ok(if m.slim { c.slim_person(&png) } else { c.person(&png) });
    }
    let (Some(shape), Some(texture)) = (&m.shape, &m.texture) else { return Err("it has no look".into()) };
    let (geo, read) = json(shape)?;
    check_shape(&read).map_err(|e| format!("looks/{shape}: {e}"))?;
    let (png, w, h) = picture(texture)?;
    if !(16..=512).contains(&w) || !(16..=512).contains(&h) {
        return Err(format!("looks/{texture} is {w} by {h} pixels, and each side has 16 to 512"));
    }
    let mut s = MobShape::new(&geo, &png).armour();
    if let Some(a) = &m.animations {
        s = s.animations(&json(a)?.0);
    }
    if let Some(h) = &m.head {
        s = s.head(h);
    }
    Ok(c.shape(s))
}

pub fn looks(content: Content) -> Content {
    let _ = begin();
    load().0.iter().filter(|m| m.looks()).fold(content, |c, m| match content_of(m) {
        Ok(mob) => c.mob(mob),
        Err(e) => {
            flint_plugin::warn!("{} comes without its look: {e}", m.id);
            c
        }
    })
}

// ---------- changes from the screens ----------

/// A mob's file, to be changed. What the owner wrote beside it stays, their notes too.
pub struct File {
    id: String,
    pub doc: DocumentMut,
}

impl File {
    pub fn open(id: &str) -> Result<File, String> {
        let text = std::fs::read_to_string(path(id)).map_err(|e| e.to_string())?;
        Ok(File { id: id.into(), doc: text.parse().map_err(|e: toml_edit::TomlError| e.message().to_string())? })
    }

    /// A new one; not in place of one there is.
    pub fn new(id: &str) -> Result<File, String> {
        if !def::good_id(id) {
            return Err(format!("Its id has to be 1 to {} small letters, digits and _", def::ID));
        }
        if path(id).exists() {
            return Err(format!("There is a mob {id} already"));
        }
        Ok(File { id: id.into(), doc: DocumentMut::new() })
    }

    /// The same mob under another id.
    pub fn copy(&self, id: &str) -> Result<File, String> {
        Ok(File { doc: self.doc.clone(), ..File::new(id)? })
    }

    /// Writes it, if a mob comes out of it.
    pub fn save(&self) -> Result<Mob, String> {
        let text = self.doc.to_string();
        let m = Mob::read(&self.id, &text)?;
        // (Whole or not at all, should the server stop in the middle of it.)
        let new = folder("mobs").join(format!("{}.new", self.id));
        std::fs::write(&new, text).and_then(|_| std::fs::rename(&new, path(&self.id))).map_err(|e| format!("The file cannot be written: {e}"))?;
        Ok(m)
    }

    /// Sets something of the mob itself, or takes it out.
    pub fn set(&mut self, key: &str, v: Option<Value>) {
        put(self.doc.as_table_mut(), key, v);
    }

    /// The table `[key]`.
    pub fn table(&mut self, key: &str) -> &mut Table {
        if self.doc.get(key).is_none_or(|i| !i.is_table()) {
            let inline = self.doc.get(key).and_then(Item::as_inline_table).cloned();
            self.doc.insert(key, Item::Table(inline.map(|t| t.into_table()).unwrap_or_default()));
        }
        self.doc[key].as_table_mut().expect("it was just made one")
    }

    /// The tables `[[key]]`.
    pub fn list(&mut self, key: &str) -> &mut ArrayOfTables {
        if self.doc.get(key).is_none_or(|i| !i.is_array_of_tables()) {
            // `key = [{ .. }]` is the same, written another way.
            let tables: Vec<Table> = self.doc.get(key).and_then(Item::as_array).into_iter().flatten().filter_map(|v| v.as_inline_table().cloned().map(|t| t.into_table())).collect();
            let mut list = ArrayOfTables::new();
            tables.into_iter().for_each(|t| list.push(t));
            self.doc.insert(key, Item::ArrayOfTables(list));
        }
        self.doc[key].as_array_of_tables_mut().expect("it was just made one")
    }

    pub fn take_out(&mut self, key: &str, n: usize) {
        let list = self.list(key);
        if n < list.len() {
            list.remove(n);
        }
        if list.is_empty() {
            self.doc.remove(key);
        }
    }
}

pub fn put(t: &mut Table, key: &str, v: Option<Value>) {
    match v {
        None => drop(t.remove(key)),
        // (What stands behind the old value stays.)
        Some(mut v) => match t.get_mut(key).and_then(Item::as_value_mut) {
            Some(old) => {
                *v.decor_mut() = old.decor().clone();
                *old = v;
            }
            None => drop(t.insert(key, Item::Value(v))),
        },
    }
}

/// A number without the small mistakes of a slider, and without `.0`.
pub fn num(n: f64) -> Value {
    let n = (n * 1000.0).round() / 1000.0;
    if n.fract() == 0.0 { Value::from(n as i64) } else { Value::from(n) }
}

pub fn remove(id: &str) -> Result<(), String> {
    // Not gone for good: the owner can take it back.
    std::fs::rename(path(id), folder("mobs").join(format!("{id}.deleted"))).map_err(|e| e.to_string())
}

/// An item from somebody's hand, as a table.
pub fn item(s: &ItemStack, t: &mut Table) {
    t.insert("item", toml_edit::value(s.id.strip_prefix("minecraft:").unwrap_or(&s.id)));
    if let Some(n) = &s.name {
        t.insert("name", toml_edit::value(n.as_str()));
    }
    if !s.lore.is_empty() {
        t.insert("lore", toml_edit::value(s.lore.iter().map(String::as_str).collect::<toml_edit::Array>()));
    }
    if !s.enchantments.is_empty() {
        let e: toml_edit::InlineTable = s.enchantments.iter().map(|e| (e.id.strip_prefix("minecraft:").unwrap_or(&e.id).to_string(), Value::from(e.level as i64))).collect();
        t.insert("enchants", toml_edit::value(e));
    }
    if let Some(c) = &s.components {
        t.insert("components", toml_edit::value(c.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_examples_are_right() {
        for (id, text) in EXAMPLES {
            let m = Mob::read(id, text).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(!m.abilities.is_empty() && m.id == id);
            for f in [&m.skin, &m.shape, &m.texture, &m.animations].into_iter().flatten() {
                assert!(PICTURES.iter().any(|p| p.0 == f), "{id}: {f}");
            }
            assert!(m.spawns.is_empty(), "{id}: nothing turns up by itself that no owner asked for");
        }
        check_shape(&serde_json::from_slice(PICTURES[1].1).unwrap()).unwrap();
    }

    #[test]
    fn a_change_leaves_the_owners_notes() {
        let mut f = File { id: "x".into(), doc: "# My mob\nhealth = 20 # not more\n\n[gear]\nhand = \"stick\"\n".parse().unwrap() };
        f.set("health", Some(num(30.000001)));
        f.set("size", Some(num(1.25)));
        put(f.table("gear"), "hand", None);
        f.list("drops").push(Table::new());
        item(&ItemStack::new("minecraft:diamond", 1).named("Gem").enchant("minecraft:sharpness", 2), f.list("drops").get_mut(0).unwrap());
        let text = f.doc.to_string();
        assert!(text.contains("# My mob\nhealth = 30 # not more") && text.contains("size = 1.25"), "{text}");
        let m = Mob::read("x", &text).unwrap();
        assert_eq!((m.health, m.size, m.gear.hand.clone(), m.drops.len()), (Some(30.0), 1.25, None, 1));
        assert_eq!(m.drops[0].stack(1), ItemStack::new("minecraft:diamond", 1).named("Gem").enchant("minecraft:sharpness", 2));
        f.take_out("drops", 0);
        assert!(Mob::read("x", &f.doc.to_string()).unwrap().drops.is_empty());
    }

    #[test]
    fn lists_in_one_line_can_be_changed_too() {
        let mut f = File { id: "x".into(), doc: "drops = [{ item = \"stick\" }, { item = \"stone\" }]\ngear = { hand = \"stick\" }".parse().unwrap() };
        f.take_out("drops", 0);
        put(f.table("gear"), "chance", Some(num(0.5)));
        let m = Mob::read("x", &f.doc.to_string()).unwrap();
        assert_eq!((m.drops.len(), m.drops[0].item.as_str(), m.gear.chance, m.gear.hand.is_some()), (1, "stone", 0.5, true));
    }
}
