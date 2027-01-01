//! Events, screens and commands.

use crate::config::Config;
use crate::inside::{self, DYE, FITTED, Meals, Pack, Stacks, back, kit, served};
use crate::order::Order;
use crate::packs::{self, DYES, TIERS, Tier, UPGRADES, Upgrade, holds_pack, is_number};
use crate::{ID, advancements, things};
use flint_plugin::prelude::*;
use flint_plugin::{permission, storage, warn};
use std::collections::HashMap;

pub const ADMIN: &str = "haversack.admin";
const LOOK_TEST: &str = include_str!("../testbench/haversack.toml");
/// How many slots a player has to carry things in, before what they wear.
const CARRIED: usize = 36;
const CHEST: usize = 38;
/// Two sneaks within so many ticks are one sign.
const TWICE: u64 = 9;
/// How long after something was used up its slot counts as used up, and after a pickup what is new as picked up.
const JUST_NOW: u64 = 4;
/// What a player may pick up at their feet, for the collector.
const AT_HAND: f64 = 1.8;
/// The pickup delay of an item that nobody can ever pick up.
const NEVER: i32 = 32767;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Things,
    Kit,
}

/// What a player looks at.
struct Open {
    menu: u32,
    page: Page,
    /// It is on their back; else they carry it.
    worn: bool,
    pack: Pack,
}

pub struct Haversack {
    rules: Config,
    beat: u64,
    order: Option<Order>,
    meals: Meals,
    stacks: Stacks,
    /// The pack on each player's back.
    worn: HashMap<i32, Pack>,
    open: HashMap<i32, Open>,
    /// When and where each of them last sneaked.
    sneaked: HashMap<i32, (u64, Location)>,
    /// When something was last used up.
    used: HashMap<i32, u64>,
    /// What they just picked up, and how many.
    picked: HashMap<i32, (u64, Vec<(String, u32)>)>,
    /// Dropped items that nobody may pick up, or that anybody may, by their number.
    loose: HashMap<i32, bool>,
}

/// How many ticks until a dropped item may be picked up, from its data.
fn pickup_delay(data: &str) -> Option<i32> {
    let d = data.split("PickupDelay").nth(1)?.trim_start_matches(['"', ':', ' ']);
    d.split(|c: char| !c.is_ascii_digit() && c != '-').next()?.parse().ok()
}

/// Puts an item where there is room, or at their feet.
fn hand(p: &Player, item: &ItemStack) {
    if let Err(e) = p.give_stack(item).or_else(|_| server::drop_item(item, p.location).map(drop)) {
        warn!("{} cannot be given {}: {e}", p.name, item.id);
    }
}

fn button(item: &str, name: &str, about: &[&str]) -> ItemStack {
    let mut i = ItemStack::new(item, 1);
    i.name = Some(format!("§f{name}"));
    i.lore = about.iter().map(|l| format!("§7{l}")).collect();
    i
}

/// Notes whose a pack is, for an operator who has to bring one back.
fn note(p: &Player, pack: &Pack) {
    let now = format!("{} {} {}", p.uuid, p.name, pack.tier.id());
    let key = format!("pack.{}", pack.number);
    if storage::get(&key).as_deref() != Some(&now) {
        let _ = storage::set(&key, &now);
    }
}

/// The item with its number, and how full it is written on it.
fn labelled(mut item: ItemStack, number: &str) -> ItemStack {
    if packs::number(&item).is_none() {
        item.components = Some(packs::with_number(item.components.as_deref(), number));
    }
    let Some(tier) = Tier::of(&item.id) else { return item };
    let full = inside::slots(&inside::things(number), tier.slots()).iter().flatten().count();
    item.lore = vec![format!("§7{full} of {} slots used", tier.slots())];
    item
}

/// A pack that is made from a pack is the same one: its number, its name. Whether it was so.
fn stays_itself(used: &[ItemStack], made: &mut ItemStack) -> bool {
    if Tier::of(&made.id).is_none() {
        return false;
    }
    let Some(was) = used.iter().find(|i| Tier::of(&i.id).is_some()) else { return false };
    if let Some(name) = &was.name {
        made.name = Some(name.clone());
    }
    if let Some(n) = packs::number(was) {
        *made = labelled(made.clone(), &n);
    }
    true
}

impl Haversack {
    // ---------- on the back ----------

