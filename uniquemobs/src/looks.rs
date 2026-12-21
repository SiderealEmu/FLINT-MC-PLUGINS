//! The wardrobe: faces, clothes and the mini-bosses' gear as items of the plugin's own, and
//! which mob wears what.

use crate::art::{self, Piece, Picture};
use crate::config::Looks;
use crate::rng::Rng;
use flint_plugin::prelude::*;

/// The plugin's id, which its items' ids start with.
pub const ID: &str = "uniquemobs";
/// The folder of custom faces, in the plugin's own folder.
pub const FACES: &str = "/faces";
pub const SKELETON_FACES: &str = "/faces/skeletons";
/// The most custom faces of each kind (every one is in the pack players download).
const MAX_CUSTOM: usize = 200;

macro_rules! pictures {
    ($folder:literal: $($name:literal)*) => {
        &[$(($name, include_bytes!(concat!("../assets/", $folder, "/", $name, ".png")) as &[u8])),*]
    };
}

type Pictures = &'static [(&'static str, &'static [u8])];

pub static FACES_DRAWN: Pictures = pictures!("faces": "bandaged" "beanie" "blonde" "bookworm" "brains" "builder" "clown" "cook" "cool" "farmhand"
    "ginger" "grandma" "grandpa" "jogger" "officer" "pirate" "punk" "scarred" "shaggy" "trucker");
pub static SKULLS: Pictures = pictures!("skulls": "corsair" "cracked" "ember" "flowered" "gentleman" "miner" "mossy" "painted");
pub static SHIRTS: Pictures = pictures!("shirts": "apron" "band_shirt" "cardigan" "flannel" "football" "gown" "hoodie" "lab_coat" "lumberjack"
    "prisoner" "rags" "striped" "suit" "sweater" "tropical" "uniform" "varsity" "work_vest");
pub static TROUSERS: Pictures = pictures!("trousers": "capris" "cargo" "jeans" "khakis" "patched" "prison_bottoms" "ripped_jeans" "skirt" "slacks"
    "track_bottoms");
pub static SHOES: Pictures = pictures!("shoes": "dress_shoes" "one_sock" "slippers" "sneakers" "wellingtons" "white_trainers" "work_boots");
pub static GEAR: Pictures = pictures!("bosses":
    "butcher_helmet" "butcher_chestplate" "butcher_leggings" "butcher_boots"
    "plague_doctor_helmet" "plague_doctor_chestplate" "plague_doctor_leggings" "plague_doctor_boots"
    "gravedigger_helmet" "gravedigger_chestplate" "gravedigger_leggings" "gravedigger_boots"
    "riot_guard_helmet" "riot_guard_chestplate" "riot_guard_leggings" "riot_guard_boots"
    "sand_pharaoh_helmet" "sand_pharaoh_chestplate" "sand_pharaoh_leggings" "sand_pharaoh_boots"
    "drowned_admiral_helmet" "drowned_admiral_chestplate" "drowned_admiral_leggings" "drowned_admiral_boots"
    "dread_ranger_helmet" "dread_ranger_chestplate" "dread_ranger_leggings" "dread_ranger_boots"
    "frost_reaver_helmet" "frost_reaver_chestplate" "frost_reaver_leggings" "frost_reaver_boots"
    "ember_knight_helmet" "ember_knight_chestplate" "ember_knight_leggings" "ember_knight_boots");

/// Whole outfits: a face, a shirt, trousers and shoes that belong together.
const OUTFITS: &[[&str; 4]] = &[
    ["cook", "apron", "slacks", "dress_shoes"],
    ["builder", "work_vest", "cargo", "work_boots"],
    ["farmhand", "flannel", "jeans", "wellingtons"],
    ["officer", "uniform", "slacks", "dress_shoes"],
    ["scarred", "prisoner", "prison_bottoms", "one_sock"],
    ["bookworm", "lab_coat", "khakis", "dress_shoes"],
    ["grandma", "cardigan", "skirt", "slippers"],
    ["cool", "suit", "slacks", "dress_shoes"],
    ["jogger", "football", "track_bottoms", "white_trainers"],
    ["pirate", "striped", "capris", "work_boots"],
    ["punk", "band_shirt", "ripped_jeans", "work_boots"],
    ["ginger", "lumberjack", "jeans", "work_boots"],
];

/// The skins of a drawn face or skull: the end of its item's name, and the colour (none: as
/// drawn).
const SKINS: &[(&str, Option<[u8; 3]>)] = &[("", None), ("_husk", Some([124, 111, 84])), ("_drowned", Some([74, 136, 142])), ("_frostbite", Some([112, 160, 158]))];
const BONES: &[(&str, Option<[u8; 3]>)] = &[("", None), ("_wither", Some([54, 54, 56]))];

