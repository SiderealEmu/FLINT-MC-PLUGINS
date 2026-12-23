//! The item, the command and the clicks.

use crate::index::Index;
use crate::machines::{self, Made};
use crate::screens::{Act, Page, SLOTS, Shown, Side, Way, show};
use flint_plugin::prelude::*;
use std::collections::{BTreeMap, HashMap};

const BOOK: &str = "compendium:compendium";
const USE: &str = "compendium.use";
const TAKE: &str = "compendium.take";
/// How far back a player can go.
const TRAIL: usize = 50;
/// How soon after the start plugins are asked for their machines' recipes, in ticks.
const ASK_AFTER: u32 = 20;
const MOST_MADE: usize = 20_000;

/// The book in a player's hands.
struct Reading {
    menu: u32,
    page: Page,
    /// The pages before this one.
    trail: Vec<Page>,
    /// What is in the slots now, and what a click there does.
    slots: BTreeMap<u32, (ItemStack, Option<Act>)>,
}

pub struct Compendium {
    index: Index,
    /// What plugins' machines make, by plugin.
    made: BTreeMap<String, Vec<Made>>,
    reading: HashMap<i32, Reading>,
    /// Open search forms, and where the player was in the book.
    searching: HashMap<i32, (u32, Option<(Page, Vec<Page>)>)>,
    /// The last tick each player used the book: one click can arrive as several events.
    last_use: HashMap<i32, u64>,
    asks: u32,
}

/// Blocks that open or switch when clicked: the book in the hand waits for them.
fn answers_clicks(block: &str) -> bool {
    let b = block.split('[').next().unwrap_or("");
    [
        "chest", "barrel", "furnace", "smoker", "door", "gate", "button", "lever", "table", "anvil", "_bed", "shulker_box", "hopper", "dispenser", "dropper", "grindstone", "loom",
        "stonecutter", "beacon", "brewing_stand", "crafter", "lectern", "sign", "repeater", "comparator", "note_block", "jukebox", "bell", "cauldron", "composter", "shelf",
    ]
    .iter()
    .any(|s| b.contains(s))
}

impl Compendium {
    fn ways(&self, page: &Page) -> Vec<Way> {
        let Page::Item { id, side, .. } = page else { return Vec::new() };
        let own = |m: &&Made| match side {
            Side::Made => &m.makes,
            Side::Used => &m.takes,
        }
        .iter()
        .any(|t| t.ids.contains(id));
        let recipes = match side {
            Side::Made => server::recipes_for(id),
            Side::Used => server::recipes_using(id),
        };
        recipes.into_iter().map(Way::Recipe).chain(self.made.values().flatten().filter(own).cloned().map(Way::Machine)).collect()
    }

    fn may_take(player: &Player) -> bool {
        player.game_mode == GameMode::Creative && player.has_permission(TAKE)
    }

    /// Shows a player a page: in the menu they have open, or in a new one.
    fn turn_to(&mut self, player: &Player, page: Page, trail: Vec<Page>) {
        let Shown { slots } = show(&self.index, &page, &self.ways(&page), Self::may_take(player));
        if let Some(r) = self.reading.get_mut(&player.id) {
            for slot in 0..SLOTS as u32 {
                let (old, new) = (r.slots.get(&slot).map(|s| &s.0), slots.get(&slot).map(|s| &s.0));
                if old != new {
                    player.set_menu_item(slot, new);
                }
            }
            (r.page, r.trail, r.slots) = (page, trail, slots);
            return;
        }
        let menu = slots.iter().fold(ItemMenu::new("Compendium", (SLOTS / 9) as u8), |m, (slot, (s, _))| m.item(*slot, s.clone()));
        match panels::show_menu(player, &menu) {
            Ok(menu) => {
                self.reading.insert(player.id, Reading { menu, page, trail, slots });
            }
            Err(e) => player.send_message(&format!("§cThe book does not open: {e}")),
        }
    }

    /// Opens the book at its first page, or at what is asked for.
    fn open(&mut self, player: &Player, text: &str) {
        if !player.has_permission(USE) {
            player.send_message("§cYou may not use the Compendium here.");
            return;
        }
        self.reading.remove(&player.id);
        let text = text.trim();
        if text.is_empty() {
            self.turn_to(player, Page::Home, Vec::new());
        } else {
            self.find(player, text, vec![Page::Home]);
        }
    }

    /// Shows what a search finds: the item itself when there is only one.
    fn find(&mut self, player: &Player, text: &str, trail: Vec<Page>) {
        let page = match self.index.search(text)[..] {
            [only] => Page::Item { id: self.index.entries[only].id.clone(), side: Side::Made, nth: 0 },
            _ => Page::Found { text: text.to_string(), page: 0 },
        };
        self.turn_to(player, page, trail);
    }

    fn ask_search(&mut self, player: &Player) {
        let was = self.reading.remove(&player.id);
        let before = match was.as_ref().map(|r| &r.page) {
            Some(Page::Found { text, .. }) => text.clone(),
            _ => String::new(),
        };
        let form = Form::input("Compendium").text("Find an item (a plugin's name works too)", "Item name", &before).submit("Search");
        match panels::show_form(player, &form) {
            Ok(form) => {
                self.searching.insert(player.id, (form, was.map(|r| (r.page, r.trail))));
            }
            Err(e) => player.send_message(&format!("§cThe search does not open: {e}")),
        }
    }