    /// Reads what is on a player's back, and shows it there.
    fn look_over(&mut self, p: &Player) {
        let item = stash::items(&back(&p.uuid)).unwrap_or_default().into_iter().find(|i| i.slot == 0).map(|i| i.item);
        match item.and_then(Pack::read) {
            Some(pack) => drop(self.worn.insert(p.id, pack)),
            None => drop(self.worn.remove(&p.id)),
        }
        let chest = server::inventory(p.id).into_iter().nth(CHEST).flatten();
        self.show(p, chest.as_ref());
    }

    /// The models on their back. (An elytra lies where the pack would: then only the elytra is seen.)
    fn show(&self, p: &Player, chest: Option<&ItemStack>) {
        let winged = chest.is_some_and(|c| c.id.contains("elytra") || c.id.contains("wings"));
        let Some(pack) = self.worn.get(&p.id).filter(|_| !winged) else {
            ["cloth", "frame", "straps"].iter().for_each(|m| p.take_off_model(m));
            return;
        };
        let cloth = format!("cloth_{}", pack.color.unwrap_or("plain"));
        for (name, model) in [("cloth", cloth), ("frame", format!("frame_{}", pack.tier.id())), ("straps", format!("straps_{}", pack.tier.id()))] {
            if let Err(e) = p.wear_model(name, &WornModel::new(&model)) {
                warn!("the backpack of {} is not seen: {e}", p.name);
            }
        }
    }

    /// The pack in one of their slots, which gets its number now if it had none.
    fn carried(&self, p: &Player, slot: usize) -> Option<Pack> {
        let item = server::inventory(p.id).into_iter().nth(slot).flatten()?;
        Tier::of(&item.id)?;
        if packs::number(&item).is_some() {
            return Pack::read(item);
        }
        let item = labelled(item, &packs::new_number());
        server::set_slot(p.id, slot as u8, Some(&item)).inspect_err(|e| warn!("a backpack of {} gets no number: {e}", p.name)).ok()?;
        Pack::read(item)
    }

    /// From one of their slots onto their back.
    fn put_on(&mut self, p: &Player, slot: usize) -> Result<(), String> {
        if self.worn.contains_key(&p.id) {
            return Err("You already wear a backpack".into());
        }
        let pack = self.carried(p, slot).ok_or("That is no backpack")?;
        let place = back(&p.uuid);
        stash::set(&place, 0, Some(&pack.item))?;
        if let Err(e) = server::set_slot(p.id, slot as u8, None) {
            stash::set(&place, 0, None)?;
            return Err(e.to_string());
        }
        note(p, &pack);
        p.play_sound("minecraft:item.armor.equip_leather");
        advancements::give(p, "wear");
        if pack.tier != Tier::Leather {
            advancements::give(p, pack.tier.id());
        }
        self.look_over(p);
        Ok(())
    }

    /// From their back into a free slot.
    fn take_off(&mut self, p: &Player) -> Result<(), String> {
        let pack = self.worn.get(&p.id).ok_or("You wear no backpack")?;
        let free = server::inventory(p.id).iter().take(CARRIED).position(Option::is_none).ok_or("Your inventory is full")?;
        let item = labelled(pack.item.clone(), &pack.number);
        server::set_slot(p.id, free as u8, Some(&item))?;
        if let Err(e) = stash::set(&back(&p.uuid), 0, None) {
            server::set_slot(p.id, free as u8, None)?;
            return Err(e.to_string());
        }
        p.play_sound("minecraft:item.armor.equip_leather");
        self.look_over(p);
        Ok(())
    }

    // ---------- the screens ----------

