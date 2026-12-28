//! What players do, and what is sorted then.

use crate::chest;
use crate::config::{self, Choice};
use crate::order::Order;
use crate::quick::{self, Lifted, What};
use flint_plugin::prelude::*;
use flint_plugin::{config_text, storage, warn};
use panels::{Body, Card, Panel, Panels, Press, Tone};
use std::collections::HashMap;

/// The slots of an inventory that are sorted: all but the hotbar, the armour and the other hand.
const MAIN: std::ops::RangeInclusive<usize> = 9..=35;
/// How long an inventory is left alone after its player moved something in it, in ticks.
const HANDS_OFF: u64 = 100;
/// How far away `/sort chest` still reaches the chest that was open last, in blocks.
const REACH: f64 = 8.0;

/// What is known of a player who is here.
struct Known {
    choice: Choice,
    /// The chest they opened last. (Known once they move something in it or close it: before that a plugin
    /// that guards it may still say no.)
    chest: Option<BlockPos>,
    lifted: Option<Lifted>,
    /// When they last moved something on a screen.
    moved: Option<u64>,
}

pub struct Tidy {
    /// For those who have not chosen.
    usual: Choice,
    order: Option<Order>,
    players: HashMap<i32, Known>,
    /// What to sort once the click that asked for it is over, by the task that does it.
    due: HashMap<u32, (i32, What)>,
    panels: Panels,
}

fn key(p: &Player) -> String {
    format!("choice/{}", p.uuid)
}

fn known(usual: Choice, p: &Player) -> Known {
    let choice = storage::get(&key(p)).and_then(|t| Choice::read(&t)).unwrap_or(usual);
    Known { choice, chest: None, lifted: None, moved: None }
}

fn near(p: &Player, b: BlockPos) -> bool {
    let l = p.location;
    let far = [l.x - b.x as f64 - 0.5, l.y - b.y as f64 - 0.5, l.z - b.z as f64 - 0.5];
    l.dimension == b.dimension && far.iter().map(|d| d * d).sum::<f64>() <= REACH * REACH
}

fn done(p: &Player, sorted: Result<bool, String>, what: &str) {
    match sorted {
        Ok(true) => {
            p.play_sound("minecraft:item.bundle.insert");
            p.send_action_bar(&format!("§a{what} sorted"));
        }
        Ok(false) => p.send_action_bar(&format!("§7{what} is in order already")),
        Err(why) => p.send_action_bar(&format!("§c{why}")),
    }
}

impl Tidy {
    fn known(&mut self, p: &Player) -> &mut Known {
        let usual = self.usual;
        self.players.entry(p.id).or_insert_with(|| known(usual, p))
    }

    fn sorted(&mut self, slots: &[Option<ItemStack>]) -> Vec<Option<ItemStack>> {
        self.order.get_or_insert_with(|| Order::new(server::items())).sorted(slots)
    }

    /// Whether anything was out of order.
    fn sort_inventory(&mut self, p: &Player) -> Result<bool, String> {
        let mut all = server::inventory(p.id);
        let Some(mine) = all.get(MAIN) else { return Err("Your inventory cannot be sorted now".into()) };
        let tidy = self.sorted(mine);
        if mine == tidy {
            return Ok(false);
        }
        all.splice(MAIN, tidy);
        server::set_inventory(p.id, &all)?;
        Ok(true)
    }

    fn sort_chest(&mut self, p: &Player) -> Result<bool, String> {
        let pos = self.known(p).chest.filter(|b| near(p, *b)).ok_or("Open the chest once, then sort it")?;
        let holder = chest::at(pos).ok_or("Only chests, barrels and shulker boxes can be sorted")?;
        let items = holder.items(p).ok_or("This chest cannot be sorted now")?;
        let tidy = self.sorted(&items);
        if items == tidy {
            return Ok(false);
        }
        holder.put(p, &tidy, &items)?;
        Ok(true)
    }

    fn sort(&mut self, p: &Player, what: What) {
        match what {
            What::Inventory => done(p, self.sort_inventory(p), "Inventory"),
            What::Chest => done(p, self.sort_chest(p), "Chest"),
        }
    }

    // ---------- the screen ----------

    fn show(&mut self, p: &Player) {
        let c = self.known(p).choice;
        let switch = |icon: &str, name: &str, on: bool, about: &str| {
            Card::new(&format!("flint_panels:{icon}"), name).tone(if on { Tone::Green } else { Tone::Dark }).value(&format!("{} §7{about}", if on { "§aOn." } else { "§8Off." }))
        };
        let rows = vec![
            Card::new("flint_panels:sort", "Sort my inventory").tone(Tone::Gold).value("§7All but the hotbar"),
            Card::new("flint_panels:sort", "Sort the last chest").tone(Tone::Gold).value("§7The one you opened last"),
            switch("star", "Quick sort", c.quick, "Pick a stack up, put it back"),
            switch("people", "Tidy inventory", c.inventory, "Sorts itself as you pick up"),
            switch("lock", "Tidy chests", c.chests, "Sorted when you close them"),
        ];
        let mut panel = Panel::new("§6SORTING", Body::Rows(rows));
        panel.note = "§7Click to sort, or to switch on and off".into();
        if let Err(e) = self.panels.show(p, panel) {
            warn!("cannot show {} the screen: {e}", p.name);
        }
    }

