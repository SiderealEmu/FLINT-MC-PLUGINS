//! The command, the item, and what the buttons set off.

use crate::screens::{self, Act, Answers, At, Shown};
use crate::tests::{self, All, Test};
use flint_plugin::prelude::*;
use flint_plugin::{data_dir, info, storage, warn};
use panels::{Panels, Press};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

const ITEM: &str = "testbench:tests";
const USE: &str = "testbench.use";
/// The tests run commands as the console, so this is for whoever may do anything.
const OWNER: u8 = 4;
/// How long after they join an operator gets the item, in ticks.
const GIVE_AFTER: u32 = 120;
/// Tests that run, by id, for a server that stops meanwhile.
const RUNNING: &str = "running/";

/// The game rule that has operators read in the chat what the console's commands did.
const FEEDBACK: &str = "send_command_feedback";
/// A function that switches it on again. What a function does is not told, and that it runs is
/// told before it does, so nobody reads of this either.
const LOUD: &str = "testbench:loud";

/// Runs commands without telling every operator in the chat of each, twenty times a second.
fn quietly<R>(commands: impl FnOnce() -> R) -> R {
    let loud = server::run_command(&format!("gamerule {FEEDBACK}")).iter().any(|l| l.contains("true"));
    if loud {
        server::run_command(&format!("gamerule {FEEDBACK} false"));
    }
    let r = commands();
    if loud {
        server::run_command(&format!("function {LOUD}"));
    }
    r
}

/// Where a test was started, and how it is ended.
#[derive(Clone, Serialize, Deserialize)]
struct Place {
    dimension: String,
    at: [i32; 3],
    stop: Vec<String>,
}

impl Place {
    fn run(&self, command: &str) -> Vec<String> {
        let [x, y, z] = self.at;
        // (Bedrock's own commands, such as this one, are none that `execute` can run.)
        if command.starts_with("camera ") {
            return server::run_command(command);
        }
        server::run_command(&format!("execute in {} positioned {} {y}.0 {} run {command}", self.dimension, f64::from(x) + 0.5, f64::from(z) + 0.5))
    }
    fn end(&self, id: &str) {
        quietly(|| self.stop.iter().for_each(|c| drop(self.run(c))));
        storage::delete(&format!("{RUNNING}{id}"));
    }
}

struct Run {
    place: Place,
    test: Test,
    ticks: u32,
}

struct Bench {
    panels: Panels,
    acts: HashMap<i32, Vec<(Press, Act)>>,
    /// Tests of other plugins, as `plugin:id`.
    told: BTreeMap<String, Test>,
    runs: BTreeMap<String, Run>,
    /// The last tick each player used the item: one click can arrive as several events.
    last_use: HashMap<i32, u64>,
    put_away: HashMap<u32, i32>,
    gifts: HashMap<u32, i32>,
    /// Tests that begin anew a moment after they were stopped, and for whom.
    again: HashMap<u32, (i32, String)>,
    /// The task that comes every tick while a test has something to do.
    clock: Option<u32>,
    settled: u32,
}

fn answers_key(p: &Player, id: &str) -> String {
    format!("answers/{}/{id}", p.uuid)
}

