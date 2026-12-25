//! Writing an item down as the data of a display wants it.

use flint_plugin::ItemStack;

/// Whether `key` (without `minecraft:`) is among the components of an item.
fn has(stack: &ItemStack, key: &str) -> bool {
    stack.components.as_deref().is_some_and(|c| c.contains(&format!("minecraft:{key}\"")))
}

/// An item as SNBT, with all that decides how it looks. (Its name and its wear do not show.)
pub fn snbt(stack: &ItemStack) -> String {
    // (`components` is a compound: what it says goes in between our own.)
    let own = stack.components.as_deref().map(str::trim).and_then(|c| c.strip_prefix('{')?.strip_suffix('}')).unwrap_or("").trim();
    let glint = if stack.enchantments.is_empty() || has(stack, "enchantment_glint_override") { "" } else { "\"minecraft:enchantment_glint_override\":1b" };
    let all: Vec<&str> = [own, glint].into_iter().filter(|s| !s.is_empty()).collect();
    if all.is_empty() {
        return format!("{{id:\"{}\",count:1}}", stack.id);
    }
    format!("{{id:\"{}\",count:1,components:{{{}}}}}", stack.id, all.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_are_kept_and_nothing_else() {
        assert_eq!(snbt(&ItemStack::new("minecraft:coal", 12).named("x")), r#"{id:"minecraft:coal",count:1}"#);
        let potion = ItemStack::new("minecraft:potion", 1).components(r#"{"minecraft:potion_contents":{potion:"minecraft:swiftness"}}"#);
        assert_eq!(snbt(&potion), r#"{id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:swiftness"}}}"#);
        let sword = ItemStack::new("minecraft:iron_sword", 1).enchant("minecraft:sharpness", 2);
        assert_eq!(snbt(&sword), r#"{id:"minecraft:iron_sword",count:1,components:{"minecraft:enchantment_glint_override":1b}}"#);
        assert_eq!(snbt(&ItemStack::new("minecraft:stone", 1).components("{}")), r#"{id:"minecraft:stone",count:1}"#);
    }
}