    fn open(&mut self, p: &Player, pack: Pack, worn: bool, page: Page) {
        let title = pack.item.name.clone().unwrap_or_else(|| pack.tier.name().into());
        let menu = match page {
            Page::Things => {
                let (rows, n) = (pack.tier.rows(), pack.tier.slots());
                let put = if worn {
                    button("minecraft:leather_chestplate", "Take off", &["Puts the backpack into your inventory"])
                } else {
                    button("minecraft:leather_chestplate", "Put on", &["Wear this backpack on your back"])
                };
                let mut m = ItemMenu::new(&title, rows + 1)
                    .open(0..n)
                    .stash(&inside::things(&pack.number))
                    .item(n, button("minecraft:hopper", "Sort", &["Sorts what is in the backpack"]))
                    .item(n + 2, button("haversack:collector", "Upgrades and color", &[&format!("{} of {} upgrades", pack.fitted.len(), pack.tier.places())]));
                if pack.has(Upgrade::Workbench) && self.rules.upgrades.workbench {
                    m = m.item(n + 6, button("minecraft:crafting_table", "Crafting table", &["Opens the folding workbench"]));
                }
                m.item(n + 8, put)
            }
            Page::Kit => {
                let (ids, places) = (UPGRADES.map(Upgrade::item), pack.tier.places());
                let dyes = DYES.map(|d| format!("minecraft:{d}_dye"));
                let shut = (FITTED + places..FITTED + 4).map(|s| (s, button("minecraft:gray_stained_glass_pane", "Locked", &["A better backpack has room for more"])));
                let mut m = ItemMenu::new("Upgrades", 3)
                    .open_for(FITTED..FITTED + places, &ids.each_ref().map(String::as_str), 1)
                    .open_for([DYE], &dyes.each_ref().map(String::as_str), 1)
                    .stash(&kit(&pack.number))
                    .item(1, button("minecraft:book", "Upgrades", &UPGRADES.map(|u| format!("{}: {}", u.name(), u.about())).each_ref().map(String::as_str)))
                    .item(7, button("minecraft:painting", "Color", &["A dye placed below colors the backpack.", "You get it back when you take it out."]))
                    .item(18, button("minecraft:arrow", "Back", &[]));
                // (What is left of the screen takes nothing.)
                let used = |s: u32| [1, 7, 18, DYE].contains(&s) || (FITTED..FITTED + 4).contains(&s);
                for slot in (0..27).filter(|s| !used(*s)) {
                    m = m.item(slot, button("minecraft:black_stained_glass_pane", " ", &[]));
                }
                for (slot, pane) in shut {
                    m = m.item(slot, pane);
                }
                m
            }
        };
        match panels::show_menu(p, &menu) {
            Ok(menu) => {
                note(p, &pack);
                self.open.insert(p.id, Open { menu, page, worn, pack });
            }
            Err(e) => {
                warn!("the backpack of {} cannot open: {e}", p.name);
                p.send_action_bar("§cThe backpack cannot open");
            }
        }
    }

    fn open_worn(&mut self, p: &Player) {
        match self.worn.get(&p.id).cloned() {
            Some(pack) => {
                p.play_sound("minecraft:item.bundle.insert");
                self.open(p, pack, true, Page::Things);
            }
            None => p.send_action_bar("§7You wear no backpack. Hold one and use it to put it on."),
        }
    }

    /// Packs do not go into packs, nor does what has one in it: whoever put it there has it back.
    fn no_packs(&self, p: &Player, pack: &Pack) {
        let place = inside::things(&pack.number);
        let mut any = false;
        for (slot, item) in pack.slots().into_iter().enumerate() {
            let Some(item) = item.filter(holds_pack) else { continue };
            match stash::set(&place, slot as u32, None) {
                Ok(()) => hand(p, &item),
                Err(e) => warn!("a pack stays in pack {}: {e}", pack.number),
            }
            any = true;
        }
        if any {
            p.send_action_bar("§cA backpack does not fit into a backpack");
            p.play_sound("minecraft:item.bundle.insert_fail");
        }
    }

    /// What they look at changed.
    fn changed(&mut self, p: &Player, page: Page, pack: &Pack, worn: bool) {
        if page == Page::Things {
            self.no_packs(p, pack);
            if pack.slots().iter().all(Option::is_some) {
                advancements::give(p, "full");
            }
            return;
        }
        let mut now = pack.clone();
        now.look_at_kit();
        now.fitted.iter().filter(|u| !pack.has(**u)).for_each(|u| advancements::fitted(p, *u));
        if now.color.is_some() && now.color != pack.color {
            advancements::give(p, "color");
        }
        if let Some(o) = self.open.get_mut(&p.id) {
            o.pack = now;
        }
        if worn {
            self.look_over(p);
        }
    }

    fn sort(&mut self, p: &Player, pack: &Pack) {
        let was = pack.slots();
        let now = self.order.get_or_insert_with(|| Order::new(server::items())).sorted(&was);
        let place = inside::things(&pack.number);
        for (slot, item) in now.iter().enumerate().filter(|(n, i)| was[*n] != **i) {
            if let Err(e) = stash::set(&place, slot as u32, item.as_ref()) {
                // All as it was.
                warn!("pack {} is not sorted: {e}", pack.number);
                was.iter().enumerate().for_each(|(n, i)| drop(stash::set(&place, n as u32, i.as_ref())));
                return;
            }
        }
        p.play_sound("minecraft:item.bundle.insert");
    }

