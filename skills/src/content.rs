//! What the plugin adds to the game: the tonics of Alchemy.

use crate::brewing::TONICS;
use flint_plugin::prelude::*;

pub fn content() -> Content {
    let c = crate::screens::content(Content::new());
    let mut c = feats::content(c, "skills", "minecraft:block/smooth_stone", &crate::advancements::all());
    for t in TONICS {
        c = c
            .item(
                CustomItem::new(t.id, t.name, t.picture)
                    .max_stack(1)
                    .food(FoodSpec::new(0, 0.0).always_edible().drink().effect(Effect::new(t.effect, t.seconds, t.amplifier), 1.0)),
            )
            .recipe(CustomRecipe::brewing(t.id, "minecraft:potion", Some("minecraft:awkward"), t.reagent).makes(&format!("skills:{}", t.id), 1));
    }
    c
}
