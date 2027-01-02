//! All that is no block on the other side: likenesses of it stand behind the gate, seen by those who look through it.
//! They are looked at and nothing more: nothing can be taken from them, ridden, picked up or broken.

use crate::behind::Behind;
use crate::gate::{Opening, Point, Way};
use crate::view::Cone;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

/// So many at one gate at most, those nearest to it.
const MOST: usize = 32;
/// How far behind the other opening they are looked for, as a part of how far one sees there.
const REACH: f64 = 0.625;
/// So often the clothes, the pictures and the like are looked at again, in ticks.
const LOOK_AGAIN: u64 = 10;
/// A painting looks for its wall every 101 ticks, and the likeness of one has none: it is hung anew before.
const HANG_AGAIN: u64 = 80;
/// How fast a dropped item turns, in degrees a tick.
const SPIN: f32 = 2.865;
/// What a likeness must not have of the one it is like: who and where it is, what it holds inside, and whatever plugins
/// know theirs by.
const NOT_COPIED: [&str; 17] = [
    "UUID", "Pos", "Motion", "Rotation", "Passengers", "RootVehicle", "Tags", "data", "Brain", "leash", "drop_chances", "Inventory", "Items", "Offers", "LootTable",
    "DeathLootTable", "Owner",
];
/// What is seen of them and can change. (The rest of their data changes all the time and shows nothing.)
const SEEN: [&str; 45] = [
    "equipment", "CustomName", "CustomNameVisible", "Glowing", "Invisible", "Sheared", "Color", "variant", "Variant", "type", "Type", "Size", "Small", "ShowArms",
    "NoBasePlate", "Pose", "IsBaby", "Sitting", "VillagerData", "carriedBlockState", "powered", "PuffState", "Item", "ItemRotation", "Facing", "facing", "block_pos",
    "item", "item_display", "block_state", "transformation", "text", "text_opacity", "background", "line_width", "alignment", "billboard", "brightness", "view_range",
    "DisplayState", "BlockState", "CollarColor", "HasNectar", "HasStung", "Pumpkin",
];
/// Mobs that are too large, or that do something to those near them by only being there.
const LEFT_OUT: [&str; 5] = ["minecraft:ender_dragon", "minecraft:wither", "minecraft:elder_guardian", "minecraft:warden", "minecraft:creaking"];
/// Mobs of plugins with more health than this are taken for bosses, which are the only one of their kind.
const BOSS: f32 = 100.0;

/// How something is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Player,
    /// A plugin's person.
    Person,
    Mob,
    Stand,
    Boat,
    Cart,
    /// Stuck somewhere or in flight.
    Arrow,
    Display,
    Frame,
    Painting,
    /// A dropped item. Its likeness is a display: an item would be picked up by a hopper.
    Item,
    /// A falling block or lit TNT, as a display too.
    Block,
}

impl Sort {
    fn of(e: &Entity) -> Option<Sort> {
        let Some(name) = e.kind.strip_prefix("minecraft:") else {
            return (e.health > 0.0 && e.max_health <= BOSS).then_some(Sort::Mob);
        };
        Some(match name {
            "player" => Sort::Player,
            "mannequin" => Sort::Person,
            "armor_stand" => Sort::Stand,
            "item_display" | "block_display" | "text_display" => Sort::Display,
            "item_frame" | "glow_item_frame" => Sort::Frame,
            "painting" => Sort::Painting,
            "item" => Sort::Item,
            "falling_block" | "tnt" => Sort::Block,
            "arrow" | "spectral_arrow" | "trident" => Sort::Arrow,
            _ if name.ends_with("minecart") => Sort::Cart,
            _ if name.ends_with("_boat") || name.ends_with("_raft") => Sort::Boat,
            _ if e.health > 0.0 && e.max_health > 0.0 && !LEFT_OUT.contains(&&*e.kind) => Sort::Mob,
            _ => return None,
        })
    }

    fn hangs(self) -> bool {
        matches!(self, Sort::Frame | Sort::Painting)
    }
}