    /// The pack somebody has open is gone from their hands: it is on the ground, or in a chest.
    fn let_go(&mut self, p: &Player) {
        let Some(o) = self.open.get(&p.id).filter(|o| !o.worn) else { return };
        let there = server::inventory(p.id).iter().flatten().any(|i| packs::number(i).as_ref() == Some(&o.pack.number));
        if !there {
            let _ = server::close_menu(p.id);
        }
    }

    // ---------- what upgrades do ----------

    fn works(&self, id: i32, u: Upgrade) -> Option<&Pack> {
        let on = &self.rules.upgrades;
        let on = [on.magnet, on.collector, on.strap, on.lunch_box, on.workbench][u as usize];
        self.worn.get(&id).filter(|w| on && w.has(u))
    }

    /// Whether this item on the ground is there to be picked up by them: others are only shown, or
    /// were thrown a moment ago, or are meant for somebody.
    fn is_loose(&mut self, id: i32) -> bool {
        if let Some(l) = self.loose.get(&id) {
            return *l;
        }
        let Some(data) = server::entity_data(id) else { return false };
        let delay = pickup_delay(&data).unwrap_or(0);
        if delay > 0 && delay < NEVER {
            return false;
        }
        let loose = delay <= 0 && !data.contains("Owner:");
        self.loose.insert(id, loose);
        loose
    }

    fn gather(&mut self, p: &Player) {
        let (pulls, takes) = (self.works(p.id, Upgrade::Magnet).is_some(), self.works(p.id, Upgrade::Collector).is_some());
        if !(pulls || takes) || p.sneaking || p.health <= 0.0 || p.game_mode == GameMode::Spectator {
            return;
        }
        let reach = if pulls { self.rules.upgrades.magnet_reach } else { AT_HAND };
        let to = p.location.offset(0.0, 0.5, 0.0);
        for e in server::entities_near(to, reach) {
            let Some(item) = e.item.as_ref().filter(|_| e.kind == "minecraft:item") else { continue };
            if !self.is_loose(e.id) {
                continue;
            }
            let pack = &self.worn[&p.id];
            let goes_in = takes && !holds_pack(item) && pack.knows(item) && pack.fits(item, self.stacks.most(item));
            let far = e.location.distance(&to);
            if goes_in && far <= AT_HAND {
                // (First gone from the ground, and then in the pack.)
                if server::remove_entity(e.id) {
                    if let Some(rest) = pack.add(item) {
                        hand(p, &rest);
                    }
                    let _ = server::play_sound("minecraft:entity.item.pickup", p.location, 0.2, 1.6, None);
                }
            } else if pulls && far > 1.2 && (goes_in || server::room_for(p.id, item) > 0) {
                let k = 0.45 / far;
                let v = Vec3::new((to.x - e.location.x) * k, ((to.y - e.location.y) * k).max(0.0) + 0.12, (to.z - e.location.z) * k);
                let _ = server::set_velocity(e.id, v);
            }
        }
    }

