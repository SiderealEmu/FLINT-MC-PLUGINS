//! Events and commands.

use crate::arms::{self, BOWS, FAMOUS, KINDS, arm, bow};
use crate::config::Config;
use crate::fight::Fight;
use crate::rng::Rng;
use crate::{ID, loot};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log};
use std::collections::HashMap;

pub const ADMIN: &str = "armsmaster.admin";

pub struct Armsmaster {
    fight: Fight,
    beat: u64,
    /// Open pages of the armoury: the menu, and the kind it shows (none: all of them).
    menus: HashMap<u32, Option<usize>>,
}

/// Blocks that do something of their own when they are used.
fn has_a_use(block: &str) -> bool {
    let id = block.split('[').next().unwrap_or(block);
    let id = id.strip_prefix("minecraft:").unwrap_or(id);
    !block.starts_with("minecraft:")
        || ["chest", "barrel", "door", "gate", "button", "lever", "table", "furnace", "smoker", "anvil", "bed", "shulker_box", "hopper", "dispenser", "dropper", "crafter", "stand", "lectern", "grindstone", "loom", "stonecutter", "beacon", "anchor", "bell", "cauldron", "pot", "jukebox", "shelf", "sign", "lodestone", "campfire", "note_block", "composter", "vault", "comparator", "repeater"]
            .iter()
            .any(|w| id.ends_with(w))
}

fn has_arrow(p: &Player) -> bool {
    server::inventory(p.id).iter().flatten().any(|s| matches!(s.id.as_str(), "minecraft:arrow" | "minecraft:spectral_arrow" | "minecraft:tipped_arrow"))
}

/// The kinds on the first page of the armoury, blades before bows.
fn kinds() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    KINDS.iter().map(|k| (k.id, k.name, k.about)).chain(BOWS.iter().map(|b| (b.id, b.name, b.about)))
}

/// What there is of a kind: the plain ones, then the famous ones.
fn of_kind(id: &str) -> Vec<String> {
    let plain = if KINDS.iter().any(|k| k.id == id) { arms::TIERS.iter().map(|t| format!("{}_{id}", t.id)).collect() } else { vec![id.to_string()] };
    plain.into_iter().chain(FAMOUS.iter().filter(|f| f.kind == id).map(|f| f.id.to_string())).collect()
}

/// Where a kind lies on the first page: the blades in two rows, the bows in the third.
fn place(i: usize) -> u32 {
    if i < KINDS.len() { i as u32 } else { 20 + (i - KINDS.len()) as u32 * 2 }
}