    fn act(&mut self, player: &Player, act: Act) {
        let Some(r) = self.reading.get(&player.id) else { return };
        let (now, mut trail) = (r.page.clone(), r.trail.clone());
        match act {
            Act::Open(page) => {
                if page != now {
                    trail.push(now);
                    if trail.len() > TRAIL {
                        trail.remove(0);
                    }
                    self.turn_to(player, page, trail);
                }
            }
            Act::Turn(page) => self.turn_to(player, page, trail),
            Act::Back => {
                let page = trail.pop().unwrap_or(Page::Home);
                self.turn_to(player, page, trail);
            }
            Act::Home => self.turn_to(player, Page::Home, Vec::new()),
            Act::Search => self.ask_search(player),
            Act::Close => {
                self.reading.remove(&player.id);
                player.close_menu();
            }
            Act::Take(id, count) => {
                // (They may have left creative mode with the book open.)
                let now = server::get_player(player.id);
                if now.is_some_and(|p| Self::may_take(&p)) {
                    if let Err(e) = player.give(&id, count) {
                        player.send_message(&format!("§c{e}"));
                    }
                }
            }
        }
    }
}

impl Plugin for Compendium {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Compendium".into(), ..info }
    }

    fn content() -> Content {
        panels::content(Content::new(), "compendium", &[])
            .item(CustomItem::new("compendium", "Compendium", include_bytes!("../assets/compendium.png")).max_stack(1))
            .recipe(CustomRecipe::shapeless("compendium", &["minecraft:book", "minecraft:compass"]).makes(BOOK, 1))
    }

    fn enable() -> Result<Self, String> {
        flint_plugin::permission::declare(USE, "Look up items and recipes in the Compendium", 0)?;
        flint_plugin::permission::declare(TAKE, "Take items out of the Compendium in creative mode", 0)?;
        Command::new("compendium").alias("lookup").description("Look up an item and its recipes").usage("/compendium [item]").permission(USE).register()?;
        let plugins: Vec<(String, String)> = server::plugins().into_iter().map(|p| (p.id, p.name)).collect();
        let index = Index::new(server::items(), &plugins);
        flint_plugin::info!("{} items in {} categories", index.entries.len(), index.categories.len());
        Ok(Compendium {
            index,
            made: BTreeMap::new(),
            reading: HashMap::new(),
            searching: HashMap::new(),
            last_use: HashMap::new(),
            asks: server::schedule(ASK_AFTER, 0),
        })
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        if task == self.asks {
            self.made.clear();
            server::publish("compendium:recipes?", "");
        }
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if topic == "compendium:recipes" {
            let room = MOST_MADE.saturating_sub(self.made.values().map(Vec::len).sum());
            let mut bad = 0;
            let read: Vec<Made> = payload.lines().filter(|l| !l.is_empty()).filter_map(|l| machines::read(l).or_else(|| { bad += 1; None })).take(room).collect();
            if bad > 0 {
                flint_plugin::warn!("{bad} of {from}'s recipes cannot be read");
            }
            self.made.entry(from).or_default().extend(read);
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        match sender.player() {
            Some(p) => self.open(&p, &args.join(" ")),
            None => server::reply("Only players can read the Compendium"),
        }
        Outcome::Allow
    }

    fn on_interact(&mut self, player: Player, _hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if item.is_none_or(|i| i.id != BOOK) {
            return Outcome::Allow;
        }
        if block.is_some_and(|b| answers_clicks(&server::get_block(b)) && !player.sneaking) {
            return Outcome::Allow;
        }
        let now = server::current_tick();
        if self.last_use.insert(player.id, now).is_none_or(|t| now - t >= 6) {
            self.open(&player, "");
        }
        Outcome::Cancel
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        let act = self.reading.get(&player.id).filter(|r| r.menu == menu).and_then(|r| r.slots.get(&slot)?.1.clone());
        if let Some(act) = act {
            self.act(&player, act);
        }
        Outcome::Allow
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        if self.reading.get(&player.id).is_some_and(|r| r.menu == menu) {
            self.reading.remove(&player.id);
        }
        Outcome::Allow
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if self.searching.get(&player.id).is_none_or(|s| s.0 != form) {
            return Outcome::Allow;
        }
        let Some((_, was)) = self.searching.remove(&player.id) else { return Outcome::Allow };
        let (page, mut trail) = was.unwrap_or((Page::Home, Vec::new()));
        let text = match response {
            FormResponse::Values(v) => match v.first() {
                Some(FormValue::Text(t)) => t.trim().to_string(),
                _ => String::new(),
            },
            _ => String::new(),
        };
        if text.is_empty() {
            self.turn_to(&player, page, trail);
        } else {
            // (One search after another does not pile up.)
            if !matches!(page, Page::Found { .. }) {
                trail.push(page);
            }
            self.find(&player, &text, trail);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.reading.remove(&player.id);
        self.searching.remove(&player.id);
        self.last_use.remove(&player.id);
        Outcome::Allow
    }
}