    fn feed(&mut self, p: &Player) {
        let lacks = 20u8.saturating_sub(p.food);
        if lacks == 0 || p.health <= 0.0 || !matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) || self.works(p.id, Upgrade::LunchBox).is_none() {
            return;
        }
        let Some(meal) = self.worn[&p.id].meal(&self.meals, lacks) else { return };
        let (food, effect) = served(meal);
        let _ = server::set_food(p.id, p.food + food);
        if effect > 0 {
            let _ = server::add_effect(p.id, &Effect { id: "minecraft:saturation".into(), amplifier: effect - 1, duration: 1, particles: false });
        }
        let _ = server::play_sound("minecraft:entity.generic.eat", p.location, 0.5, 1.0, None);
    }

    /// Something in their hand was used up: the strap hands them more of it.
    fn refill(&mut self, p: &Player, changes: &[InventoryChange]) {
        if !self.used.get(&p.id).is_some_and(|t| server::current_tick() <= t + JUST_NOW) {
            return;
        }
        let Some(pack) = self.works(p.id, Upgrade::Strap) else { return };
        let held = server::held_slot(p.id);
        for c in changes.iter().filter(|c| c.now.is_none() && (Some(c.slot) == held || c.slot == 40)) {
            let Some(was) = &c.was else { continue };
            if server::inventory(p.id).get(c.slot as usize).is_none_or(Option::is_some) {
                continue;
            }
            if let Some(more) = pack.another(was) {
                if server::set_slot(p.id, c.slot as u8, Some(&more)).is_err() {
                    hand(p, &more);
                }
                let _ = server::play_sound("minecraft:item.bundle.remove_one", p.location, 0.4, 1.2, None);
            }
        }
    }

    /// Something they picked up goes on into the pack, if there is some of it in there.
    fn collect(&mut self, p: &Player, changes: &[InventoryChange]) {
        let Some((at, mut picked)) = self.picked.remove(&p.id) else { return };
        if server::current_tick() > at + JUST_NOW {
            return;
        }
        let Some(pack) = self.works(p.id, Upgrade::Collector) else { return };
        for c in changes.iter().filter(|c| (c.slot as usize) < CARRIED) {
            let Some(now) = &c.now else { continue };
            let Some(n) = picked.iter_mut().find(|n| n.0 == now.id && n.1 > 0) else { continue };
            let was = c.was.as_ref().filter(|w| inside::alike(w) == inside::alike(now)).map_or(0, |w| u32::from(w.count));
            let moves = u32::from(now.count).saturating_sub(was).min(n.1);
            if moves == 0 || holds_pack(now) || !pack.knows(now) || server::inventory(p.id).get(c.slot as usize) != Some(&c.now) {
                continue;
            }
            n.1 -= moves;
            let stays = ItemStack { count: now.count - moves as u8, ..now.clone() };
            if server::set_slot(p.id, c.slot as u8, Some(&stays).filter(|s| s.count > 0)).is_err() {
                continue;
            }
            if let Some(rest) = pack.add(&ItemStack { count: moves as u8, ..now.clone() }) {
                hand(p, &rest);
            }
        }
    }

    // ---------- commands ----------

    fn command(&mut self, sender: &CommandSender, args: &[&str]) -> Result<String, String> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let whom = |name: Option<&&str>| match name {
            Some(n) => server::online_players().into_iter().find(|p| p.name.eq_ignore_ascii_case(n)).ok_or(format!("{n} is not here")),
            None => sender.player().cloned().ok_or("Say who gets it".to_string()),
        };
        match args {
            [] => {
                let p = sender.player().ok_or("Only players have a backpack")?;
                self.open_worn(&p.clone());
            }
            ["on"] => {
                let p = sender.player().ok_or("Only players wear backpacks")?.clone();
                let all = server::inventory(p.id);
                let slot = all.iter().position(|i| i.as_ref().is_some_and(|i| Tier::of(&i.id).is_some())).ok_or("You carry no backpack")?;
                self.put_on(&p, slot)?;
            }
            ["off"] => self.take_off(&sender.player().ok_or("Only players wear backpacks")?.clone())?,
            ["give", what, rest @ ..] if admin && rest.len() < 2 => {
                let id = format!("{ID}:{what}");
                if Tier::of(&id).is_none() && Upgrade::of(&id).is_none() {
                    return Err("There is no such thing. Tab lists them".into());
                }
                let p = whom(rest.first())?;
                hand(&p, &ItemStack::new(&id, 1));
                return Ok(format!("{} has it now.", p.name));
            }
            // Into the one they wear.
            ["fit", what] if admin => {
                let p = sender.player().ok_or("Only players wear backpacks")?.clone();
                let item = ItemStack::new(&format!("{ID}:{what}"), 1);
                let u = Upgrade::of(&item.id).ok_or("There is no such upgrade. Tab lists them")?;
                let pack = self.worn.get(&p.id).ok_or("You wear no backpack")?;
                if pack.has(u) {
                    return Err("It has that one already".into());
                }
                let place = kit(&pack.number);
                let full: Vec<u32> = stash::items(&place)?.iter().map(|i| i.slot).collect();
                let free = (FITTED..FITTED + pack.tier.places()).find(|s| !full.contains(s)).ok_or("It has no room for another upgrade")?;
                stash::set(&place, free, Some(&item))?;
                self.look_over(&p);
                return Ok(format!("It has the {} now.", u.name()));
            }
            ["list", name] if admin => {
                let full = stash::names();
                let mut any = Vec::new();
                for key in storage::keys("pack.") {
                    let (Some(n), Some(says)) = (key.strip_prefix("pack."), storage::get(&key)) else { continue };
                    let mut words = says.split(' ');
                    let (Some(owner), Some(tier)) = (words.nth(1), words.next()) else { continue };
                    if owner.eq_ignore_ascii_case(name) && full.contains(&inside::things(n)) {
                        let used = stash::items(&inside::things(n)).map_or(0, |i| i.len());
                        any.push(format!("§f{n}§7: {tier}, {used} slots used"));
                    }
                }
                if any.is_empty() {
                    return Err(format!("No backpack with something in it was last used by {name}"));
                }
                return Ok(any.join("\n"));
            }
            // For what went wrong: another way into the same things.
            ["restore", n, rest @ ..] if admin && rest.len() < 2 => {
                let says = Some(n).filter(|n| is_number(n)).and_then(|n| storage::get(&format!("pack.{n}"))).ok_or("There is no such backpack. /backpack list <player> has the numbers")?;
                let tier = TIERS.into_iter().find(|t| says.ends_with(t.id())).unwrap_or(Tier::Leather);
                let p = whom(rest.first())?;
                hand(&p, &labelled(ItemStack::new(&tier.item(), 1), n));
                return Ok(format!("{} has backpack {n} again. If the old one turns up, both open the same things.", p.name));
            }
            ["reload"] if admin => {
                self.rules = Config::load().map_err(|e| format!("Nothing changed: {e}"))?;
                return Ok("Read config.toml again.".into());
            }
            _ if admin => return Err("Usage: /backpack [on | off | give <item> [player] | fit <upgrade> | list <player> | restore <number> [player] | reload]".into()),
            _ => return Err("Usage: /backpack [on | off]".into()),
        }
        Ok(String::new())
    }
}

