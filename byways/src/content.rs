//! What the encounters need in the packs: how people look, and robbers.

use flint_plugin::prelude::*;
use serde_json::json;

macro_rules! skins {
    ($($name:literal)*) => { [$(($name, include_bytes!(concat!("../assets/skins/", $name, ".png")) as &[u8])),*] };
}

/// Drawn by `tools/byways/gen.py`.
pub const SKINS: &[(&str, &[u8])] = &skins![
    "pell" "ada" "bram" "sorrel" "dot" "pim" "pims_mother" "guard" "joss" "linnea" "glazier_a" "glazier_b" "fenwick" "harl" "garl"
    "farmhand" "quill" "tam" "ysolde" "ambrose"
    "otto" "magpie" "robber_a" "robber_b" "odo" "giant" "wick"
    "elsbeth" "tolliver" "hood_a" "hood_b" "hood_c" "bearer"
    "scarecrow" "swan_a" "swan_b" "beeman"
    "merrin" "hester" "bart" "cuthbert" "knocker" "renske"
    "customer_a" "customer_b" "customer_c" "magpie_farm" "joss_baker"
    "crail" "sailor_a" "sailor_b" "sailor_c" "ina" "ilvane" "barnaby" "listener" "percy" "crier" "fortune" "philippa"
    "tilda" "oren" "harrow" "nameless" "nemony" "loft" "edwin"
    "marrow" "bettina" "nell" "otis" "wren" "rolf" "ebbo" "duckworth" "pomeroy" "fern" "posy" "plimm" "lamp_a" "lamp_b" "dorian" "signe"
    "barnabas" "ignaz" "ignaz_sooty" "albrecht" "ulf" "gus" "cleat"
];

/// Somebody who fights. Made like a zombie, which is the game's plainest fighter, and nothing like it to look at.
fn robber() -> CustomMob {
    let skin = SKINS.iter().find(|s| s.0 == "robber_a").map_or(&[] as &[u8], |s| s.1);
    CustomMob::new("robber", "Robber", "minecraft:zombie")
        .person(skin)
        .health(20.0)
        .speed(0.27)
        .damage(3.0)
        .attribute("minecraft:spawn_reinforcements", 0.0)
        .sounds("minecraft:entity.villager.ambient", "minecraft:entity.player.hurt", "minecraft:entity.villager.death")
        .drops_nothing()
        .burns_in_daylight(false)
        .experience(8)
        .data("{IsBaby:0b,CanPickUpLoot:0b,CanBreakDoors:0b,equipment:{mainhand:{id:\"minecraft:stone_sword\",count:1}},drop_chances:{mainhand:0.0f}}")
}

/// The places encounters of their own belong to, and the structures each is made of. Those of
/// other plugins need not be there. Whoever is in one gets the hidden advancement `at/<place>`:
/// that is how the game tells.
pub const SITES: &[(&str, &[&str])] = &[
    ("ghost_ship", &["landmarks:ghost_galleon", "landmarks:frozen_ship"]),
    ("graves", &["landmarks:graveyard", "landmarks:ruined_abbey"]),
    ("inn", &["landmarks:crossroads_inn", "landmarks:caravan_rest", "landmarks:travellers_camp"]),
    ("fair", &["landmarks:fairground", "landmarks:grand_colosseum"]),
    ("maze", &["landmarks:hedge_maze"]),
    ("village", &["#minecraft:village"]),
    ("raft", &["fathoms:drifters_raft", "fathoms:sea_market", "landmarks:stilt_village", "landmarks:fishers_dock", "landmarks:lighthouse"]),
    ("drowned", &["#minecraft:ocean_ruin", "fathoms:sunken_city", "fathoms:drowned_village", "landmarks:sunken_cathedral", "landmarks:coral_court"]),
    ("ember", &["emberdeep:lost_caravan", "emberdeep:lanternhold", "emberdeep:gold_camp", "emberdeep:ember_foundry"]),
    ("volcano", &["caldera:volcano", "caldera:lesser_volcano", "caldera:volcano_island"]),
    ("end", &["lastlight:observatory", "lastlight:star_shrine", "lastlight:wayfarers_rest", "lastlight:gloam_lodge"]),
];

/// What Linnea puts on her maps.
const WORTH_A_WALK: &[&str] = &[
    "minecraft:desert_pyramid", "minecraft:jungle_pyramid", "landmarks:sitting_colossus", "landmarks:clock_tower", "landmarks:fairground", "landmarks:hedge_maze", "landmarks:lighthouse", "landmarks:elder_tree", "landmarks:windmill",
    "landmarks:giants_sword", "landmarks:star_observatory", "landmarks:jade_pagoda", "landmarks:crossroads_inn", "landmarks:stone_circle", "landmarks:stone_head", "landmarks:old_castle", "landmarks:mage_tower", "landmarks:workshop",
];

fn sites(content: Content) -> Content {
    let some = json!({"values": WORTH_A_WALK.iter().map(|s| json!({"id": s, "required": false})).collect::<Vec<_>>()});
    let content = content.world_file(&format!("{}/tags/worldgen/structure/worth_a_walk.json", crate::ID), some.to_string());
    SITES.iter().fold(content, |c, (site, of)| {
        let tag = json!({"values": of.iter().map(|s| json!({"id": s, "required": false})).collect::<Vec<_>>()});
        let at = json!({"criteria": {"at": {"trigger": "minecraft:location", "conditions": {"player": {"type": "minecraft:entity_properties", "entity": "this", "predicate": {"minecraft:location": {"structures": format!("#{}:{site}", crate::ID)}}}}}}});
        c.world_file(&format!("{}/tags/worldgen/structure/{site}.json", crate::ID), tag.to_string()).world_file(&format!("{}/advancement/at/{site}.json", crate::ID), at.to_string())
    })
}

pub fn content(content: Content) -> Content {
    sites(SKINS.iter().fold(content, |c, (name, png)| c.skin(name, *png, false)).mob(robber()))
}