/// Which gate, and whom it is like.
type Key = (Opening, i32);

struct Ghost {
    id: i32,
    sort: Sort,
    seen_by: Vec<String>,
    at: Point,
    yaw: f32,
    pitch: f32,
    /// What is seen of it, as it was when last looked at.
    looks: Vec<(String, String)>,
    looked: u64,
    made: u64,
    /// It sits on this one, and goes where that goes.
    rides: Option<i32>,
}

#[derive(Default)]
pub struct Ghosts {
    all: HashMap<Key, Ghost>,
}

/// The entries of an SNBT compound, each with its key.
fn entries(data: &str) -> Vec<(&str, &str)> {
    let Some(inner) = data.trim().strip_prefix('{').and_then(|d| d.strip_suffix('}')) else { return Vec::new() };
    let (mut depth, mut quote, mut escaped, mut start, mut colon) = (0, None, false, 0, None);
    let mut out = Vec::new();
    let mut end = |from: usize, colon: Option<usize>, to: usize| {
        if let Some(c) = colon {
            out.push((inner[from..c].trim().trim_matches('"'), inner[from..to].trim()));
        }
    };
    for (i, c) in inner.char_indices() {
        if let Some(q) = quote {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                _ if c == q => quote = None,
                _ => {}
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            ':' if depth == 0 && colon.is_none() => colon = Some(i),
            ',' if depth == 0 => {
                end(start, colon, i);
                (start, colon) = (i + 1, None);
            }
            _ => {}
        }
    }
    end(start, colon, inner.len());
    out
}

/// The entries that a likeness keeps, but for those that `own` gives it.
fn kept(data: &str, own: &[(&str, String)]) -> String {
    let theirs = entries(data).into_iter().filter(|(k, _)| !NOT_COPIED.contains(k) && !own.iter().any(|o| o.0 == *k)).map(|(_, e)| e.to_string());
    let own = own.iter().map(|(k, v)| format!("{k}:{v}"));
    format!("{{{}}}", theirs.chain(own).chain(["Tags:[\"threshold\"]".to_string()]).collect::<Vec<_>>().join(","))
}

/// What keeps a likeness from doing anything.
fn still(sort: Sort) -> Vec<(&'static str, String)> {
    let mut own = vec![("Silent", "1b"), ("Invulnerable", "1b"), ("NoGravity", "1b")];
    match sort {
        Sort::Mob => own.extend([("NoAI", "1b"), ("PersistenceRequired", "1b"), ("CanPickUpLoot", "0b"), ("DeathLootTable", "\"minecraft:empty\"")]),
        // (Nobody can touch one that is a marker, nor take what it wears.)
        Sort::Stand => own.extend([("Marker", "1b"), ("DisabledSlots", "4144959")]),
        Sort::Arrow => own.extend([("pickup", "0b"), ("damage", "0d")]),
        _ => {}
    }
    own.into_iter().map(|(k, v)| (k, v.to_string())).collect()
}

/// What stands after the key of an entry.
pub fn value<'a>(data: &'a str, key: &str) -> Option<&'a str> {
    let (_, entry) = entries(data).into_iter().find(|(k, _)| *k == key)?;
    entry.split_once(':').map(|(_, v)| v.trim())
}

fn number(v: &str) -> Option<i32> {
    v.trim().trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse().ok()
}