/// What a mob can show of the wardrobe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wearer {
    /// The face pictures it uses and the end of their items' names; none for heads of
    /// another shape (piglins, zombie villagers), which wear clothes only.
    pub face: Option<Face>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Zombie(&'static str),
    Skull(&'static str),
}

pub fn wearer(kind: &str) -> Option<Wearer> {
    let face = match kind.strip_prefix("minecraft:")? {
        "zombie" => Some(Face::Zombie("")),
        "husk" => Some(Face::Zombie("_husk")),
        "drowned" => Some(Face::Zombie("_drowned")),
        "frostbite" => Some(Face::Zombie("_frostbite")),
        "skeleton" | "stray" | "bogged" | "parched" => Some(Face::Skull("")),
        "wither_skeleton" => Some(Face::Skull("_wither")),
        "zombie_villager" | "zombified_piglin" => None,
        _ => return None,
    };
    Some(Wearer { face })
}

/// Names of the custom faces that are items since the server started.
#[derive(Default)]
pub struct Custom {
    pub zombies: Vec<String>,
    pub skeletons: Vec<String>,
}

/// What a mob is to put on: item ids (without the plugin's name) for head, chest, legs, feet.
pub type Outfit = [Option<String>; 4];

pub fn dress(w: Wearer, c: &Looks, custom: &Custom, rng: &mut Rng) -> Outfit {
    let mut out = Outfit::default();
    let clothed = rng.chance(c.clothes_chance);
    let faced = rng.chance(c.face_chance);
    let customs = match w.face {
        Some(Face::Zombie(_)) => &custom.zombies,
        _ => &custom.skeletons,
    };
    let own_head = faced && w.face.is_some() && !customs.is_empty() && rng.chance(c.custom_share);
    if own_head {
        out[0] = rng.pick(customs).map(|n| format!("head_{n}"));
    }
    if clothed && rng.chance(c.outfit_chance) {
        if let Some([face, shirt, trousers, shoes]) = rng.pick(OUTFITS) {
            if let (true, false, Some(Face::Zombie(skin))) = (faced, own_head, w.face) {
                out[0] = Some(format!("face_{face}{skin}"));
            }
            out[1] = Some(format!("shirt_{shirt}"));
            out[2] = Some(format!("trousers_{trousers}"));
            out[3] = Some(format!("shoes_{shoes}"));
        }
    } else if clothed {
        let mut some = |p: f64, kind: &str, of: Pictures| rng.chance(p).then(|| rng.pick(of).map(|(n, _)| format!("{kind}_{n}"))).flatten();
        out[1] = some(0.85, "shirt", SHIRTS);
        out[2] = some(0.75, "trousers", TROUSERS);
        out[3] = some(0.6, "shoes", SHOES);
    }
    if faced && out[0].is_none() {
        out[0] = match w.face {
            Some(Face::Zombie(skin)) => rng.pick(FACES_DRAWN).map(|(n, _)| format!("face_{n}{skin}")),
            Some(Face::Skull(bone)) => rng.pick(SKULLS).map(|(n, _)| format!("skull_{n}{bone}")),
            None => None,
        };
    }
    out
}

/// The item of a drawn face for another zombie's skin: `uniquemobs:face_cook` on a drowned is
/// `uniquemobs:face_cook_drowned`.
pub fn reskinned(id: &str, skin: &str) -> Option<String> {
    let name = id.strip_prefix(ID)?.strip_prefix(":face_")?;
    let plain = SKINS.iter().filter(|(end, _)| !end.is_empty()).find_map(|(end, _)| name.strip_suffix(end)).unwrap_or(name);
    Some(format!("{ID}:face_{plain}{skin}"))
}

/// `work_boots` as players read it: `Work Boots`.
pub fn title(name: &str) -> String {
    name.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A piece of the wardrobe as an item. Clothes are only looks: no armour, and a face keeps
/// no sun off. The bosses' gear protects like iron.
fn piece(name: &str, shown: &str, piece: Piece, worn: &Picture, gear: bool) -> CustomItem {
    let slot = match piece {
        Piece::Head => ArmourPiece::Helmet,
        Piece::Chest => ArmourPiece::Chestplate,
        Piece::Legs => ArmourPiece::Leggings,
        Piece::Feet => ArmourPiece::Boots,
    };
    let look = if gear { ArmourLook::Iron } else { ArmourLook::Leather };
    let mut spec = ArmourSpec::new(slot, look).worn(&worn.encode()).worn_by_babies(&art::baby(worn, piece).encode());
    if gear {
        spec = spec.toughness(1.0).durability(420);
    } else {
        spec = spec.protection(0).durability(200).no_shade();
    }
    CustomItem::new(name, shown, &art::icon(worn, piece).encode()).armour(spec)
}

/// Every item of the plugin. Custom faces that cannot be read come back as problems.
pub fn items(custom: &[(String, Vec<u8>)]) -> (Vec<CustomItem>, Vec<String>) {
    let (mut out, mut problems) = (Vec::new(), Vec::new());
    let read = |name: &str, png: &[u8]| Picture::decode(png).unwrap_or_else(|e| panic!("the picture {name}: {e}"));
    for (prefix, shown, of, skins) in [("face", "Mask", FACES_DRAWN, SKINS), ("skull", "Skull", SKULLS, BONES)] {
        for (name, png) in of {
            let drawn = read(name, png);
            for (end, colour) in skins {
                let kind = title(end);
                let shown = format!("{} {}{shown}", title(name), if kind.is_empty() { kind } else { kind + " " });
                out.push(piece(&format!("{prefix}_{name}{end}"), &shown, Piece::Head, &drawn.with_skin(*colour), false));
            }
        }
    }
    for (prefix, of, slot) in [("shirt", SHIRTS, Piece::Chest), ("trousers", TROUSERS, Piece::Legs), ("shoes", SHOES, Piece::Feet)] {
        out.extend(of.iter().map(|(name, png)| piece(&format!("{prefix}_{name}"), &title(name), slot, &read(name, png), false)));
    }
    for (name, png) in GEAR {
        let slot = match name.rsplit_once('_').map(|(_, part)| part) {
            Some("helmet") => Piece::Head,
            Some("chestplate") => Piece::Chest,
            Some("leggings") => Piece::Legs,
            _ => Piece::Feet,
        };
        out.push(piece(name, &title(name), slot, &read(name, png).with_skin(None), true));
    }
    for (name, png) in custom {
        match Picture::decode(png).and_then(|p| art::face_of_skin(&p)) {
            Ok(face) => out.push(piece(&format!("head_{name}"), &title(name), Piece::Head, &face, false)),
            Err(e) => problems.push(format!("the custom head {name} is left out: {e}")),
        }
    }
    (out, problems)
}

/// The names of the pictures in a folder of custom faces, sorted.
pub fn custom_names(folder: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| f.file_name().to_str()?.strip_suffix(".png").map(str::to_string))
        .filter(|n| n.len() <= 32 && !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
        .collect();
    names.sort();
    names.truncate(MAX_CUSTOM);
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn everything_a_mob_is_told_to_wear_exists() {
        let mut skin = Picture::new(64, 64);
        skin.px.fill([1, 2, 3, 255]);
        let custom = [("wizard".to_string(), skin.encode()), ("broken".to_string(), b"no".to_vec())];
        let (items, problems) = items(&custom);
        assert_eq!(problems.len(), 1);
        let names: HashSet<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names.len(), items.len(), "no name twice");
        assert!(names.iter().all(|n| n.len() <= 48) && items.iter().all(|i| i.display_name.chars().count() <= 64));
        let customs = Custom { zombies: vec!["wizard".into()], skeletons: Vec::new() };
        let mut rng = Rng::new(3);
        let (mut heads, mut looks) = (0, HashSet::new());
        for kind in ["zombie", "husk", "drowned", "frostbite", "skeleton", "wither_skeleton", "zombie_villager", "zombified_piglin"] {
            let w = wearer(&format!("minecraft:{kind}")).unwrap();
            for _ in 0..2000 {
                let o = dress(w, &Looks::default(), &customs, &mut rng);
                assert!(o.iter().flatten().all(|n| names.contains(n.as_str())), "{o:?}");
                assert!(w.face.is_some() || o[0].is_none());
                heads += (o[0].as_deref() == Some("head_wizard")) as u32;
                looks.insert(o);
            }
        }
        assert!(looks.len() > 4000, "too few looks: {}", looks.len());
        assert!((2400..4000).contains(&heads), "custom heads are used: {heads}");
        assert!(wearer("minecraft:cow").is_none() && wearer("minecraft:item").is_none());
    }

    #[test]
    fn names_read_well() {
        assert_eq!(title("work_boots"), "Work Boots");
        assert_eq!(items(&[]).0.iter().find(|i| i.name == "face_punk_husk").unwrap().display_name, "Punk Husk Mask");
    }
}
