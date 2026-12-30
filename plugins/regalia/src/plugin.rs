//! Events and commands.

use crate::config::Config;
use crate::magic::Magic;
use crate::rng::Rng;
use crate::screens::{self, Act, Page, Shown, Viewer};
use crate::things::{self, Charm, Kind, THINGS, focus, index, items_of, of, price, taught_by};
use crate::wearer::SLOTS;
use crate::{ID, advancements};
use flint_plugin::prelude::*;
use flint_plugin::warn;
use panels::{Panels, Press};
use std::collections::HashMap;

pub const ADMIN: &str = "regalia.admin";
const STAFF: &str = "regalia:runestaff";
const LOOK_TEST: &str = include_str!("../testbench/regalia.toml");
/// How long after a kill another plugin's word of the same one does not count again, in ticks.
const SAME_FOE: u64 = 200;

pub struct Regalia {
    magic: Magic,
    beat: u64,
    panels: Panels,
    /// What each card and button on a player's screen does.
    open: HashMap<i32, (Vec<Act>, Vec<Act>)>,
    /// When a player last slew a great foe.
    slew: HashMap<String, u64>,
}

fn satchel(p: &Player) -> String {
    format!("satchel-{}", p.uuid)
}

/// Gives a player an item, or drops it at their feet.
fn hand(p: &Player, item: &str) {
    let s = ItemStack::new(item, 1);
    if p.give_stack(&s).is_err() {
        let _ = server::drop_item(&s, p.location);
    }
}