/// How a frame or a painting hangs on this side: which way, in which cell, and how far what is in it is turned.
fn hung(way: &Way, sort: Sort, data: &str) -> Option<([i32; 3], Vec<(&'static str, String)>)> {
    let block: Vec<i32> = value(data, "block_pos")?.trim_start_matches("[I;").trim_end_matches(']').split(',').filter_map(number).collect();
    let cell = way.back(block.try_into().ok()?);
    // (South, west, north, east, as yaw goes.)
    let turned = |d: i32| (d + 4 - i32::from(way.quarters)).rem_euclid(4);
    let mut own = still(sort);
    own.push(("block_pos", format!("[I;{},{},{}]", cell[0], cell[1], cell[2])));
    if sort == Sort::Painting {
        own.push(("facing", format!("{}b", turned(number(value(data, "facing")?)?))));
        return Some((cell, own));
    }
    const BY_YAW: [i32; 4] = [3, 4, 2, 5];
    let facing = number(value(data, "Facing")?)?;
    let turns = value(data, "ItemRotation").and_then(number).unwrap_or(0);
    let (facing, turns) = match (BY_YAW.iter().position(|f| *f == facing), facing) {
        (Some(d), _) => (BY_YAW[turned(d as i32) as usize], turns),
        // On the floor and on the ceiling the item turns instead of the frame.
        (None, 1) => (1, turns - 2 * i32::from(way.quarters)),
        (None, f) => (f, turns + 2 * i32::from(way.quarters)),
    };
    own.extend([("Facing", format!("{facing}b")), ("ItemRotation", format!("{}b", turns.rem_euclid(8))), ("Fixed", "1b".into())]);
    Some((cell, own))
}

/// What a cart carries, by its kind: the likeness is a plain cart, as the others do things.
fn load(kind: &str, data: &str) -> Option<String> {
    if let Some(state) = value(data, "DisplayState") {
        return Some(state.to_string());
    }
    let block = match kind.strip_prefix("minecraft:")?.strip_suffix("_minecart")? {
        "tnt" => "tnt",
        "chest" => "chest",
        "hopper" => "hopper",
        "furnace" => "furnace",
        "spawner" => "spawner",
        "command_block" => "command_block",
        _ => return None,
    };
    Some(format!("\"minecraft:{block}\""))
}

/// What is seen of an entity by its data.
fn visible(data: &str) -> Vec<(String, String)> {
    entries(data).into_iter().filter(|(k, _)| SEEN.contains(k)).map(|(k, e)| (k.to_string(), e.to_string())).collect()
}

/// The data that makes the one look like the other; none if something is gone, which data cannot say.
fn difference(old: &[(String, String)], new: &[(String, String)]) -> Option<String> {
    if old.iter().any(|(k, _)| !new.iter().any(|(n, _)| n == k)) {
        return None;
    }
    let mut out: Vec<&str> = new.iter().filter(|n| !old.contains(n)).map(|(_, e)| &**e).collect();
    if new.iter().any(|n| n.0 == "transformation" && !old.contains(n)) {
        out.push("start_interpolation:0");
    }
    Some(format!("{{{}}}", out.join(",")))
}

const SLOTS: [EquipmentSlot; 6] = [EquipmentSlot::MainHand, EquipmentSlot::OffHand, EquipmentSlot::Feet, EquipmentSlot::Legs, EquipmentSlot::Chest, EquipmentSlot::Head];

fn person(p: &Player) -> Npc {
    let skin = server::skin_textures(p.id).map_or_else(|| NpcSkin::Player(p.name.clone()), NpcSkin::Textures);
    let pose = if p.sneaking { NpcPose::Crouching } else { NpcPose::Standing };
    Npc { name: Some(p.name.clone()), pose, ..Npc::new("").skin(skin) }
}

/// What a player wears and holds, in the order of `SLOTS`. (`equipment` knows of mobs only.)
fn outfit(p: &Player) -> Vec<Option<ItemStack>> {
    let mut all = server::inventory(p.id);
    let mut slot = |i: usize| all.get_mut(i).and_then(Option::take);
    [p.held_item.clone(), slot(40), slot(36), slot(37), slot(38), slot(39)].into()
}

/// What a player wears and holds, and how they stand.
fn worn(p: &Player) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = outfit(p).iter().enumerate().map(|(i, item)| (i.to_string(), format!("{item:?}"))).collect();
    out.push(("sneaks".into(), p.sneaking.to_string()));
    out
}

fn dress(id: i32, like: Vec<Option<ItemStack>>) {
    for (slot, item) in SLOTS.into_iter().zip(like) {
        let _ = server::set_equipment(id, slot, item.as_ref(), Some(0.0));
    }
}

