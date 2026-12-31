//! What the plugin brings along: two items, the sailors, and the icons of the captain's screen.

use crate::{ID, advancements, folk};
use flint_plugin::prelude::*;

const ICONS: &[(&str, &[u8])] = &[("flag", include_bytes!("../assets/icons/flag.png")), ("pale", include_bytes!("../assets/icons/pale.png")), ("coin", include_bytes!("../assets/icons/coin.png"))];

pub fn content() -> Content {
    let mut c = Content::new()
        .item(CustomItem::new("ensign", "Tattered Ensign", include_bytes!("../assets/items/ensign.png")).rarity(Rarity::Uncommon).max_stack(16).description("§7Taken from a Pale Fleet captain.\n§7Turn in to any navy or merchant captain for a bounty."))
        .item(CustomItem::new("flare", "Signal Rocket", include_bytes!("../assets/items/flare.png")).rarity(Rarity::Uncommon).max_stack(16).description("§7Fire over open water to summon a navy escort."));
    for k in folk::KINDS {
        c = c.mob(k.mob());
    }
    feats::content(panels::content(c, ID, ICONS, &panels::looks::LOG), ID, "minecraft:block/dark_oak_planks", &advancements::all())
}
