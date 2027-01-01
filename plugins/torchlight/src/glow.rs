//! How much light items and mobs give, where the block of the same name does not say it.

/// Items that are no blocks, or whose block shines another way than the item should.
const ITEMS: &[(&str, u8)] = &[
    ("minecraft:lava_bucket", 15),
    ("minecraft:nether_star", 10),
    ("minecraft:fire_charge", 10),
    ("minecraft:blaze_rod", 10),
    ("minecraft:glow_berries", 9),
    ("minecraft:blaze_powder", 8),
    ("minecraft:glowstone_dust", 8),
    ("minecraft:glow_ink_sac", 6),
    ("minecraft:magma_cream", 6),
    ("minecraft:ender_eye", 5),
    ("minecraft:spectral_arrow", 5),
    ("minecraft:experience_bottle", 5),
    ("minecraft:prismarine_crystals", 5),
    ("minecraft:echo_shard", 3),
    // One pickle in water has this. In a hand it is no lamp.
    ("minecraft:sea_pickle", 4),
    ("emberdeep:cinder_heart", 9),
    ("emberdeep:ember_shard", 7),
    ("fathoms:angler_light", 12),
    ("lastlight:star_shard", 7),
    ("saga:lantern", 12),
    ("landmarks:delvers_lamp", 14),
    ("landmarks:sun_heart", 9),
    ("wilderkin:phoenix_plume", 7),
];

/// Mobs that glow by themselves, and what flies and burns.
const MOBS: &[(&str, u8)] = &[
    ("minecraft:blaze", 12),
    ("minecraft:magma_cube", 8),
    ("minecraft:glow_squid", 9),
    ("minecraft:allay", 4),
    ("minecraft:vex", 4),
    ("minecraft:tnt", 10),
    ("minecraft:end_crystal", 12),
    ("minecraft:fireball", 14),
    ("minecraft:small_fireball", 12),
    ("minecraft:dragon_fireball", 10),
    ("minecraft:spectral_arrow", 6),
    ("minecraft:eye_of_ender", 7),
    ("minecraft:firework_rocket", 10),
    ("minecraft:lightning_bolt", 15),
    ("emberdeep:cinder_king", 12),
    ("fathoms:moonjelly", 7),
    ("fathoms:lumajelly", 10),
    ("fathoms:lanternfish", 9),
    ("fathoms:anglerfish", 9),
    ("fathoms:volteel", 6),
    ("lastlight:lanternmoth", 10),
    ("lastlight:voidwisp", 10),
];

/// Open flames, by a part of the name: water puts them out.
const FLAMES: &[&str] = &["torch", "campfire", "candle", "fire_charge", "blaze_powder", "lava_bucket"];

fn find(list: &[(&str, u8)], id: &str) -> Option<u8> {
    list.iter().find(|(name, _)| *name == id).map(|(_, level)| *level)
}

pub fn item(id: &str) -> Option<u8> {
    find(ITEMS, id)
}

pub fn mob(kind: &str) -> u8 {
    find(MOBS, kind).unwrap_or(0)
}

pub fn is_flame(id: &str) -> bool {
    // (A redstone torch burns on under water no more than others.)
    FLAMES.iter().any(|f| id.contains(f))
}

/// Whether something can burn, hold things or glow: not an item, a picture or an orb.
pub fn is_body(kind: &str) -> bool {
    const THINGS: [&str; 13] = [
        "item", "item_display", "block_display", "text_display", "interaction", "marker", "experience_orb", "item_frame", "glow_item_frame", "painting", "leash_knot", "area_effect_cloud",
        "falling_block",
    ];
    kind.strip_prefix("minecraft:").is_none_or(|k| !THINGS.contains(&k) && !k.ends_with("_boat") && !k.ends_with("_raft") && !k.ends_with("minecart"))
}

/// What moves faster than it can be looked for now and then: it is noticed as it comes.
pub fn is_quick(kind: &str) -> bool {
    matches!(kind, "minecraft:item" | "minecraft:tnt" | "minecraft:lightning_bolt") || kind.ends_with("fireball") || kind.ends_with("_arrow") || kind.ends_with("rocket")
}

/// The block that a block display shows, with its state, and where the middle of it is from where the
/// display stands, out of the display's data. (One that is turned by itself is taken for one that is not.)
pub fn display(data: &str) -> Option<(String, [f64; 3])> {
    // (With spaces or without.)
    let data = data.replace(' ', "");
    let after = |name: &str| data.split_once(name).map(|(_, rest)| rest);
    let quoted = |s: &str| s.split('"').nth(1).map(str::to_string);
    let shown = after("block_state:")?;
    let block = if let Some(of) = shown.strip_prefix('{') {
        let of = &of[..of.find("}}").or_else(|| of.find('}'))?];
        let id = quoted(of.split_once("id:")?.1)?;
        match of.split_once("properties:{") {
            Some((_, list)) => format!("{id}[{}]", list.replace(['"', '}'], "").replace(':', "=")),
            None => id,
        }
    } else {
        quoted(shown)?
    };
    let three = |name: &str| -> Option<[f64; 3]> {
        let list = after(name)?.split_once(']')?.0;
        let mut v = list.split(',').map(|n| n.trim().trim_end_matches(['f', 'd']).parse::<f64>().ok());
        Some([v.next()??, v.next()??, v.next()??])
    };
    let (moved, scale) = (three("translation:[").unwrap_or([0.0; 3]), three("scale:[").unwrap_or([1.0; 3]));
    Some((block, std::array::from_fn(|i| moved[i] + scale[i] / 2.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_display_says_its_block_and_where_it_is() {
        let ship = r#"{transformation: {left_rotation: [0.0f, 0.0f, 0.0f, 1.0f], translation: [-0.5f, -0.5f, -0.5f], scale: [1.0f, 1.0f, 1.0f]}, Pos: [3.5d, -60.0d, 3.5d], block_state: {id: "minecraft:furnace", properties: {facing: "east", lit: "true"}}, Fire: 0s}"#;
        assert_eq!(display(ship), Some(("minecraft:furnace[facing=east,lit=true]".into(), [0.0; 3])));
        assert_eq!(display(r#"{block_state: "minecraft:lantern", Fire: 0s}"#), Some(("minecraft:lantern".into(), [0.5; 3])));
        assert_eq!(display(r#"{block_state: {id: "minecraft:stone"}, Fire: 0s}"#).unwrap().0, "minecraft:stone");
        assert_eq!(display("{Fire: 0s}"), None);
    }

    #[test]
    fn flames_bodies_and_levels() {
        assert!(is_flame("minecraft:soul_torch") && is_flame("minecraft:red_candle") && !is_flame("minecraft:lantern") && !is_flame("minecraft:glowstone"));
        assert!(is_body("minecraft:zombie") && is_body("fathoms:moonjelly") && is_body("minecraft:armor_stand"));
        assert!(!is_body("minecraft:item") && !is_body("minecraft:oak_boat") && !is_body("minecraft:chest_minecart") && !is_body("minecraft:item_display"));
        assert_eq!((item("minecraft:lava_bucket"), item("minecraft:dirt"), mob("minecraft:blaze"), mob("minecraft:pig")), (Some(15), None, 12, 0));
        for (id, level) in ITEMS.iter().chain(MOBS) {
            assert!(id.contains(':') && (1..=15).contains(level), "{id}");
        }
    }
}