/// Another frame or painting hangs where this one would, and either would push the other off its wall.
fn taken(at: Location, ghosts: &Ghosts) -> bool {
    let hangs = |e: &Entity| Sort::of(e).is_some_and(Sort::hangs);
    server::entities_near(at, 2.5).iter().any(|e| hangs(e) && !ghosts.is_one(e.id))
}

impl Ghosts {
    pub fn is_one(&self, id: i32) -> bool {
        self.all.values().any(|g| g.id == id)
    }

    /// Puts one there. Also what is seen of it, to be compared with later.
    fn spawn(&self, way: &Way, e: &Entity, sort: Sort, at: Location, players: &[Player]) -> Result<(i32, Vec<(String, String)>), String> {
        if sort == Sort::Player {
            let p = players.iter().find(|p| p.id == e.id).ok_or("they left")?;
            let id = person(p).spawn(at)?.id;
            dress(id, outfit(p));
            return Ok((id, worn(p)));
        }
        let data = server::entity_data(e.id).ok_or("it is gone")?;
        let looks = visible(&data);
        let id = match sort {
            // (Fireworks, clouds and the like are none of what is told of above.)
            Sort::Mob if server::mob(e.id).is_none() => return Err("it is no mob".into()),
            Sort::Person => {
                let npc = Npc { watches: 0.0, immovable: true, invulnerable: true, ..server::get_npc(e.id).ok_or("it is gone")? };
                let id = npc.spawn(at)?.id;
                dress(id, server::equipment(e.id));
                id
            }
            Sort::Item => {
                let item = value(&data, "Item").ok_or("nothing in it")?;
                server::spawn_entity("minecraft:item_display", at, Some(&format!("{{item:{item},item_display:\"ground\",Tags:[\"threshold\"]}}")))?
            }
            Sort::Block => {
                let state = value(&data, "BlockState").or(value(&data, "block_state")).unwrap_or("\"minecraft:tnt\"");
                let middle = "transformation:{left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f],translation:[-0.5f,0f,-0.5f],scale:[1f,1f,1f]}";
                server::spawn_entity("minecraft:block_display", at, Some(&format!("{{block_state:{state},{middle},Tags:[\"threshold\"]}}")))?
            }
            Sort::Cart => {
                let mut own = still(sort);
                own.extend(load(&e.kind, &data).map(|l| ("DisplayState", l)));
                server::spawn_entity("minecraft:minecart", at, Some(&kept(&data, &own)))?
            }
            _ if sort.hangs() => {
                let (cell, own) = hung(way, sort, &data).ok_or("it does not hang")?;
                let at = Location { x: f64::from(cell[0]) + 0.5, y: f64::from(cell[1]) + 0.5, z: f64::from(cell[2]) + 0.5, ..at };
                if taken(at, self) {
                    return Err("something hangs there".into());
                }
                server::spawn_entity(&e.kind, at, Some(&kept(&data, &own)))?
            }
            _ => server::spawn_entity(&e.kind, at, Some(&kept(&data, &still(sort))))?,
        };
        Ok((id, looks))
    }

    /// Makes it look as the one it is like looks now. False: it has to be made anew.
    fn look_again(g: &mut Ghost, e: &Entity, players: &[Player]) -> bool {
        let now = match g.sort {
            Sort::Player => players.iter().find(|p| p.id == e.id).map(worn).unwrap_or_default(),
            _ => match server::entity_data(e.id) {
                Some(data) => visible(&data),
                None => return false,
            },
        };
        if now == g.looks {
            return true;
        }
        let done = match g.sort {
            Sort::Player => {
                players.iter().find(|p| p.id == e.id).is_some_and(|p| {
                    dress(g.id, outfit(p));
                    server::set_npc(g.id, &person(p)).is_ok()
                })
            }
            Sort::Mob | Sort::Display | Sort::Stand => difference(&g.looks, &now).is_some_and(|d| server::merge_entity_data(g.id, &d).is_ok()),
            _ => false,
        };
        g.looks = now;
        done
    }