impl Plugin for Haversack {
    fn info(info: PluginInfo) -> PluginInfo {
        // (Before the others: the pack has to be among what somebody leaves behind when a gravestone takes it.)
        info.named("Haversack").asked_first()
    }

    fn content() -> Content {
        let c = feats::content(Content::new(), ID, "minecraft:block/brown_wool", &advancements::all());
        let c = panels::content(c, ID, &[], &panels::looks::CRATE);
        let c = things::items().into_iter().fold(c, Content::item);
        let c = things::models().into_iter().fold(c, Content::model);
        things::recipes().into_iter().fold(c, Content::recipe)
    }

    fn enable() -> Result<Haversack, String> {
        let rules = Config::load()?;
        permission::declare(ADMIN, "Hand out backpacks and bring lost ones back", 2)?;
        Command::new("backpack").alias("haversack").description("Open the backpack you wear").usage("/backpack [on | off]").register()?;
        server::hear_with("on_interact", &["haversack:*"])?;
        server::schedule(10, 10);
        let items = server::items();
        let mut h = Haversack {
            rules,
            beat: 0,
            order: None,
            meals: Meals::new(&items),
            stacks: Stacks::new(&items),
            worn: HashMap::new(),
            open: HashMap::new(),
            sneaked: HashMap::new(),
            used: HashMap::new(),
            picked: HashMap::new(),
            loose: HashMap::new(),
        };
        server::online_players().iter().for_each(|p| h.look_over(p));
        let _ = server::publish("testbench:test", LOOK_TEST);
        Ok(h)
    }

    fn on_join(&mut self, player: Player) {
        self.look_over(&player);
    }

    fn on_quit(&mut self, player: Player) {
        let id = player.id;
        self.worn.remove(&id);
        self.open.remove(&id);
        self.sneaked.remove(&id);
        self.used.remove(&id);
        self.picked.remove(&id);
    }

    fn on_wear(&mut self, player: Player, slot: EquipmentSlot, item: Option<ItemStack>, _was: Option<ItemStack>) {
        if slot == EquipmentSlot::Chest && self.worn.contains_key(&player.id) {
            self.show(&player, item.as_ref());
        }
    }

