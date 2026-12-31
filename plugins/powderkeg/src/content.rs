//! What the plugin brings along: its items, blocks, models and sounds.

use crate::ordnance::PIECES;
use crate::{ID, advancements, arms, feats, loot};
use flint_plugin::prelude::*;

macro_rules! png {
    ($name:literal) => {
        include_bytes!(concat!("../assets/models/", $name, ".png"))
    };
}

/// The pictures that models may name.
const PICTURES: &[(&str, &[u8])] = &[
    ("oak", png!("oak")),
    ("tar", png!("tar")),
    ("iron", png!("iron")),
    ("steel", png!("steel")),
    ("bronze", png!("bronze")),
    ("red", png!("red")),
    ("rope", png!("rope")),
    ("ember", png!("ember")),
    ("bore", png!("bore")),
];

macro_rules! shapes {
    ($($name:literal)*) => { &[$(($name, include_str!(concat!("../assets/models/", $name, ".json")))),*] };
}

const SHAPES: &[(&str, &str)] = shapes! {
    "cannon" "cannon_barrel" "cannon_carriage" "mortar" "mortar_barrel" "mortar_carriage" "swivel" "swivel_barrel" "swivel_carriage"
    "rack" "rack_barrel" "rack_carriage" "speck" "keg" "ball" "hot_ball" "bomb" "smoke_ball" "pot" "flying_rocket"
};

const PUFFS: &[(&str, &str)] = shapes! { "puff_a" "puff_b" "puff_c" };

fn models() -> Vec<CustomModel> {
    let mut all = Vec::new();
    for (name, text) in SHAPES {
        // Cannons and swivel guns are of iron or bronze: what the drawing calls metal.
        let metal: &[u8] = if name.starts_with("cannon") { png!("steel") } else { png!("bronze") };
        let used = PICTURES.iter().copied().chain([("metal", metal)]).filter(|(key, _)| text.contains(&format!("\"#{key}\"")));
        all.push(used.fold(CustomModel::new(name, text), |m, (key, png)| m.texture(key, png)));
    }
    for (name, text) in PUFFS {
        for (kind, side, light) in [("smoke", png!("smoke") as &[u8], png!("smoke_light") as &[u8]), ("soot", png!("soot"), png!("soot_light"))] {
            all.push(CustomModel::new(&format!("{name}_{kind}"), text).texture("side", side).texture("light", light));
        }
    }
    all
}

fn blocks() -> Vec<CustomBlock> {
    let mut all = Vec::new();
    for p in PIECES {
        let wood = p.id == "rocket_rack";
        all.push(
            CustomBlock::new(p.id, p.name, if wood { png!("oak") } else { png!("iron") })
                .model(p.model)
                .material(if wood { BlockMaterial::Wood } else { BlockMaterial::Metal })
                .hardness(3.0)
                .blast_resistance(12.0)
                .fireproof()
                .turns(BlockTurn::Horizontal)
                .property("bare", [BlockValue::new("false"), BlockValue::new("true").model("speck")])
                .keeps_data()
                .item_traits(ItemTraits::default().description(&format!("§7{}", p.about))),
        );
    }
    all.push(
        CustomBlock::new("powder_keg", "Powder Keg", png!("oak"))
            .model("keg")
            .material(BlockMaterial::Wood)
            .hardness(1.0)
            // (The blast of another one does not break it: it goes off itself.)
            .blast_resistance(1200.0)
            .fireproof()
            .item_traits(ItemTraits::default().description("§7Detonates from fire, bullets, redstone, or nearby blasts.\n§7Packs a bigger punch than you'd expect.")),
    );
    all.push(
        CustomBlock::new("powder_trail", "Powder Trail", png!("trail"))
            .shape(BlockShape::Thin)
            .see_through()
            .material(BlockMaterial::Dirt)
            .hardness(0.0)
            .fireproof()
            .item_texture(png!("trail"))
            .item_traits(ItemTraits::default().description("§7Burns along the ground to ignite kegs, TNT, and cannons.")),
    );
    all
}