    /// Brings the likenesses at one gate up to date. `viewers`: who looks through it, and from where.
    pub fn follow(&mut self, way: &Way, viewers: &[(String, Point)], players: &[Player], behind: &Behind, depth: i32, now: u64) {
        let to = way.to.center();
        let dim = dims::from_code(way.to.dim);
        let near = if viewers.is_empty() { Vec::new() } else { server::entities_near(Location { dimension: dim, x: to[0], y: to[1], z: to[2], yaw: 0.0, pitch: 0.0 }, REACH * f64::from(depth)) };
        let mut near: Vec<(f64, &Entity, Sort)> = near
            .iter()
            .filter_map(|e| Some((e, Sort::of(e)?)))
            .filter(|(e, _)| !self.is_one(e.id))
            .filter(|(e, sort)| *sort != Sort::Player || players.iter().any(|p| p.id == e.id && p.game_mode != GameMode::Spectator))
            .map(|(e, sort)| ((e.location.x - to[0]).powi(2) + (e.location.y - to[1]).powi(2) + (e.location.z - to[2]).powi(2), e, sort))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let cones: Vec<(&String, Cone)> = viewers.iter().map(|(who, eye)| (who, Cone::new(way, *eye))).collect();
        let mut there: HashSet<i32> = HashSet::new();
        for (_, e, sort) in near {
            if there.len() >= MOST {
                break;
            }
            let at = way.point_back([e.location.x, e.location.y, e.location.z]);
            // (Nobody sees their own likeness: it would be them, seen from behind.)
            let sees = |who: &String, c: &Cone| *who != e.uuid && (c.sees(way, at) || c.sees(way, [at[0], at[1] + 1.4, at[2]]));
            let mut by: Vec<String> = cones.iter().filter(|(who, c)| sees(who, c)).map(|(who, _)| who.to_string()).collect();
            // Who does not see the one does not see the other.
            if !by.is_empty() && sort == Sort::Player {
                by.retain(|who| players.iter().find(|p| p.uuid == *who).is_none_or(|p| behind.sees(p, e.id)));
            } else if !by.is_empty()
                && let Some(only) = behind.seen_by(e.id)
            {
                by.retain(|who| only.contains(who));
            }
            if by.is_empty() {
                continue;
            }
            by.sort();
            let (mut yaw, pitch) = (way.yaw_back(e.location.yaw), e.location.pitch);
            let mut at = at;
            if sort == Sort::Item {
                yaw = (now as f32 * SPIN) % 360.0 - 180.0;
                at[1] += 0.2;
            }
            let place = Location { dimension: dims::from_code(way.from.dim), x: at[0], y: at[1], z: at[2], yaw, pitch };
            let key = (way.from, e.id);
            let ridden = |of: i32| server::vehicle(of).and_then(|v| Some(self.all.get(&(way.from, v))?.id));
            let old = self.all.get(&key).filter(|g| now >= g.looked + LOOK_AGAIN).map(|_| ridden(e.id));
            let mut last = None;
            if let Some(g) = self.all.get_mut(&key) {
                let mut stays = server::get_entity(g.id).is_some_and(|mine| {
                    let l = mine.location;
                    let off = (0..3).any(|i| (g.at[i] - at[i]).abs() > 0.01) || (g.yaw - yaw).abs() > 1.0 || (g.pitch - pitch).abs() > 1.0;
                    // (Boats and carts may roll away by themselves.)
                    let moved = matches!(sort, Sort::Boat | Sort::Cart) && ((l.x - at[0]).abs() + (l.y - at[1]).abs() + (l.z - at[2]).abs()) > 0.05;
                    if (off && sort.hangs()) || g.sort != sort {
                        return false;
                    }
                    if (off || moved) && g.rides.is_none() {
                        let _ = server::teleport(g.id, place);
                    }
                    (g.at, g.yaw, g.pitch) = (at, yaw, pitch);
                    true
                });
                if stays && let Some(rides) = old {
                    g.looked = now;
                    if rides != g.rides {
                        match rides {
                            Some(v) => _ = server::mount(g.id, v),
                            None => _ = server::dismount(g.id),
                        }
                        g.rides = rides;
                    }
                    stays = Self::look_again(g, e, players);
                } else if stays && sort == Sort::Display {
                    stays = Self::look_again(g, e, players);
                }
                stays &= sort != Sort::Painting || now < g.made + HANG_AGAIN;
                if stays {
                    there.insert(e.id);
                    if g.seen_by != by && server::set_seen_by(g.id, Some(&by)).is_ok() {
                        g.seen_by = by;
                    }
                    continue;
                }
                last = Some(g.id);
            }
            let made = self.spawn(way, e, sort, place, players);
            // (The old one goes after the new one has come, so that nothing blinks.)
            if let Some(id) = last {
                server::remove_entity(id);
                self.all.remove(&key);
            }
            let Ok((id, looks)) = made else { continue };
            if server::set_seen_by(id, Some(&by)).is_err() || server::set_saved(id, false).is_err() {
                server::remove_entity(id);
                continue;
            }
            there.insert(e.id);
            self.all.insert(key, Ghost { id, sort, seen_by: by, at, yaw, pitch, looks, looked: now, made: now, rides: None });
        }
        self.all.retain(|(gate, of), g| {
            let stays = *gate != way.from || there.contains(of);
            if !stays {
                server::remove_entity(g.id);
            }
            stays
        });
    }