fn given(p: &Player, id: &str) -> Answers {
    storage::get(&answers_key(p, id)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Whether a player has had the item: 1, or 0 once they put it away.
fn item_key(p: &Player) -> String {
    format!("item/{}", p.uuid)
}

fn has(p: &Player) -> bool {
    server::inventory(p.id).iter().flatten().any(|i| i.id == ITEM)
}

fn give(p: &Player) -> bool {
    let item = ItemStack::new(ITEM, 1).lore("§7Hold it and use it to open the tests");
    let there = has(p) || (server::inventory(p.id).iter().take(36).any(Option::is_none) && p.give_stack(&item).is_ok());
    if there {
        let _ = storage::set(&item_key(p), 1);
    }
    there
}

/// One line for each answer in `results.jsonl`; the last one about a question counts.
fn note(p: &Player, id: &str, question: &str, answer: &str) {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let edition = if p.edition == Edition::Bedrock { "bedrock" } else { "java" };
    let line = serde_json::json!({"time": seconds, "test": id, "question": question, "answer": answer, "player": p.name, "edition": edition, "flint": server::get_server_info().version});
    info!("{} ({edition}) on {id}, {question}: {answer}", p.name);
    let file = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("results.jsonl"));
    if let Err(e) = file.and_then(|mut f| writeln!(f, "{line}")) {
        warn!("results.jsonl is not written: {e}");
    }
}

impl Bench {
    fn all(&self) -> All {
        tests::all(&data_dir().join("tests"), &self.told)
    }

    fn running(&self) -> Vec<String> {
        self.runs.keys().cloned().collect()
    }

    fn show(&mut self, p: &Player, at: &At) {
        let mut all = self.all();
        // One that runs stays as it was when it began.
        for (id, r) in &self.runs {
            all.tests.insert(id.clone(), r.test.clone());
        }
        let page = match at {
            At::List => None,
            At::Test(id) => all.tests.get(id).map(|t| screens::test(id, t, self.runs.contains_key(id), &given(p, id))),
            At::Ask(id, n) => all.tests.get(id).and_then(|t| screens::ask(id, t, *n, &given(p, id))),
            At::Answers(id) => all.tests.get(id).map(|t| screens::answers(id, t, &given(p, id))),
        };
        let Shown { panel, acts } = page.unwrap_or_else(|| screens::list(&all, &self.running()));
        match self.panels.show(p, panel) {
            Ok(()) => {
                self.acts.insert(p.id, acts);
            }
            Err(e) => p.send_message(&format!("§cThe tests do not open: {e}")),
        }
    }

    /// What the item opens: the question that is next, if a test waits for answers. (One that was
    /// stopped does not.)
    fn open(&mut self, p: &Player) {
        let waiting = storage::get(&format!("current/{}", p.uuid)).and_then(|id| {
            let test = self.runs.get(&id).map(|r| r.test.clone()).or_else(|| self.all().tests.remove(&id).filter(|t| !t.stays()))?;
            screens::open_question(&test, &given(p, &id)).map(|n| At::Ask(id, n))
        });
        let at = waiting.unwrap_or_else(|| match self.runs.keys().next() {
            Some(id) if self.runs.len() == 1 => At::Test(id.clone()),
            _ => At::List,
        });
        self.show(p, &at);
    }

    fn start(&mut self, p: &Player, id: &str) {
        let Some(test) = self.all().tests.remove(id) else {
            return p.send_message(&format!("§cThere is no test called {id}."));
        };
        // Flint runs a command of another plugin only after this call. So one in `stop` would clear
        // away what `start` builds now, if both ran in the same call.
        if self.stop(id) {
            self.again.insert(server::schedule(1, 0), (p.id, id.to_string()));
            return;
        }
        // A new round begins without answers. The old ones stay in the file.
        storage::delete(&answers_key(p, id));
        let _ = storage::set(&format!("current/{}", p.uuid), id);
        let l = &p.location;
        let place = Place { dimension: dims::id(l.dimension).to_string(), at: [l.x.floor() as i32, l.y.floor() as i32, l.z.floor() as i32], stop: test.stop.clone() };
        if test.stays() {
            // (First, so that a server that stops in the middle of it can still clear it away.)
            if let Err(e) = storage::set(&format!("{RUNNING}{id}"), serde_json::to_string(&place).unwrap_or_default()) {
                warn!("cannot note that {id} runs: {e}");
            }
        }
        info!("{} starts the test {id} at {:?} in {}", p.name, place.at, place.dimension);
        quietly(|| {
            for c in test.start.iter().filter(|c| !c.starts_with('/')) {
                place.run(c).iter().for_each(|said| info!("{id}: {said}"));
            }
        });
        for own in test.start.iter().filter_map(|c| c.strip_prefix('/')) {
            server::run_command_as(p.id, own);
        }
        p.send_message(&format!("§6{}§r is started.{}", test.name, if test.ask.is_empty() { "" } else { " Use the §eTests§r item again to answer." }));
        if test.stays() {
            self.runs.insert(id.to_string(), Run { place, test, ticks: 0 });
            self.wind();
        }
    }

    fn stop(&mut self, id: &str) -> bool {
        let Some(run) = self.runs.remove(id) else { return false };
        run.place.end(id);
        self.wind();
        true
    }

    /// The clock goes only while there is something for it to do.
    fn wind(&mut self) {
        let needed = self.runs.values().any(|r| !r.test.every.is_empty());
        match self.clock {
            None if needed => self.clock = Some(server::schedule(1, 1)),
            Some(task) if !needed => {
                server::cancel_task(task);
                self.clock = None;
            }
            _ => {}
        }
    }

    fn stop_all(&mut self) -> usize {
        let ids = self.running();
        ids.iter().filter(|id| self.stop(id)).count()
    }

    fn act(&mut self, p: &Player, act: Act) {
        match act {
            Act::Go(at) => self.show(p, &at),
            Act::Start(id) => {
                // What it shows takes the place of this screen.
                self.panels.close(p);
                self.start(p, &id);
            }
            Act::Stop(id) => {
                self.stop(&id);
                self.show(p, &At::Test(id));
            }
            Act::StopAll => {
                self.stop_all();
                self.show(p, &At::List);
            }
            Act::Answer(id, n, answer) => self.answer(p, id, n, answer),
            Act::Item => {
                self.panels.close(p);
                self.hand_out(p);
            }
        }
    }

    fn answer(&mut self, p: &Player, id: String, n: usize, answer: String) {
        let Some(test) = self.runs.get(&id).map(|r| r.test.clone()).or_else(|| self.all().tests.remove(&id)) else { return };
        let Some(q) = test.ask.get(n) else { return };
        let mut now = given(p, &id);
        now.insert(q.name.clone(), answer.clone());
        if let Err(e) = storage::set(&answers_key(p, &id), serde_json::to_string(&now).unwrap_or_default()) {
            p.send_message(&format!("§cThe answer is not saved: {e}"));
        }
        note(p, &id, &q.name, &answer);
        match screens::open_question(&test, &now) {
            Some(next) => self.show(p, &At::Ask(id, next)),
            None => self.show(p, &At::Test(id)),
        }
    }

    fn hand_out(&self, p: &Player) {
        p.send_message(match (has(p), give(p)) {
            (true, _) => "§7You have the Tests item already.",
            (_, true) => "§7Here is the §eTests§7 item. Hold it and use it.",
            _ => "§cYour inventory is full.",
        });
    }

    fn pressed(&mut self, p: &Player, press: Press) {
        if press == Press::Closed {
            self.acts.remove(&p.id);
            return;
        }
        let Some(act) = self.acts.get(&p.id).and_then(|acts| acts.iter().find(|a| a.0 == press)).map(|a| a.1.clone()) else {
            // A row that does nothing. A Bedrock form is gone then, so the list comes back.
            if p.edition == Edition::Bedrock && p.has_permission(USE) {
                self.show(p, &At::List);
            }
            return;
        };
        // The permission may be gone since the button was shown.
        if p.has_permission(USE) {
            self.act(p, act);
        } else {
            self.panels.close(p);
            p.send_message("§cThe tests are for operators.");
        }
    }
}

impl Plugin for Bench {
    fn info(info: PluginInfo) -> PluginInfo {
        info.named("Test Bench")
    }

    fn content() -> Content {
        panels::content(Content::new(), "testbench", &[])
            .world_file("testbench/function/loud.mcfunction", format!("gamerule {FEEDBACK} true\n"))
            .item(CustomItem::new("tests", "Tests", include_bytes!("../assets/tests.png")).max_stack(1))
    }

    fn enable() -> Result<Self, String> {
        worlds::storage(&[RUNNING]);
        permission::declare(USE, "Starting tests, which run commands as the console", OWNER)?;
        Command::new("tests").description("Tests to look at and answer").usage("/tests [item | run <test> | stop [test]]").permission(USE).register()?;
        if let Err(e) = std::fs::create_dir_all(data_dir().join("tests")) {
            warn!("there is no folder for tests: {e}");
        }
        Ok(Bench {
            panels: Panels::default(),
            acts: HashMap::new(),
            told: BTreeMap::new(),
            runs: BTreeMap::new(),
            last_use: HashMap::new(),
            put_away: HashMap::new(),
            gifts: HashMap::new(),
            again: HashMap::new(),
            clock: None,
            settled: server::schedule(20, 0),
        })
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let p = sender.player();
        match (&args[..], &p) {
            (["stop"], _) => server::reply(&format!("Tests stopped: {}", self.stop_all())),
            (["stop", id], _) => server::reply(&if self.stop(id) { format!("{id} is stopped") } else { format!("{id} does not run") }),
            (_, None) => server::reply("Players only, but for /tests stop"),
            ([], Some(p)) => self.show(p, &At::List),
            (["item"], Some(p)) => self.hand_out(p),
            (["run", id], Some(p)) => self.start(p, id),
            _ => server::reply("/tests [item | run <test> | stop [test]]"),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        Some(match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            [] | [_] => ["item", "run", "stop"].map(String::from).to_vec(),
            ["run", _] => self.all().tests.into_keys().collect(),
            ["stop", _] => self.running(),
            _ => Vec::new(),
        })
    }

    fn on_interact(&mut self, player: Player, _hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if item.is_none_or(|i| i.id != ITEM) || (!player.sneaking && block.is_some_and(|b| panels::answers_clicks(&server::get_block(b)))) {
            return Outcome::Allow;
        }
        let now = server::current_tick();
        if self.last_use.insert(player.id, now).is_none_or(|t| now - t >= 6) {
            if player.has_permission(USE) {
                self.open(&player);
            } else {
                player.send_message("§cThe tests are for operators.");
            }
        }
        Outcome::Cancel
    }

    fn on_drop_item(&mut self, player: Player, item: ItemStack) -> Outcome {
        if item.id != ITEM {
            return Outcome::Allow;
        }
        // It goes back into the inventory first, and is taken from there.
        self.put_away.insert(server::schedule(1, 0), player.id);
        Outcome::Cancel
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        self.gifts.insert(server::schedule(GIVE_AFTER, 0), player.id);
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        if storage::get(&item_key(&player)).as_deref() == Some("1") && player.has_permission(USE) {
            give(&player);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.panels.forget(player.id);
        self.acts.remove(&player.id);
        self.last_use.remove(&player.id);
        Outcome::Allow
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&player, form, &response) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        if let Some(press) = self.panels.clicked(&player, menu, slot) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        if let Some(press) = self.panels.closed(&player, menu) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, task: u32) -> Outcome {
        if self.clock == Some(task) {
            self.runs.values_mut().for_each(|r| r.ticks += 1);
            let due = || self.runs.values().flat_map(|r| r.test.every.iter().filter(|e| r.ticks.is_multiple_of(e.ticks)).flat_map(|e| &e.run).map(|c| (&r.place, c)));
            if due().next().is_some() {
                quietly(|| due().for_each(|(place, c)| drop(place.run(c))));
            }
        } else if task == self.settled {
            // What ran when the server or the plugin stopped is cleared away.
            for key in storage::keys(RUNNING) {
                let id = &key[RUNNING.len()..];
                match storage::get(&key).and_then(|t| serde_json::from_str::<Place>(&t).ok()) {
                    Some(place) if !self.runs.contains_key(id) => place.end(id),
                    Some(_) => {}
                    None => storage::delete(&key),
                }
            }
            server::publish("testbench:tests?", "");
        } else if let Some((player, id)) = self.again.remove(&task) {
            if let Some(p) = server::get_player(player) {
                self.start(&p, &id);
            }
        } else if let Some(p) = self.put_away.remove(&task).and_then(server::get_player) {
            for (n, slot) in server::inventory(p.id).iter().enumerate() {
                if slot.as_ref().is_some_and(|i| i.id == ITEM) {
                    let _ = server::set_slot(p.id, n as u8, None);
                }
            }
            let _ = storage::set(&item_key(&p), 0);
            p.send_message("§7The Tests item is put away. §e/tests item§7 brings it back.");
        } else if let Some(p) = self.gifts.remove(&task).and_then(server::get_player)
            && p.has_permission(USE)
            && storage::get(&item_key(&p)).is_none()
            && give(&p)
        {
            p.send_message("§7The §eTests§7 item in your inventory opens tests to look at and answer: hold it and use it. If you drop it, it is put away, and §e/tests item§7 brings it back.");
        }
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if topic == "testbench:test" {
            match tests::read(&payload) {
                Ok(t) if tests::plain_id(&t.id) => {
                    self.told.insert(format!("{from}:{}", t.id), t);
                }
                Ok(t) => warn!("a test {from} sent is not used: its id is {:?}", t.id),
                Err(e) => warn!("a test {from} sent is not used: {e}"),
            }
        }
        // (Never `Unhandled`: Flint would send this plugin no more messages.)
        Outcome::Allow
    }
}

flint_plugin::export!(Bench);