impl Plugin for Armsmaster {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Armsmaster".into(), ..info }
    }

    fn content() -> Content {
        let rolls = ["roll", "roll_left", "roll_right", "roll_back"].map(|r| (r, PlainMove::Spin));
        let c = feats::content(Content::new(), "armsmaster", "minecraft:block/dark_oak_planks", &crate::advancements::all());
        let mut c = panels::content(c, "armsmaster", &[]).player_animations(include_str!("../assets/moves.animation.json"), &[]).player_animations(include_str!("../assets/body.animation.json"), &rolls);
        for i in arms::items() {
            c = c.item(i);
        }
        for r in arms::recipes() {
            c = c.recipe(r);
        }
        let often = Config::load().map_or(1.0, |c| c.loot.chests);
        for l in loot::chests(often) {
            c = c.loot(l);
        }
        c
    }

    fn enable() -> Result<Armsmaster, String> {
        let config = Config::load()?;
        permission::declare(ADMIN, "Take any weapon from the armoury, change the plugin's settings", 2)?;
        Command::new("armsmaster").description("The armoury: every kind of weapon and how it fights").usage("/armsmaster [give <weapon> [player] | reload]").alias("arms").register()?;
        // Everybody else's clicks and blows on blocks are none of its business, and hearing of them costs more than its own.
        for event in ["on_interact", "on_block_hit", "on_item_release"] {
            server::hear_with(event, &["armsmaster:*"])?;
        }
        server::schedule(1, 1);
        let rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        Ok(Armsmaster { fight: Fight::new(config, rng), beat: 0, menus: HashMap::new() })
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.fight.gone(player.id);
        Outcome::Allow
    }

    fn on_death(&mut self, player: Player, _message: String) -> Outcome {
        self.fight.gone(player.id);
        let _ = server::stop_animation(player.id);
        Outcome::Allow
    }

    // ---------- fighting ----------

    fn on_blow(&mut self, player: Player, swing: Blow) -> Outcome {
        if player.game_mode != GameMode::Spectator
            && let Some(a) = player.held_item.as_ref().and_then(|i| arm(&i.id))
        {
            self.fight.swing(&player, a, &swing);
        }
        Outcome::Allow
    }

    fn on_block_hit(&mut self, player: Player, _pos: BlockPos, _block: String, _face: Direction) -> Outcome {
        if matches!(player.game_mode, GameMode::Survival | GameMode::Adventure)
            && let Some(a) = player.held_item.as_ref().and_then(|i| arm(&i.id))
        {
            self.fight.grazes(&player, a);
        }
        Outcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        self.fight.hits(&entity, amount, &cause, attacker)
    }

    fn on_damage(&mut self, player: Player, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        self.fight.hurt(&player, amount, &cause, attacker)
    }

    fn on_toggle_sneak(&mut self, player: Player, sneaking: bool) -> Outcome {
        if sneaking {
            self.fight.sneaks(&player);
        }
        Outcome::Allow
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        let Some(p) = killer.and_then(server::get_player) else { return Outcome::Allow };
        self.fight.fallen(&entity, &p);
        if let Some(w) = loot::left_by(&entity.kind, entity.name.as_deref(), self.fight.rules.loot.bosses, &mut self.fight.rng) {
            match server::drop_item(&arms::stack(&w), entity.location.offset(0.0, 0.5, 0.0)) {
                Ok(_) => server::play_sound("minecraft:block.amethyst_block.resonate", entity.location, 1.0, 0.8, None),
                Err(e) => log(LogLevel::Warn, &format!("{w} cannot be dropped: {e}")),
            }
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(item) = item.filter(|i| i.id.starts_with(ID)) else { return Outcome::Allow };
        if player.game_mode == GameMode::Spectator {
            return Outcome::Allow;
        }
        if bow(&item.id).is_some() {
            let empty = player.game_mode != GameMode::Creative && !has_arrow(&player);
            let used = block.map(server::get_block).as_deref().is_some_and(has_a_use);
            return if empty && !used { Outcome::Cancel } else { Outcome::Allow };
        }
        let Some(a) = arm(&item.id).filter(|_| hand == Hand::MainHand && self.fight.rules.blows.specials) else { return Outcome::Allow };
        if block.map(server::get_block).as_deref().is_some_and(has_a_use) || server::item_cooldown(player.id, &item.id) > 0 {
            return Outcome::Allow;
        }
        // With a shield in the other hand the button is the shield's, unless they sneak.
        let shield = server::inventory(player.id).get(40).cloned().flatten().is_some_and(|i| i.id.contains("shield"));
        if shield && !player.sneaking {
            return Outcome::Allow;
        }
        let rest = self.fight.special(&player, a);
        let _ = server::set_item_cooldown(player.id, &item.id, rest);
        if rest > 5 {
            let _ = server::wear_item(player.id, hand, 2);
        }
        Outcome::Cancel
    }

    fn on_item_release(&mut self, player: Player, item: ItemStack, hand: Hand, ticks: u32, _finished: bool) -> Outcome {
        if let Some(b) = bow(&item.id) {
            self.fight.loose(&player, b, &item, hand, ticks);
        }
        Outcome::Allow
    }

    fn on_projectile_hit(&mut self, projectile: Entity, shooter: Option<i32>, hit: ProjectileHit) -> Outcome {
        if projectile.kind == "minecraft:arrow"
            && let Some(name) = projectile.data("arm")
        {
            let whom = if let ProjectileHit::Entity(e) = &hit { Some(e) } else { None };
            self.fight.landed(&projectile, &name, shooter, whom);
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.fight.tick();
        self.beat += 1;
        if self.beat.is_multiple_of(5) {
            let players = server::online_players();
            self.fight.carry(&players);
            if self.beat.is_multiple_of(40) {
                players.iter().for_each(tell);
            }
        }
        Outcome::Allow
    }

    // ---------- the armoury ----------

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        let Some(shown) = self.menus.get(&menu).copied() else { return Outcome::Allow };
        match shown {
            None => {
                if let Some(i) = (0..kinds().count()).find(|i| place(*i) == slot) {
                    self.menus.remove(&menu);
                    self.page(&player, i);
                }
            }
            Some(_) if slot == 0 => {
                self.menus.remove(&menu);
                self.armoury(&player);
            }
            Some(kind) => {
                let Some((id, ..)) = kinds().nth(kind) else { return Outcome::Cancel };
                if let Some(name) = slot.checked_sub(2).and_then(|i| of_kind(id).into_iter().nth(i as usize))
                    && player.has_permission(ADMIN)
                {
                    let _ = player.give_stack(&arms::stack(&name));
                }
            }
        }
        Outcome::Cancel
    }

    fn on_menu_close(&mut self, _player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        self.menus.remove(&menu);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if args.is_empty() {
            match sender.player() {
                Some(p) => self.armoury(p),
                None => server::reply("Only players can look into the armoury."),
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou may only look into the armoury: /armsmaster");
            return Outcome::Allow;
        }
        match args[..] {
            ["give", name] | ["give", name, _] => {
                let whom = match args.get(2) {
                    Some(n) => server::online_players().into_iter().find(|p| p.name.eq_ignore_ascii_case(n)),
                    None => sender.player().cloned(),
                };
                if !arms::names().iter().any(|n| n == name) {
                    server::reply("§cThere is no such weapon. Tab lists them.");
                } else if let Some(p) = whom {
                    match p.give_stack(&arms::stack(name)) {
                        Ok(()) => server::reply(&format!("{} has it now.", p.name)),
                        Err(e) => server::reply(&format!("§c{e}")),
                    }
                } else {
                    server::reply("§cNobody of that name is here.");
                }
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.fight.rules = c;
                    server::reply("Read config.toml again. What chests hold counts from the next start.");
                }
                Err(e) => server::reply(&format!("§cNothing changed: {e}")),
            },
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            return Some(Vec::new());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (all, last) = match args[..] {
            [last] => (vec!["give".to_string(), "reload".to_string()], last),
            ["give", last] => (arms::names(), last),
            ["give", _, last] => (server::online_players().into_iter().map(|p| p.name).collect(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).collect())
    }
}

/// Arms from a chest or a crafting table do not say yet what they do. And whoever has some has
/// earned something.
fn tell(p: &Player) {
    if server::item_in_use(p.id).is_some() {
        return;
    }
    for (slot, item) in server::inventory(p.id).into_iter().enumerate().take(36) {
        let Some(item) = item.filter(|i| i.id.starts_with(ID)) else { continue };
        crate::advancements::holds(p, &item.id);
        if !item.lore.is_empty() {
            continue;
        }
        let lore = arms::lore(&item.id);
        if !lore.is_empty() {
            let _ = server::set_slot(p.id, slot as u8, Some(&ItemStack { lore, ..item }));
        }
    }
}

impl Armsmaster {
    fn armoury(&mut self, p: &Player) {
        let mut menu = ItemMenu::new("The armoury", 3);
        for (i, (id, name, about)) in kinds().enumerate() {
            let icon = if i < KINDS.len() { format!("{ID}:diamond_{id}") } else { format!("{ID}:{id}") };
            menu = menu.item(place(i), ItemStack::new(&icon, 1).named(&format!("§6{name}")).lore(&format!("§7{about}")));
        }
        self.open(p, &menu, None);
    }

    fn page(&mut self, p: &Player, kind: usize) {
        let Some((id, name, _)) = kinds().nth(kind) else { return };
        let all = p.has_permission(ADMIN);
        let mut menu = ItemMenu::new(name, 1).item(0, ItemStack::new("minecraft:arrow", 1).named("§eBack"));
        for (i, n) in of_kind(id).iter().enumerate() {
            let shown = if arms::famous(n).is_some() && !all {
                // Those are for finding.
                ItemStack::new("minecraft:paper", 1).named("§6§k???????").lore("§7A famous one. Somebody hid it well.")
            } else {
                arms::stack(n)
            };
            menu = menu.item(2 + i as u32, shown);
        }
        self.open(p, &menu, Some(kind));
    }

    fn open(&mut self, p: &Player, menu: &ItemMenu, shows: Option<usize>) {
        match panels::show_menu(p, menu) {
            Ok(id) => drop(self.menus.insert(id, shows)),
            Err(e) => log(LogLevel::Warn, &format!("the armoury cannot open: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_armoury_has_a_place_for_every_kind() {
        let n = kinds().count();
        let places: HashSet<u32> = (0..n).map(place).collect();
        assert_eq!(places.len(), n);
        assert!(places.iter().all(|p| *p < 27));
        let shown: usize = kinds().map(|k| of_kind(k.0).len()).sum();
        assert_eq!(shown, arms::names().len());
        assert!(kinds().all(|k| of_kind(k.0).len() <= 7));
    }

    #[test]
    fn chests_open_and_stones_do_not() {
        assert!(has_a_use("minecraft:chest[facing=north]") && has_a_use("waystones:waystone"));
        assert!(!has_a_use("minecraft:stone") && !has_a_use("minecraft:grass_block[snowy=false]"));
    }
}