    fn pressed(&mut self, p: &Player, press: Option<Press>) {
        let Some(Press::Card(n)) = press else { return };
        if n < 2 {
            self.panels.close(p);
            return self.sort(p, if n == 0 { What::Inventory } else { What::Chest });
        }
        let c = &mut self.known(p).choice;
        match n {
            2 => c.quick = !c.quick,
            3 => c.inventory = !c.inventory,
            _ => c.chests = !c.chests,
        }
        let c = *c;
        if let Err(e) = storage::set(&key(p), &c.saved()) {
            warn!("cannot save what {} chose: {e}", p.name);
        }
        self.show(p);
    }
}

// (An event that is once answered with `Unhandled` is not told again, so all end with `Allow`.)
impl Plugin for Tidy {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Tidy")
    }

    fn content() -> Content {
        panels::content(Content::new(), "tidy", &[])
    }

    fn enable() -> Result<Self, String> {
        let usual = config::parse(&config_text(config::DEFAULT)).unwrap_or_else(|e| {
            warn!("config.toml: {e}. Going on with the usual settings.");
            Choice::default()
        });
        Command::new("sort").description("Sort your inventory, or the chest you opened last").usage("/sort [chest | menu]").register()?;
        Ok(Tidy { usual, order: None, players: HashMap::new(), due: HashMap::new(), panels: Panels::default() })
    }

    fn on_quit(&mut self, p: Player) -> Outcome {
        self.players.remove(&p.id);
        self.panels.forget(p.id);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let Some(p) = sender.player() else {
            server::reply("Only a player has something to sort.");
            return Outcome::Allow;
        };
        match args.first().map(String::as_str) {
            None => self.sort(&p, What::Inventory),
            Some("chest") => self.sort(&p, What::Chest),
            Some("menu") => self.show(&p),
            Some(_) => server::reply("Use /sort, /sort chest or /sort menu."),
        }
        Outcome::Allow
    }

    fn on_close_container(&mut self, p: Player, _screen: String, block: Option<BlockPos>, _entity: Option<i32>) -> Outcome {
        let k = self.known(&p);
        k.lifted = None;
        k.chest = block;
        if k.choice.chests && block.and_then(chest::at).is_some() {
            if let Err(e) = self.sort_chest(&p) {
                warn!("the chest {} closed is not sorted: {e}", p.name);
            }
        }
        Outcome::Allow
    }

    fn on_move_items(&mut self, p: Player, screen: String, block: Option<BlockPos>, _entity: Option<i32>, changes: Vec<SlotChange>, _dropped: Vec<ItemStack>) -> Outcome {
        let now = server::current_tick();
        let k = self.known(&p);
        k.moved = Some(now);
        if !k.choice.quick {
            return Outcome::Allow;
        }
        let what = quick::moved(&mut k.lifted, &changes, now);
        // (A slot of their own inventory's screen is one of the small crafting grid.)
        if screen != "minecraft:inventory" {
            k.chest = block;
        }
        if let Some(what) = what.filter(|w| *w == What::Inventory || block.and_then(chest::at).is_some()) {
            // (They are only about to put it back.)
            self.due.insert(server::schedule(1, 0), (p.id, what));
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        if let Some((id, what)) = self.due.remove(&task)
            && let Some(p) = server::get_player(id)
        {
            self.sort(&p, what);
        }
        Outcome::Allow
    }

    fn on_inventory_change(&mut self, p: Player, changes: Vec<InventoryChange>) -> Outcome {
        let now = server::current_tick();
        let k = self.known(&p);
        let busy = k.moved.is_some_and(|at| now.saturating_sub(at) < HANDS_OFF);
        if k.choice.inventory && !busy && changes.iter().any(|c| MAIN.contains(&(c.slot as usize)) && c.now.is_some()) {
            if let Err(e) = self.sort_inventory(&p) {
                warn!("the inventory of {} is not sorted: {e}", p.name);
            }
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, p: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        let press = self.panels.clicked(&p, menu, slot);
        self.pressed(&p, press);
        Outcome::Allow
    }

    fn on_menu_close(&mut self, p: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        self.panels.closed(&p, menu);
        Outcome::Allow
    }

    fn on_form_response(&mut self, p: Player, form: u32, response: FormResponse) -> Outcome {
        let press = self.panels.answered(&p, form, &response);
        self.pressed(&p, press);
        Outcome::Allow
    }
}