    // ---------- opening it ----------

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if item.is_none_or(|i| Tier::of(&i.id).is_none()) || player.game_mode == GameMode::Spectator {
            return Outcome::Allow;
        }
        if !player.sneaking && block.is_some_and(|b| panels::answers_clicks(&server::block(b))) {
            return Outcome::Allow;
        }
        let slot = if hand == Hand::OffHand { 40 } else { server::held_slot(player.id).unwrap_or(0) as usize };
        if player.sneaking || self.worn.contains_key(&player.id) {
            if let Some(pack) = self.carried(&player, slot) {
                player.play_sound("minecraft:item.bundle.insert");
                self.open(&player, pack, false, Page::Things);
            }
        } else {
            match self.put_on(&player, slot) {
                Ok(()) if self.rules.sneak_twice => player.send_action_bar("§7Stand still and sneak twice to open it, or use §f/backpack"),
                Ok(()) => player.send_action_bar("§7Open it with §f/backpack"),
                Err(e) => player.send_action_bar(&format!("§c{e}")),
            }
        }
        Outcome::Cancel
    }

    fn on_toggle_sneak(&mut self, player: Player, sneaking: bool) {
        if !sneaking || !self.rules.sneak_twice || !self.worn.contains_key(&player.id) {
            return;
        }
        let (now, at) = (server::current_tick(), player.location);
        let twice = self.sneaked.insert(player.id, (now, at)).is_some_and(|(t, l)| now <= t + TWICE && l.dimension == at.dimension && l.distance(&at) < 0.1);
        if twice {
            self.sneaked.remove(&player.id);
            self.open_worn(&player);
        }
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) {
        let Some(o) = self.open.get(&player.id).filter(|o| o.menu == menu) else { return };
        let (pack, worn, page) = (o.pack.clone(), o.worn, o.page);
        if page == Page::Kit {
            if slot == 18 {
                self.open(&player, pack, worn, Page::Things);
            }
            return;
        }
        match slot.checked_sub(pack.tier.slots()) {
            Some(0) => self.sort(&player, &pack),
            Some(2) => self.open(&player, pack, worn, Page::Kit),
            Some(6) if pack.has(Upgrade::Workbench) && self.rules.upgrades.workbench => {
                if let Err(e) = player.open_workstation(Workstation::CraftingTable) {
                    player.send_action_bar(&format!("§c{e}"));
                }
            }
            Some(8) => {
                let done = if worn {
                    self.take_off(&player)
                } else {
                    let all = server::inventory(player.id);
                    let at = all.iter().position(|i| i.as_ref().is_some_and(|i| packs::number(i).as_ref() == Some(&pack.number)));
                    at.ok_or("You do not carry it any more".to_string()).and_then(|at| self.put_on(&player, at))
                };
                match done {
                    Ok(()) => drop(server::close_menu(player.id)),
                    Err(e) => player.send_action_bar(&format!("§c{e}")),
                }
            }
            _ => {}
        }
    }

    fn on_menu_change(&mut self, player: Player, menu: u32, _slots: Vec<u32>) {
        if let Some(o) = self.open.get(&player.id).filter(|o| o.menu == menu) {
            let (page, pack, worn) = (o.page, o.pack.clone(), o.worn);
            self.changed(&player, page, &pack, worn);
        }
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) {
        // (Another page of the same pack may be open already.)
        let Some(o) = self.open.get(&player.id).filter(|o| o.menu == menu) else { return };
        let (page, pack, worn) = (o.page, o.pack.clone(), o.worn);
        self.changed(&player, page, &pack, worn);
        self.open.remove(&player.id);
        // How full it is, on the one they carry.
        if !worn {
            let all = server::inventory(player.id);
            for (slot, item) in all.iter().enumerate().filter_map(|(n, i)| Some((n, i.as_ref()?))) {
                if packs::number(item).as_ref() == Some(&pack.number) {
                    let now = labelled(item.clone(), &pack.number);
                    if now != *item {
                        let _ = server::set_slot(player.id, slot as u8, Some(&now));
                    }
                }
            }
        }
    }

    // ---------- making a better one ----------

    fn on_prepare_result(&mut self, _player: Player, _screen: String, _block: Option<BlockPos>, inputs: Vec<Option<ItemStack>>, mut made: Made) -> MadeOutcome {
        let inputs: Vec<_> = inputs.into_iter().flatten().collect();
        if stays_itself(&inputs, &mut made.item) { MadeOutcome::Change(made) } else { MadeOutcome::Allow }
    }

    /// (A crafter makes them too.)
    fn on_prepare_make(&mut self, _pos: BlockPos, _block: String, used: Vec<ItemStack>, mut made: Vec<ItemStack>) -> MachineOutcome {
        let any = made.iter_mut().fold(false, |any, m| stays_itself(&used, m) || any);
        if any { MachineOutcome::Change(made) } else { MachineOutcome::Allow }
    }

    // ---------- death, and packs on the ground ----------

    fn on_player_drops(&mut self, player: Player, mut drops: PlayerDrops) -> PlayerDropsOutcome {
        let at = player.location;
        let Some(pack) = self.worn.get(&player.id) else { return PlayerDropsOutcome::Allow };
        let rule = server::game_rule("keep_inventory", Some(at.dimension)).as_deref() == Some("true");
        // (Nobody would get it back out of the void.)
        let void = at.dimension.info().is_some_and(|d| at.y < f64::from(d.lowest));
        if rule || void || self.rules.keep_on_death {
            return PlayerDropsOutcome::Allow;
        }
        let item = labelled(pack.item.clone(), &pack.number);
        if let Err(e) = stash::set(&back(&player.uuid), 0, None) {
            warn!("{} keeps their backpack: {e}", player.name);
            return PlayerDropsOutcome::Allow;
        }
        self.worn.remove(&player.id);
        self.show(&player, None);
        drops.items.push(item);
        PlayerDropsOutcome::Change(drops)
    }

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        // Neither a creeper nor a cactus destroys what may be all that somebody has.
        if entity.item.as_ref().is_some_and(|i| Tier::of(&i.id).is_some()) {
            let _ = server::merge_entity_data(entity.id, "{Invulnerable:1b}");
        }
        Outcome::Allow
    }

    fn on_item_despawn(&mut self, item: Entity) -> Outcome {
        self.loose.remove(&item.id);
        if item.item.as_ref().is_none_or(|i| !holds_pack(i)) {
            return Outcome::Allow;
        }
        // (What /give throws at somebody's feet for the looks of it is no pack, and must go.)
        let shown = server::entity_data(item.id).and_then(|d| pickup_delay(&d)).is_some_and(|d| d >= NEVER);
        if shown { Outcome::Allow } else { Outcome::Cancel }
    }

    // ---------- upgrades ----------

    fn on_timer(&mut self, _task: u32) {
        self.beat += 1;
        let busy: Vec<i32> = self.worn.iter().filter(|(_, w)| !w.fitted.is_empty()).map(|(id, _)| *id).collect();
        for id in busy {
            let Some(p) = server::get_player(id) else { continue };
            self.gather(&p);
            if self.beat.is_multiple_of(4) {
                self.feed(&p);
            }
        }
        if self.beat.is_multiple_of(600) {
            self.loose.clear();
        }
    }

    fn on_block_place(&mut self, player: Player, _pos: BlockPos, _block: String, _face: Direction) -> Outcome {
        self.uses(&player);
        Outcome::Allow
    }

    fn on_consume(&mut self, player: Player, _item: ItemStack) -> Outcome {
        self.uses(&player);
        Outcome::Allow
    }

    fn on_item_break(&mut self, player: Player, _item: ItemStack) {
        self.uses(&player);
    }

    fn on_pickup_item(&mut self, player: Player, item: ItemStack, _entity: i32) -> Outcome {
        if self.works(player.id, Upgrade::Collector).is_some() {
            let now = server::current_tick();
            let (at, all) = self.picked.entry(player.id).or_default();
            if now > *at + JUST_NOW {
                all.clear();
            }
            *at = now;
            all.push((item.id, item.count.into()));
        }
        Outcome::Allow
    }

    fn on_inventory_change(&mut self, player: Player, changes: Vec<InventoryChange>) {
        self.let_go(&player);
        if self.worn.contains_key(&player.id) {
            self.collect(&player, &changes);
            self.refill(&player, &changes);
        }
    }

    // ---------- the rest ----------

    fn on_message(&mut self, _from: String, topic: String, _payload: String) {
        if topic == "testbench:tests?" {
            let _ = server::publish("testbench:test", LOOK_TEST);
        }
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match self.command(&sender, &args) {
            Ok(says) if says.is_empty() => {}
            Ok(says) => says.lines().for_each(server::reply),
            Err(e) => server::reply(&format!("§c{e}")),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let players = || server::online_players().into_iter().map(|p| p.name).collect::<Vec<_>>();
        let (all, last): (Vec<String>, &str) = match args[..] {
            [last] => (if admin { vec!["on", "off", "give", "fit", "list", "restore", "reload"] } else { vec!["on", "off"] }.into_iter().map(String::from).collect(), last),
            ["give", last] if admin => (things::items().into_iter().map(|i| i.name).collect(), last),
            ["fit", last] if admin => (UPGRADES.map(|u| u.id().to_string()).to_vec(), last),
            ["give" | "restore", _, last] | ["list", last] if admin => (players(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).collect())
    }
}

impl Haversack {
    fn uses(&mut self, p: &Player) {
        if self.works(p.id, Upgrade::Strap).is_some() {
            self.used.insert(p.id, server::current_tick());
        }
    }
}