impl Plugin for Regalia {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Regalia")
    }

    fn content() -> Content {
        let c = feats::content(Content::new(), ID, "minecraft:block/amethyst_block", &advancements::all());
        let c = panels::content(c, ID, &[], &panels::looks::RUNES);
        let c = things::items().into_iter().fold(c, Content::item);
        let c = things::recipes().into_iter().fold(c, Content::recipe);
        let often = Config::load().map_or(1.0, |c| c.essences.chests);
        things::loot(often).into_iter().fold(c, Content::loot)
    }

    fn enable() -> Result<Regalia, String> {
        let rules = Config::load()?;
        permission::declare(ADMIN, "Teach players what is in Regalia's codex, give its gear", 2)?;
        Command::new("regalia").description("Armor, talismans and magic gear to learn").usage("/regalia [talismans | give <item> [player] | teach <thing|all> [player] | reload]").register()?;
        server::hear_with("on_interact", &["regalia:*"])?;
        server::schedule(2, 2);
        let rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        let mut r = Regalia { magic: Magic::new(rules, rng), beat: 0, panels: Panels::default(), open: HashMap::new(), slew: HashMap::new() };
        for p in server::online_players() {
            r.magic.arrives(&p);
        }
        server::publish("testbench:test", LOOK_TEST);
        Ok(r)
    }

    fn disable(&mut self) {
        self.magic.stop();
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        self.magic.arrives(&player);
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.magic.leaves(&player);
        self.panels.forget(player.id);
        self.open.remove(&player.id);
        Outcome::Allow
    }

    fn on_wear(&mut self, player: Player, slot: EquipmentSlot, _item: Option<ItemStack>, _was: Option<ItemStack>) -> Outcome {
        if slot != EquipmentSlot::OffHand {
            self.magic.look_over(&player);
        }
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        self.magic.reborn(&player);
        Outcome::Allow
    }

    fn on_change_dimension(&mut self, player: Player, _from: Dimension) -> Outcome {
        self.magic.travels(&player);
        Outcome::Allow
    }

    // ---------- fighting ----------

    fn on_damage(&mut self, player: Player, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        self.magic.hurt(&player, amount, &cause, attacker)
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        self.magic.strikes(&entity, amount, &cause, attacker)
    }

    fn on_dying(&mut self, entity: Entity, cause: String, _attacker: Option<i32>, totem: Option<ItemStack>) -> DyingOutcome {
        // (Whoever falls out of the world would only fall on.)
        if !entity.is_player() || totem.is_some() || cause.contains("out_of_world") {
            return DyingOutcome::Allow;
        }
        server::get_player(entity.id).map_or(DyingOutcome::Allow, |p| self.magic.dies(&p))
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        if let Some(p) = killer.and_then(server::get_player) {
            if entity.max_health >= self.magic.rules.essences.great {
                self.slew.insert(p.uuid.clone(), server::current_tick());
            }
            self.magic.fallen(&entity, &p);
        }
        Outcome::Allow
    }

    fn on_target(&mut self, mob: Entity, target: Entity) -> Outcome {
        if target.is_player() && !self.magic.may_hunt(&mob, target.id) { Outcome::Cancel } else { Outcome::Allow }
    }

    // ---------- small things ----------

    fn on_toggle_sneak(&mut self, player: Player, sneaking: bool) -> Outcome {
        self.magic.sneaks(&player, sneaking);
        Outcome::Allow
    }

    fn on_toggle_flight(&mut self, player: Player, flying: bool) -> Outcome {
        if flying && self.magic.leaps(&player) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_ignite(&mut self, entity: Entity, ticks: u32, _cause: FireCause, _by: Option<i32>) -> AmountOutcome {
        if self.magic.wearers.get(&entity.id).is_some_and(|w| w.has(Charm::Coal)) { AmountOutcome::Change((ticks / 3).max(1)) } else { AmountOutcome::Allow }
    }

    fn on_experience(&mut self, player: Player, points: u32) -> ExperienceOutcome {
        self.magic.experience(&player, points).map_or(ExperienceOutcome::Allow, ExperienceOutcome::Change)
    }

    fn on_item_wear(&mut self, player: Player, _item: ItemStack, amount: u32, _left: u32) -> AmountOutcome {
        match self.magic.wear(&player, amount) {
            Some(0) => AmountOutcome::Cancel,
            Some(n) => AmountOutcome::Change(n),
            None => AmountOutcome::Allow,
        }
    }

    fn on_hunger(&mut self, player: Player, food: u32) -> Outcome {
        if self.magic.hungers(&player, food) { Outcome::Allow } else { Outcome::Cancel }
    }

    fn on_pickup_item(&mut self, player: Player, item: ItemStack, _entity: i32) -> Outcome {
        if item.id.starts_with("regalia:") && item.id.ends_with("_essence") {
            advancements::give(&player, "essence");
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        self.magic.beat(self.beat);
        Outcome::Allow
    }

    // ---------- making and using ----------

    fn on_prepare_result(&mut self, player: Player, _screen: String, _block: Option<BlockPos>, inputs: Vec<Option<ItemStack>>, made: Made) -> MadeOutcome {
        let Some(thing) = taught_by(&made.item.id) else { return MadeOutcome::Allow };
        // Mending, trimming and enchanting what is there already is nobody's lesson.
        let there = inputs.iter().flatten().any(|i| i.id == made.item.id);
        if there || self.magic.at(&player).known.knows(thing) {
            return MadeOutcome::Allow;
        }
        player.send_action_bar(&format!("§cLearn it first: {} in /regalia", THINGS[thing].name));
        MadeOutcome::Cancel
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        let Some(item) = item.filter(|i| i.id.starts_with("regalia:")) else { return Outcome::Allow };
        let uses = |b: BlockPos| panels::answers_clicks(&server::get_block(b));
        if player.game_mode == GameMode::Spectator || block.is_some_and(uses) && !player.sneaking {
            return Outcome::Allow;
        }
        let Some(thing) = taught_by(&item.id).filter(|t| !matches!(THINGS[*t].kind, Kind::Set(_))) else { return Outcome::Allow };
        if !self.magic.at(&player).known.knows(thing) {
            player.send_action_bar(&format!("§cIt does nothing until you learn it: {} in /regalia", THINGS[thing].name));
            return Outcome::Cancel;
        }
        match THINGS[thing].kind {
            Kind::Staff if player.sneaking => self.magic.turn(&player),
            Kind::Staff => {
                if server::item_cooldown(player.id, STAFF) == 0 {
                    let spell = self.magic.at(&player).known.spell();
                    if self.magic.cast(&player) {
                        let _ = server::set_item_cooldown(player.id, STAFF, focus(spell).1);
                        let _ = server::swing_arm(player.id, hand);
                    }
                }
            }
            Kind::Satchel(rows) => {
                let menu = ItemMenu::new(THINGS[thing].name, rows).open(0..rows as u32 * 9).stash(&satchel(&player));
                match panels::show_menu(&player, &menu) {
                    Ok(_) => player.play_sound("minecraft:item.armor.equip_leather"),
                    Err(e) => warn!("the satchel of {} cannot open: {e}", player.name),
                }
            }
            Kind::Charm(c) => {
                self.put_in(&player, c);
            }
            _ => {}
        }
        Outcome::Cancel
    }

    // ---------- the codex ----------

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&player, form, &response) {
            let (cards, foot) = self.open.remove(&player.id).unwrap_or_default();
            let act = match press {
                Press::Card(n) => cards.get(n).copied(),
                Press::Foot(n) => foot.get(n).copied(),
                Press::Tab(n) => Some(screens::tab(n)),
                _ => None,
            };
            if let Some(act) = act {
                self.act(&player, act, (cards, foot));
            }
        }
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        if topic == "testbench:tests?" {
            server::publish("testbench:test", LOOK_TEST);
        } else if topic == "saga:did" {
            // `<uuid> lastlight:beat/vesper 1`: bosses of ours, whoever struck last.
            let mut words = payload.split(' ');
            if let (Some(uuid), Some(what)) = (words.next(), words.next())
                && what.contains("beat/")
                && self.slew.get(uuid).is_none_or(|t| server::current_tick().saturating_sub(*t) > SAME_FOE)
                && let Some(p) = server::player_by_uuid(uuid)
            {
                self.slew.insert(uuid.to_string(), server::current_tick());
                self.magic.at(&p).known.great += 1;
                self.magic.save(&p);
            }
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let [] | ["talismans"] = args[..] {
            match sender.player() {
                Some(p) => {
                    let page = if args.is_empty() { Page::Circle(self.magic.at(p).known.circle()) } else { Page::Pouch };
                    self.show(p, page);
                }
                None => server::reply("Only players can look into the codex."),
            }
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            server::reply("§cYou may only look into the codex: /regalia");
            return Outcome::Allow;
        }
        let whom = match args.get(2) {
            Some(n) => server::online_players().into_iter().find(|p| p.name.eq_ignore_ascii_case(n)),
            None => sender.player().cloned(),
        };
        match args[..] {
            ["give" | "teach", _] | ["give" | "teach", _, _] if whom.is_none() => server::reply("§cNobody of that name is here."),
            ["give", what] | ["give", what, _] => {
                if !gear().iter().any(|g| g == what) {
                    server::reply("§cThere is no such thing. Tab lists them.");
                } else if let Some(p) = whom {
                    hand(&p, &format!("{ID}:{what}"));
                    server::reply(&format!("{} has it now.", p.name));
                }
            }
            ["teach", what] | ["teach", what, _] => {
                let all: Vec<usize> = if what == "all" { (0..THINGS.len()).collect() } else { index(what).into_iter().collect() };
                if all.is_empty() {
                    server::reply("§cThere is no such thing to learn. Tab lists them.");
                } else if let Some(p) = whom {
                    if what == "all" {
                        let k = &mut self.magic.at(&p).known;
                        (k.nether, k.end, k.great) = (true, true, k.great.max(3));
                    }
                    all.iter().for_each(|t| self.learnt(&p, *t));
                    server::reply(&format!("{} knows it now.", p.name));
                }
            }
            ["reload"] => match Config::load() {
                Ok(c) => {
                    self.magic.rules = c;
                    server::online_players().iter().for_each(|p| self.magic.look_over(p));
                    server::reply("Read config.toml again. What chests hold counts from the next start.");
                }
                Err(e) => server::reply(&format!("§cNothing changed: {e}")),
            },
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let names = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (all, last) = match args[..] {
            [last] if admin => (names(&["talismans", "give", "teach", "reload"]), last),
            [last] => (names(&["talismans"]), last),
            ["give", last] if admin => (gear(), last),
            ["teach", last] if admin => (THINGS.iter().map(|t| t.id.to_string()).chain(["all".to_string()]).collect(), last),
            ["give" | "teach", _, last] if admin => (server::online_players().into_iter().map(|p| p.name).collect(), last),
            _ => return Some(Vec::new()),
        };
        Some(all.into_iter().filter(|c| c.starts_with(last)).collect())
    }
}

/// Everything `/regalia give` knows.
fn gear() -> Vec<String> {
    let made = THINGS.iter().flat_map(items_of).filter_map(|i| i.strip_prefix("regalia:").map(str::to_string));
    made.chain(things::ESSENCES.iter().map(|e| format!("{}_essence", e.0))).collect()
}

impl Regalia {
    fn show(&mut self, p: &Player, page: Page) {
        let essences = |e: &str| server::count_items(p.id, &format!("{ID}:{e}_essence"));
        self.magic.at(p);
        let known = &self.magic.wearers[&p.id].known;
        let items = server::inventory(p.id);
        let carried = screens::carried(items.iter().flatten().map(|i| i.id.as_str()), known);
        let level = if p.game_mode == GameMode::Creative { p.level.max(99) } else { p.level };
        let Shown { panel, cards, foot } = screens::show(&Viewer { known, rules: &self.magic.rules, level, essences: &essences, carried }, page);
        match self.panels.show(p, panel) {
            Ok(()) => drop(self.open.insert(p.id, (cards, foot))),
            Err(e) => warn!("the codex cannot open for {}: {e}", p.name),
        }
    }

    fn act(&mut self, p: &Player, act: Act, was: (Vec<Act>, Vec<Act>)) {
        // (The form took a while to answer.)
        let Some(p) = &server::get_player(p.id) else { return };
        match act {
            Act::Go(page) => self.show(p, page),
            Act::Learn(thing) => {
                self.learn(p, thing);
                // Their level is another now.
                if let Some(p) = server::get_player(p.id) {
                    self.show(&p, Page::Thing(thing));
                }
            }
            Act::Out(slot) => {
                self.take_out(p, slot);
                self.show(p, Page::Pouch);
            }
            Act::In(c) => {
                self.put_in(p, c);
                self.show(p, Page::Pouch);
            }
            // The same page again: a Bedrock form is gone after a click.
            Act::Nothing => {
                let pouch = was.0.len() >= SLOTS && was.1.is_empty();
                let circle = was.0.iter().find_map(|a| if let Act::Go(Page::Thing(t)) = a { Some(THINGS[*t].circle) } else { None });
                self.show(p, if pouch { Page::Pouch } else { circle.map_or(Page::Essences, Page::Circle) });
            }
        }
    }

    /// Learns something if they can pay for it.
    fn learn(&mut self, p: &Player, thing: usize) {
        let t = &THINGS[thing];
        let free = p.game_mode == GameMode::Creative;
        let cost = if let Kind::Spell(s) = t.kind { price(s) } else { None };
        let essence = cost.map(|(e, _)| format!("{ID}:{e}_essence"));
        let has = essence.as_ref().map_or(0, |e| server::count_items(p.id, e));
        let (level, has) = if free { (i32::MAX, u32::MAX) } else { (p.level, has) };
        let Some(w) = self.magic.wearers.get(&p.id) else { return };
        if screens::hindrance(&w.known, &self.magic.rules, thing, level, has).is_some() {
            return;
        }
        if !free {
            if let (Some(e), Some((_, n))) = (&essence, cost) {
                server::take_item(p.id, e, n);
            }
            // How far along the bar is stays as it is.
            let along = server::entity_data(p.id).and_then(|d| d.split("XpP:").nth(1)?.split(['f', ',', '}']).next()?.trim().parse().ok()).unwrap_or(0.0);
            server::set_experience(p.id, p.level - self.magic.rules.levels(t.levels), along);
        }
        self.learnt(p, thing);
        p.play_sound("minecraft:block.enchantment_table.use");
        p.send_message(&format!("§dYou have learnt {}.§7 {}", t.name, match t.kind {
            Kind::Spell(_) => "Sneak and use your runestaff to turn to it.",
            _ => "Your recipe book shows how to make it.",
        }));
    }

    fn learnt(&mut self, p: &Player, thing: usize) {
        self.magic.at(p).known.learn(thing);
        for item in items_of(&THINGS[thing]) {
            if let Err(e) = server::learn_recipe(p.id, &item) {
                warn!("{} cannot learn to make {item}: {e}", p.name);
            }
        }
        self.magic.save(p);
        advancements::learns(p, &self.magic.wearers[&p.id].known);
        self.magic.look_over(p);
    }

    /// Puts a talisman they carry into the pouch.
    fn put_in(&mut self, p: &Player, c: Charm) {
        let thing = of(Kind::Charm(c));
        let all = self.magic.rules.learning.all_circles;
        let k = &mut self.magic.at(p).known;
        let open = if all { SLOTS } else { k.circle() as usize };
        let why = if !k.knows(thing) {
            Some("Learn it first: /regalia")
        } else if k.wears(c) {
            Some("You wear one of these already")
        } else if k.pouch[..open].iter().all(Option::is_some) {
            Some("Your pouch is full: /regalia talismans")
        } else {
            None
        };
        if let Some(why) = why {
            return p.send_action_bar(&format!("§c{why}"));
        }
        if server::take_item(p.id, &format!("{ID}:{}", THINGS[thing].id), 1) == 0 {
            return;
        }
        if let Some(slot) = k.pouch[..open].iter_mut().find(|s| s.is_none()) {
            *slot = Some(c);
        }
        let full = k.pouch.iter().all(Option::is_some);
        self.magic.save(p);
        self.magic.look_over(p);
        p.play_sound("minecraft:item.armor.equip_chain");
        p.send_action_bar(&format!("§d{} is in your pouch", THINGS[thing].name));
        advancements::give(p, "charm");
        if full {
            advancements::give(p, "pouch");
        }
    }

    fn take_out(&mut self, p: &Player, slot: usize) {
        let Some(c) = self.magic.at(p).known.pouch.get_mut(slot).and_then(Option::take) else { return };
        self.magic.save(p);
        self.magic.look_over(p);
        hand(p, &format!("{ID}:{}", THINGS[of(Kind::Charm(c))].id));
        p.play_sound("minecraft:item.armor.equip_leather");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::charm_of;

    #[test]
    fn all_gear_can_be_given() {
        let all = gear();
        assert_eq!(all.len(), 20 + 14 + 3 + 6);
        let items = things::items();
        assert!(all.iter().all(|g| items.iter().any(|i| i.name == *g)));
        assert!(all.iter().filter_map(|g| charm_of(&format!("{ID}:{g}"))).count() == 14);
    }
}