fn sounds() -> Vec<CustomSound> {
    let s = |name: &str, file: &[u8], says: &str, range: u32| CustomSound::new(name, file).subtitle(says).range(range).category(SoundCategory::Player);
    macro_rules! ogg {
        ($name:literal) => {
            include_bytes!(concat!("../assets/sounds/", $name, ".ogg"))
        };
    }
    vec![
        s("pistol", ogg!("pistol1"), "Pistol fires", 80).or(ogg!("pistol2")),
        s("musket", ogg!("musket1"), "Musket fires", 128).or(ogg!("musket2")),
        s("blunderbuss", ogg!("blunderbuss1"), "Blunderbuss fires", 112).or(ogg!("blunderbuss2")),
        s("cannon", ogg!("cannon1"), "Cannon fires", 256).or(ogg!("cannon2")),
        s("mortar", ogg!("mortar"), "Mortar fires", 192),
        s("swivel", ogg!("swivel"), "Swivel gun fires", 160),
        s("rocket", ogg!("rocket"), "Rocket hisses", 96),
        s("fuse", ogg!("fuse"), "Fuse burns", 20),
        s("cock", ogg!("cock"), "Flintlock clicks", 14),
        s("dry", ogg!("dry"), "Dry fire click", 14),
        s("ram", ogg!("ram"), "Ramrod scrapes", 14),
        s("load", ogg!("load"), "Gunpowder pours", 14),
        s("load_big", ogg!("load_big"), "Cannon loads", 20),
        s("whizz", ogg!("whizz"), "Bullet whizzes past", 14),
        s("hit", ogg!("hit"), "Bullet impacts", 24),
        s("crash", ogg!("crash"), "Cannonball impacts", 64),
    ]
}

/// The kinds of harm. Bullets go off a shield, and armour against arrows helps against them.
const SHOT: &str = r#"{"exhaustion":0.1,"message_id":"arrow","scaling":"when_caused_by_living_non_player"}"#;

pub fn content(chests: f64) -> Content {
    let mut c = Content::new()
        .particle(CustomParticle::new("spark", png!("spark")).size(0.22).end_size(0.05).life(4, 12).gravity(0.03).drag(0.12).glows())
        .particle(CustomParticle::new("flash", png!("spark")).size(1.1).end_size(0.2).life(2, 3).glows())
        .particle(CustomParticle::new("wisp", png!("wisp")).size(0.16).end_size(0.05).life(8, 16).drag(0.1).fades())
        .world_file("powderkeg/damage_type/shot.json", SHOT)
        .world_file("minecraft/tags/damage_type/is_projectile.json", r#"{"values":["powderkeg:shot"]}"#)
        .world_file("minecraft/tags/damage_type/bypasses_cooldown.json", r#"{"values":["powderkeg:shot"]}"#);
    for m in models() {
        c = c.model(m);
    }
    for s in sounds() {
        c = c.sound(s);
    }
    for b in blocks() {
        c = c.block(b);
    }
    for i in arms::items() {
        c = c.item(i);
    }
    for r in arms::recipes() {
        c = c.recipe(r);
    }
    for l in loot::chests(chests) {
        c = c.loot(l);
    }
    feats::content(c, ID, "minecraft:block/spruce_planks", &advancements::all())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_have_all_their_pictures() {
        for (name, text) in SHAPES.iter().chain(PUFFS) {
            let j: serde_json::Value = serde_json::from_str(text).unwrap();
            for e in j["elements"].as_array().unwrap() {
                for k in ["from", "to"] {
                    // (Bedrock's blocks reach no farther.)
                    assert!(e[k].as_array().unwrap().iter().all(|v| (-14.0..=30.0).contains(&v.as_f64().unwrap())), "{name} is too large: {e}");
                }
                for f in e["faces"].as_object().unwrap().values() {
                    let key = f["texture"].as_str().unwrap().trim_start_matches('#');
                    assert!(["metal", "side", "light"].contains(&key) || PICTURES.iter().any(|p| p.0 == key), "{name}: {key}");
                }
            }
        }
        for p in PIECES {
            assert!([String::new(), "_barrel".into(), "_carriage".into()].iter().all(|k| SHAPES.iter().any(|s| s.0 == format!("{}{k}", p.model))), "{}", p.id);
        }
    }

    #[test]
    fn every_sound_that_is_named_is_there() {
        let there = sounds();
        let named = crate::arms::GUNS.iter().map(|g| g.sound).chain(PIECES.iter().map(|p| p.sound));
        for n in named {
            assert!(there.iter().any(|s| s.name == n), "{n}");
        }
    }
}