    /// Nobody looks through these gates any more.
    pub fn keep_only(&mut self, gates: &[Opening]) {
        self.all.retain(|(gate, _), g| {
            let stays = gates.contains(gate);
            if !stays {
                server::remove_entity(g.id);
            }
            stays
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_likeness_has() {
        let data = r#"{UUID:[I;1,2,3,4],Color:14b,Pos:[1.0d,2.0d,3.0d],CustomName:'{"text":"a, b: {c}"}',data:{x:{y:1}},NoAI:0b,"Age":-5}"#;
        let l = kept(data, &still(Sort::Mob));
        assert!(l.starts_with(r#"{Color:14b,CustomName:'{"text":"a, b: {c}"}',"Age":-5,Silent:1b"#), "{l}");
        assert!(!l.contains("UUID") && !l.contains("Pos") && !l.contains("data"));
    }
    #[test]
    fn a_change_is_told_and_no_more() {
        let old = visible(r#"{Health:5f,Color:1b,transformation:{scale:[1f,1f,1f]}}"#);
        assert_eq!(difference(&old, &visible(r#"{Health:4f,Color:2b,transformation:{scale:[1f,1f,1f]}}"#)).unwrap(), "{Color:2b}");
        let grown = visible(r#"{Color:1b,transformation:{scale:[2f,1f,1f]}}"#);
        assert_eq!(difference(&old, &grown).unwrap(), "{transformation:{scale:[2f,1f,1f]},start_interpolation:0}");
        assert_eq!(difference(&old, &visible("{Color:1b}")), None);
    }

    #[test]
    fn frames_turn_with_the_gate() {
        use crate::gate::Along;
        let gate = |at| Opening { dim: 0, along: Along::X, at, lo: 0, hi: 1, low: 64, high: 66 };
        let data = "{Facing:3b,ItemRotation:1b,block_pos:[I;1,65,30]}";
        for quarters in [0, 2] {
            let way = Way::new(gate(0), gate(20), quarters);
            let (cell, own) = hung(&way, Sort::Frame, data).unwrap();
            assert_eq!(way.cell(cell), [1, 65, 30]);
            let facing = own.iter().find(|o| o.0 == "Facing").unwrap();
            assert_eq!(facing.1, if quarters == 0 { "3b" } else { "2b" });
        }
        let floor = hung(&Way::new(gate(0), gate(20), 2), Sort::Frame, "{Facing:1b,ItemRotation:1b,block_pos:[I;1,65,30]}").unwrap().1;
        assert!(floor.contains(&("ItemRotation", "5b".to_string())), "{floor:?}");
    }
}
