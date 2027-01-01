//! The tiers and the upgrades, and what an item says about the pack it is.

use flint_plugin::ItemStack;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
pub enum Tier {
    Leather,
    Iron,
    Diamond,
    Netherite,
}

pub const TIERS: [Tier; 4] = [Tier::Leather, Tier::Iron, Tier::Diamond, Tier::Netherite];

impl Tier {
    pub fn id(self) -> &'static str {
        ["leather", "iron", "diamond", "netherite"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["Leather Backpack", "Iron Backpack", "Diamond Backpack", "Netherite Backpack"][self as usize]
    }

    pub fn item(self) -> String {
        format!("haversack:{}_backpack", self.id())
    }

    /// The pack's rows of nine slots.
    pub fn rows(self) -> u8 {
        self as u8 + 2
    }

    pub fn slots(self) -> u32 {
        self.rows() as u32 * 9
    }

    /// How many upgrades it holds.
    pub fn places(self) -> u32 {
        self as u32 + 1
    }

    pub fn of(item: &str) -> Option<Tier> {
        let name = item.strip_prefix("haversack:")?.strip_suffix("_backpack")?;
        TIERS.into_iter().find(|t| t.id() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    Magnet,
    Collector,
    Strap,
    LunchBox,
    Workbench,
}

pub const UPGRADES: [Upgrade; 5] = [Upgrade::Magnet, Upgrade::Collector, Upgrade::Strap, Upgrade::LunchBox, Upgrade::Workbench];

impl Upgrade {
    pub fn id(self) -> &'static str {
        ["magnet", "collector", "strap", "lunch_box", "workbench"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["Magnet", "Collector's Pouch", "Quick Strap", "Lunch Box", "Folding Workbench"][self as usize]
    }

    pub fn about(self) -> &'static str {
        [
            "Pulls dropped items toward you.",
            "Things you pick up go into the pack if it holds some of them already.",
            "Refills your hand from the pack when a stack or a tool is used up.",
            "Feeds you from the pack when you are hungry.",
            "Adds a crafting table to the pack.",
        ][self as usize]
    }

    pub fn item(self) -> String {
        format!("haversack:{}", self.id())
    }

    pub fn of(item: &str) -> Option<Upgrade> {
        let name = item.strip_prefix("haversack:")?;
        UPGRADES.into_iter().find(|u| u.id() == name)
    }
}

pub const DYES: [&str; 16] =
    ["white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black"];

/// The color that a dye gives the cloth.
pub fn color_of(item: &str) -> Option<&'static str> {
    let name = item.strip_prefix("minecraft:")?.strip_suffix("_dye")?;
    DYES.into_iter().find(|d| *d == name)
}

/// The number of the pack that an item is. A new one has none yet.
pub fn number(item: &ItemStack) -> Option<String> {
    Tier::of(&item.id)?;
    let says = item.component("custom_data.haversack")?;
    let n = says.trim_matches(['"', '\'']).to_string();
    is_number(&n).then_some(n)
}

pub fn is_number(n: &str) -> bool {
    n.len() == 16 && n.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// A number that no pack has.
pub fn new_number() -> String {
    use std::hash::{BuildHasher, Hasher};
    // (Each of these is made with new random keys.)
    format!("{:016x}", std::hash::RandomState::new().build_hasher().finish())
}

/// The components of an item with a pack's number in them, next to all that is there.
pub fn with_number(components: Option<&str>, n: &str) -> String {
    let own = format!("haversack:\"{n}\"");
    let Some(c) = components.map(str::trim).filter(|c| c.len() > 2) else { return format!("{{\"minecraft:custom_data\":{{{own}}}}}") };
    for key in ["\"minecraft:custom_data\":{", "minecraft:custom_data:{", "custom_data:{"] {
        if let Some(at) = c.find(key) {
            let (before, after) = c.split_at(at + key.len());
            let comma = if after.trim_start().starts_with('}') { "" } else { "," };
            return format!("{before}{own}{comma}{after}");
        }
    }
    format!("{{\"minecraft:custom_data\":{{{own}}},{}", &c[1..])
}

/// Whether an item is a pack, or has one in it: a shulker box, a bundle.
pub fn holds_pack(item: &ItemStack) -> bool {
    Tier::of(&item.id).is_some() || item.components.as_ref().is_some_and(|c| c.contains("haversack") && c.contains("_backpack"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_goes_beside_what_is_there() {
        let n = "0123456789abcdef";
        assert_eq!(with_number(None, n), "{\"minecraft:custom_data\":{haversack:\"0123456789abcdef\"}}");
        assert_eq!(with_number(Some("{}"), n), with_number(None, n));
        assert_eq!(with_number(Some("{\"minecraft:custom_data\":{}}"), n), with_number(None, n));
        assert_eq!(with_number(Some("{\"minecraft:custom_data\":{a:1}}"), n), "{\"minecraft:custom_data\":{haversack:\"0123456789abcdef\",a:1}}");
        assert_eq!(
            with_number(Some("{\"minecraft:rarity\":\"epic\"}"), n),
            "{\"minecraft:custom_data\":{haversack:\"0123456789abcdef\"},\"minecraft:rarity\":\"epic\"}"
        );
    }

    #[test]
    fn packs_are_known_also_inside_of_others() {
        assert!(TIERS.iter().all(|t| Tier::of(&t.item()) == Some(*t)));
        assert!(UPGRADES.iter().all(|u| Upgrade::of(&u.item()) == Some(*u)));
        let mut shulker = ItemStack::new("minecraft:shulker_box", 1);
        assert!(!holds_pack(&shulker));
        shulker.components = Some("{\"minecraft:container\":[{slot:0,item:{id:\"haversack:magnet\",count:1}}]}".into());
        assert!(!holds_pack(&shulker));
        shulker.components = Some("{\"minecraft:container\":[{slot:0,item:{id:\"haversack:iron_backpack\",count:1}}]}".into());
        assert!(holds_pack(&shulker));
        assert!(is_number(&new_number()) && new_number() != new_number());
        assert_eq!((color_of("minecraft:light_blue_dye"), color_of("minecraft:bone_meal")), (Some("light_blue"), None));
    }
}
