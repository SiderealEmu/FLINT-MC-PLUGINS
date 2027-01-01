//! Encounters that belong to what the other plugins bring: a ghost on the galleon, somebody lost
//! in the hedge maze, a balloon beside one's airship. Each needs its plugin, or a place of it.

use super::thanks;
use crate::land::{along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

/// Somebody who is not quite there: they come and go in cold light.
fn haunt(s: &Stage, skin: &str, name: &str, at: Location) -> Who {
    let w = s.still(skin, name, at, NpcPose::Standing);
    s.dust("soul_fire_flame", &at.offset(0.0, 1.0, 0.0), 24, 0.3, 0.02);
    s.sound("particle.soul_escape", &at, 2.0, 0.8);
    w
}

fn unhaunt(s: &Stage, w: Who) {
    let l = s.place(w);
    s.dust("soul", &l.offset(0.0, 1.0, 0.0), 10, 0.3, 0.03);
    s.sound("particle.soul_escape", &l, 2.0, 0.6);
    s.remove(w);
}

// ---------- on the ghost galleon ----------

pub async fn muster(s: Stage) -> bool {
    let crail = haunt(&s, "crail", "Bosun Crail", s.at());
    s.holds(crail, "minecraft:soul_lantern");
    s.sound("block.bell.use", &s.at(), 2.5, 0.5);
    s.every(130, move |s| s.sound("block.wooden_trapdoor.open", &s.round(120.0, 9.0), 0.8, 0.5));
    if !s.hail(crail, &["You're late. Muster was at the bell.", "You there! On deck means on deck!"], 4.5, 1_100).await {
        return false;
    }
    s.say(crail, "When I call someone who isn't here, you answer aye for them. That's ship's custom.").await;
    let crew = [("sailor_a", "Pike", 125.0, "Aye. Who's that?"), ("sailor_b", "Little Sam", -125.0, "Is it still raining?"), ("sailor_c", "Cook", 175.0, "Got a pot on the stove.")];
    let mut here = Vec::new();
    for (skin, name, turn, line) in crew {
        let mut denied = 0;
        loop {
            match s.ask(crail, &format!("{name}?"), &["Aye.", "He's not here."]).await {
                Some(0) => break,
                Some(_) => {
                    denied += 1;
                    s.say(crail, if denied == 1 { "I know he's not here—hasn't been for a hundred years. Say it anyway." } else { "I can wait all night. Answer for him." }).await;
                    if denied == 3 {
                        s.say(crail, "Yeah... you're right. Nobody's coming back.").await;
                        unhaunt(&s, crail);
                        here.into_iter().for_each(|w| unhaunt(&s, w));
                        s.gift("soul_lantern", 1);
                        s.wait(60).await;
                        return true;
                    }
                }
                None => return true,
            }
        }
        // Whoever is answered for comes.
        let l = s.beside(turn, 3.2);
        let w = haunt(&s, skin, name, Location { yaw: facing(&l, &s.place(crail)), pitch: 0.0, ..l });
        s.wait(16).await;
        s.say(w, line).await;
        here.push(w);
    }
    // The last name on the list.
    let me = s.p().name.clone();
    s.sound("block.bell.resonate", &s.at(), 1.5, 0.5);
    let n = s.ask(crail, &format!("...{me}?"), &["Aye.", "I'm not part of your crew."]).await;
    match n {
        Some(0) => {
            let p = s.p().location;
            here.iter().chain([&crail]).for_each(|w| s.turn(*w, &p));
            s.wait(30).await;
            s.say(crail, &format!("Welcome aboard, {me}. All hands.")).await;
            s.sound("block.bell.use", &s.at(), 3.0, 0.6);
            s.sound("entity.elder_guardian.ambient", &p, 1.0, 0.6);
            s.feel("darkness", 5, 0);
            s.wait(40).await;
            here.iter().chain([&crail]).for_each(|w| unhaunt(&s, *w));
            s.give(ItemStack::new("minecraft:paper", 1).named("§bShip's Articles").lore(&format!("§7Signed: {me}")).lore("§7The ink looks a century old").components("{\"minecraft:enchantment_glint_override\":1b}"));
            s.feel("water_breathing", 900, 0);
            s.feel("dolphins_grace", 900, 0);
            s.gift("nautilus_shell", 3);
            s.gift("gold_ingot", 6);
            s.did("signed_on");
            s.learn(45);
            s.wait(50).await;
            s.hint("§7The sea looks after its own.");
        }
        Some(_) => {
            s.say(crail, "No... suppose you're still too warm for this crew.").await;
            s.say(here[1], "Let them go home, Bosun. At least one of us should.").await;
            here.iter().chain([&crail]).for_each(|w| unhaunt(&s, *w));
            s.gift("gold_ingot", 4);
            s.learn(25);
        }
        None => return true,
    }
    s.wait(60).await;
    true
}

// ---------- among graves ----------

pub async fn not_today(s: Stage) -> bool {
    let grave = s.at();
    let dirt = s.block("coarse_dirt", grave, [1.2, 0.18, 2.2]);
    s.block("mossy_cobblestone", grave.offset(0.0, 0.0, -1.35), [0.9, 1.0, 0.25]);
    s.words("§8E. Pettle\n§8Sorely missed", grave.offset(0.0, 1.15, -1.2), 0.6);
    let voice = s.grip("Mr. Pettle", grave, 1.5, 0.7);
    s.every(46, move |s| {
        if s.is_there(voice) {
            s.sound("block.wood.hit", &grave, 2.0, 0.6);
            s.dust("block{block_state:\"minecraft:coarse_dirt\"}", &grave.offset(0.0, 0.25, 0.0), 6, 0.4, 0.05);
        }
    });
    if !s.hail(voice, &["Hello? There's been a terrible mistake!", "Hey, I hear footsteps! I'm still alive down here!"], 4.5, 1_100).await {
        return false;
    }
    let mut asked = false;
    loop {
        match s.ask(voice, "Thank goodness! I only lay down for a quick nap and woke up nailed inside a box.", &["Hold tight, I'll dig you out.", "When did you lie down?", "Better stay put."]).await {
            Some(0) => break,
            Some(1) if !asked => {
                asked = true;
                s.say(voice, "Thursday—the week of the big flood.").await;
                s.say(voice, "Hello? Why'd you go quiet?").await;
            }
            Some(_) => {
                s.say(voice, "Stay put? Where else am I going to go?!").await;
                return true;
            }
            None => return true,
        }
    }
    s.hint("§7Hold §fsneak§7 beside the grave to dig");
    let mut dug = 0.0;
    let open = s
        .until(1_200, || {
            if s.p().sneaking && s.away(voice) < 4.0 {
                dug += 0.012;
                if s.now().is_multiple_of(10) {
                    s.sound("block.gravel.break", &grave, 1.0, 0.8);
                    s.dust("block{block_state:\"minecraft:coarse_dirt\"}", &grave.offset(0.0, 0.3, 0.0), 10, 0.5, 0.1);
                }
                s.gauge("Digging", dug);
            }
            dug >= 1.0
        })
        .await;
    if !open {
        s.say(voice, "Hey—did you leave?").await;
        return true;
    }
    s.remove(dirt);
    s.remove(voice);
    s.block("spruce_planks", grave, [0.9, 0.12, 2.0]);
    s.sound("block.wooden_door.open", &grave, 1.5, 0.6);
    let pettle = s.mob("minecraft:skeleton", "Mr. Pettle", Location { yaw: facing(&grave, &s.p().location), pitch: 0.0, ..grave }, "{NoAI:1b,Silent:1b,Invulnerable:1b,PersistenceRequired:1b,CustomName:{text:\"Mr. Pettle\"},CustomNameVisible:1b,equipment:{head:{id:\"minecraft:leather_helmet\",count:1,components:{\"minecraft:dyed_color\":2236962}}}}");
    s.wears(pettle, EquipmentSlot::MainHand, "");
    s.wait(24).await;
    s.say(pettle, "Fresh air! Oh, that breeze goes right through me.").await;
    match s.ask(pettle, "What's with the funny look?", &["Uh... look at your hands.", "Nothing, you look great."]).await {
        Some(0) => {
            s.wait(20).await;
            s.sound("entity.skeleton.ambient", &grave, 1.0, 0.8);
            s.say(pettle, "Oh.").await;
            s.say(pettle, "Well, that explains why everyone kept screaming.").await;
            s.wait(16).await;
            s.say(pettle, "Mind closing the lid back up? Feel a bit foolish now.").await;
            s.say(pettle, "Go ahead and take my watch—won't be needing it.").await;
            s.give(ItemStack::new("minecraft:clock", 1).named("§rMr. Pettle's Watch").lore("§7Still ticking away"));
            s.puff(pettle);
            s.block("coarse_dirt", grave, [1.2, 0.18, 2.2]);
            s.sound("block.gravel.place", &grave, 1.0, 0.7);
            s.gift("emerald", 4);
        }
        Some(_) => {
            s.say(pettle, "Feel great, too! Pretty sure I've lost weight.").await;
            s.say(pettle, "Wait till Agatha sees me walk through the door!").await;
            s.gift("gold_ingot", 5);
            let _ = server::merge_entity_data(pettle.0, "{NoAI:0b}");
            s.leave(pettle, 1.1);
            s.wait(90).await;
            s.sound("entity.villager.hurt", &s.round(180.0, 26.0), 3.0, 1.3);
        }
        None => {}
    }
    s.learn(25);
    s.wait(70).await;
    true
}

// ---------- at the inn ----------

/// What is told of somebody, for what they did. (It grows on the way to the inn.)
const TALES: [(&str, &str); 12] = [
    ("giant_woke", "So they march right up to a giant, punch him in the shin, and he apologizes!"),
    ("star_back", "Caught a falling star bare-handed and chucked it straight back into the sky!"),
    ("magpie", "Forty highway bandits, and they scared the whole gang straight into beet farming."),
    ("freed", "Chewed clean through a prison rope with their bare teeth!"),
    ("elsbeth_home", "Walked a ghost bride straight home and didn't look back once."),
    ("knight_of_the_egg", "Got knighted by a royal chicken on the open road—I swear I'm not making that part up."),
    ("fish_free", "Reeled in a fish the size of a cottage and threw it right back in."),
    ("cards", "Beat the piglin king at cards for his crown, then turned it down because it didn't fit."),
    ("knocker", "Made friends with the mine knockers underground and drank tea with them."),
    ("signed_on", "Signed onto a ghost ship's crew and still sails with them on Tuesdays."),
    ("odo_owes", "Sir Odo took down the Bristleback while they held his cape—held it real steady, though."),
    ("wick", "Got pickpocketed and told the kid to keep the loot for dinner."),
];

pub async fn tall_tales(s: Stage) -> bool {
    let barnaby = s.still("barnaby", "Old Barnaby", s.at(), NpcPose::Standing);
    s.holds(barnaby, "minecraft:honey_bottle");
    let ear = s.ground(&put(&s.at(), 1.5, 0.0, 0.6));
    let ear = s.still("listener", "Hettie", Location { yaw: facing(&ear, &s.at()), pitch: 0.0, ..ear }, NpcPose::Standing);
    let mut tales: Vec<&str> = TALES.iter().filter(|t| s.has_done(t.0)).map(|t| t.1).collect();
    let known = !tales.is_empty();
    if !known {
        tales.push("Word is there's a traveler on the road nine feet tall who eats a whole cow for breakfast.");
    }
    if !s.until(1_100, || s.away(barnaby) < 9.0).await {
        return false;
    }
    let first = tales.remove(s.below(tales.len()));
    s.say(barnaby, first).await;
    s.say(ear, "No way.").await;
    if !tales.is_empty() {
        let second = tales.remove(s.below(tales.len()));
        s.say(barnaby, second).await;
        s.say(ear, "You're making that up.").await;
    }
    s.turn(barnaby, &s.p().location);
    match s.ask(barnaby, "Hey stranger—you heard about this one?", &["That's not how it happened.", "Actually, it was even crazier.", "Never heard of them."]).await {
        Some(0) => {
            s.say(barnaby, "Oh, and I suppose you were there?").await;
            s.wait(24).await;
            s.turn(ear, &s.p().location);
            s.say(ear, "Barnaby... look at who you're talking to.").await;
            s.say(barnaby, "Wait—that's you? Thought you'd be taller. Still, thanks for the stories—next round's on me.").await;
            s.give(ItemStack::new("minecraft:honey_bottle", 3).named("§rBarnaby's Usual"));
            s.gift("emerald", 6);
        }
        Some(1) => {
            s.say(barnaby, "Ha! Knew it! Don't even tell me the details, I'll fill 'em in myself.").await;
            s.dust("happy_villager", &s.at().offset(0.0, 2.0, 0.0), 8, 0.5, 0.0);
            s.gift("emerald", 4);
            s.feel("luck", 900, 0);
        }
        Some(_) => {
            s.say(barnaby, "Never heard of 'em? Pull up a chair—they eat two cows a day!").await;
            s.say(ear, "You said one cow a minute ago.").await;
            s.say(barnaby, "That was before lunch!").await;
            s.gift("cooked_beef", 6);
        }
        None => return true,
    }
    s.learn(20);
    s.until(300, || s.away(barnaby) > 14.0).await;
    true
}

// ---------- in the hedge maze ----------

pub async fn day_nine(s: Stage) -> bool {
    s.reach(200.0);
    let percy = s.person("percy", "Percy", s.at());
    s.holds(percy, "minecraft:stick");
    if !s.hail(percy, &["Wait—do you know the way out?!", "Hello? Someone else is in here!"], 5.0, 1_300).await {
        return false;
    }
    match s.ask(percy, "Day nine in this maze. Tried the always-turn-left trick and somehow ended up back at the entrance twice.", &["Follow me.", "Honestly, I'm lost too."]).await {
        Some(0) => {}
        Some(_) => {
            s.say(percy, "Well, at least I've got company now. You lead, I'll follow.").await;
        }
        None => return true,
    }
    let start = s.at();
    let lines = ["I named that corner Geoffrey.", "Pretty sure we passed this bush already.", "Try left! Wait—no, right.", "Got hungry on day four and chewed on a hedge. Not great.", "If we don't make it out, tell my family I tried."];
    let (mut n, mut next, mut far_for) = (0, s.now() + 160, 0);
    let out = s
        .until(9_000, || {
            let p = s.p().location;
            if s.now().is_multiple_of(10) {
                let far = s.away(percy);
                if far > 3.0 {
                    s.go(percy, &p, 1.1);
                }
                far_for = if far > 11.0 { far_for + 1 } else { 0 };
                // He knows a hole in the hedge, as long as nobody looks.
                if far_for > 8 && !s.looks_at(&s.place(percy), 60.0) {
                    far_for = 0;
                    s.move_to(percy, s.round(180.0, 2.0));
                    s.sound("block.azalea_leaves.break", &p, 1.0, 1.0);
                }
            }
            if s.now() >= next && s.away(percy) < 12.0 {
                next = s.now() + 260;
                s.mutter(percy, lines[n % lines.len()]);
                n += 1;
            }
            flat(&p, &start) > 34.0 && s.away(percy) < 8.0
        })
        .await;
    if !out {
        return true;
    }
    s.stop(percy);
    s.say(percy, "Open sky! We actually made it out!").await;
    s.wait(16).await;
    s.say(percy, "Forgot how big the outside world is. Thanks a ton—here, take my map and compass.").await;
    s.give(ItemStack::new("minecraft:paper", 1).named("§rPercy's Maze Map").lore("§7Left, left, left,").lore("§7Geoffrey, left"));
    s.gift("emerald", 7);
    s.gift("compass", 1);
    s.learn(35);
    s.wait(24).await;
    s.say(percy, "Aw shoot—I left my hat back in there.").await;
    s.leave_to(percy, &start, 1.2);
    s.wait(60).await;
    true
}

// ---------- in a village ----------

pub async fn hear_ye(s: Stage) -> bool {
    let crier = s.still("crier", "The Crier", s.at(), NpcPose::Standing);
    s.holds(crier, "minecraft:bell");
    let news = ["Lost: one goat! Found: one goat! Still sorting out which is which!", "The baker apologizes for Tuesday's loaves!", "Reminder: the town well is definitely not haunted!", "Whoever borrowed the carpenter's ladder, please return it!", "Tonight's town meeting has been moved to tomorrow!"];
    let mut n = s.below(news.len());
    let mut next = s.now();
    let near = s
        .until(1_100, || {
            if s.now() >= next {
                next = s.now() + 150;
                s.sound("block.bell.use", &s.at(), 1.6, 1.2);
                s.swing(crier);
                s.shout(crier, news[n % news.len()]);
                n += 1;
            }
            s.away(crier) < 5.0
        })
        .await;
    if !near {
        return false;
    }
    let me = s.p();
    s.turn(crier, &me.location);
    s.wait(50).await;
    let friend = server::online_players().into_iter().find(|p| p.id != me.id).map_or("Gerald".to_string(), |p| p.name);
    let last = format!("Spread a rumor about {friend}.");
    let n = s.ask(crier, &format!("Slow news day—want me to announce your arrival, {}?", me.name), &["Make me sound heroic.", "Say I was never here.", &last]).await;
    s.sound("block.bell.use", &s.at(), 2.0, 1.2);
    s.swing(crier);
    match n {
        Some(0) => {
            let deed = match () {
                _ if s.has_done("star_back") => "Thrower of Stars",
                _ if s.has_done("knight_of_the_egg") => "Knight of the Egg",
                _ if s.has_done("giant_woke") => "Challenger of Giants",
                _ if s.has_done("elsbeth_home") => "Friend of the Departed",
                _ if s.has_done("magpie") => "Scourge of Bandits",
                _ => "Wiper of Boots",
            };
            s.shout(crier, &format!("Hear ye! {}, {deed}, has arrived in town!", me.name));
            s.sound("ui.toast.challenge_complete", &s.at(), 0.7, 1.1);
            s.feel("hero_of_the_village", 600, 0);
            s.wait(70).await;
            s.say(crier, "Should get you some nice discounts for the next ten minutes.").await;
        }
        Some(1) => {
            s.shout(crier, &format!("Notice: {} is definitely not in town! Nothing to see here!", me.name));
            s.wait(70).await;
            s.say(crier, "There—totally inconspicuous.").await;
            s.feel("invisibility", 60, 0);
            s.gift("emerald", 2);
        }
        Some(_) => {
            s.shout(crier, &format!("Breaking news: {friend} pours milk before cereal and never closes fence gates!"));
            if let Some(f) = server::online_players().into_iter().find(|p| p.name == friend && p.id != me.id) {
                f.send_message(&format!("§7A town crier just announced to a whole village that you pour milk before cereal. §8({} put them up to it.)", me.name));
            }
            s.wait(70).await;
            s.say(crier, "Oh, folks are going to remember that one for years.").await;
            s.gift("emerald", 3);
            s.gift("milk_bucket", 1);
        }
        None => return true,
    }
    s.learn(15);
    s.until(300, || s.away(crier) > 14.0).await;
    true
}

// ---------- at the fair ----------

pub async fn the_cards(s: Stage) -> bool {
    let table = s.on(0.0, 1.2);
    s.block("purple_wool", table, [1.5, 0.8, 1.5]);
    let zelda = s.still("fortune", "Madam Orsolya", s.at(), NpcPose::Standing);
    s.item("minecraft:ender_eye", table.offset(-0.55, 0.95, 0.45), 0.4, false);
    s.every(30, move |s| s.dust("enchant", &table.offset(0.0, 1.6, 0.0), 6, 0.5, 0.2));
    if !s.hail(zelda, &["Step closer—I knew you'd stop by.", "One emerald to see what's waiting down the road!"], 5.0, 1_100).await {
        return false;
    }
    match s.ask(zelda, "One emerald and I'll draw your fortune. Fair warning, the cards never miss.", &["Deal them.", "I'd rather be surprised."]).await {
        Some(0) if s.take("emerald", 1) => {}
        Some(0) => {
            s.say(zelda, "Short an emerald, huh? Come back when your pockets aren't empty.").await;
            return true;
        }
        Some(_) => {
            s.say(zelda, "Thought you might say that.").await;
            return true;
        }
        None => return true,
    }
    s.say(zelda, "Pick a card—don't overthink it.").await;
    let cards: Vec<(Who, Who)> = [-0.5, 0.0, 0.5]
        .into_iter()
        .map(|x| {
            let l = put(&table, x, 0.83, 0.1);
            s.sound("item.book.page_turn", &l, 1.0, 1.2);
            (s.item("minecraft:paper", Location { yaw: table.yaw, ..l }, 0.42, true), s.grip("A card", l, 0.42, 0.4))
        })
        .collect();
    let mut taken = None;
    s.events();
    s.until(700, || {
        for e in s.events() {
            if let Event::Click { on, .. } | Event::Blow { on, .. } = e {
                taken = cards.iter().position(|c| c.1 == on).or(taken);
            }
        }
        if s.now().is_multiple_of(60) {
            s.hint("§7Click one of the cards");
        }
        taken.is_some()
    })
    .await;
    let Some(n) = taken else { return true };
    // What it says is what comes next.
    let fate = s.foretell();
    let l = s.place(cards[n].0);
    for k in 0..8 {
        s.move_to(cards[n].0, Location { y: l.y + k as f64 * 0.12, ..l });
        s.wait(2).await;
    }
    s.sound("block.enchantment_table.use", &l, 1.2, 0.8);
    s.dust("witch", &l.offset(0.0, 1.0, 0.0), 20, 0.3, 0.0);
    let Some(fate) = fate else {
        s.say(zelda, "Huh, blank card. Either your future is wide open or I got sold a bad deck.").await;
        return true;
    };
    s.words(&format!("§d§o{}", fate.title), l.offset(0.0, 1.3, 0.0), 0.9);
    s.wait(30).await;
    s.say(zelda, &format!("\"{}.\" Interesting draw.", fate.title)).await;
    s.say(zelda, s.one(&["Act surprised when it happens.", "Watch the road ahead—and wear good boots.", "I won't spoil the ending for you."])).await;
    s.fated(fate.id);
    s.learn(15);
    s.until(300, || s.away(zelda) > 12.0).await;
    true
}

// ---------- by the sea ----------

pub async fn wife(s: Stage) -> bool {
    let philippa = s.person("philippa", "Philippa", s.at());
    s.holds(philippa, "minecraft:leather_boots");
    if !s.hail(philippa, &["Excuse me! Seen a sunburned guy drifting around out there?", "Hey! I'm looking for my husband—have you seen him?"], 5.0, 1_100).await {
        return false;
    }
    s.say(philippa, "His name's Cuthbert. Claimed he went to the Nether on business, which is funny because he's a florist.").await;
    match s.ask(philippa, "Any chance you've spotted him?", &["Floating on a raft with a sun umbrella.", "Yeah, working hard in the Nether.", "Haven't seen him."]).await {
        Some(0) => {
            s.say(philippa, "On a raft?!").await;
            s.wait(20).await;
            s.say(philippa, "Wait—is he doing alright? Wearing his sunhat?").await;
            s.wait(12).await;
            s.say(philippa, "Good, then let him stay out there. Quietest two weeks I've had in eleven years!").await;
            s.gift("emerald", 8);
            s.give(ItemStack::new("minecraft:leather_boots", 1).named("§rCuthbert's Spare Boots").lore("§7He'll want them whenever he comes ashore").enchant("minecraft:depth_strider", 2).enchant("minecraft:unbreaking", 2));
        }
        Some(1) => {
            s.say(philippa, "Uh-huh. In the Nether, with a beach towel.").await;
            s.say(philippa, "You're a loyal friend and a terrible liar. Here, have some cookies.").await;
            s.gift("cookie", 12);
            s.gift("emerald", 3);
        }
        Some(_) => {
            s.say(philippa, "Oh well. If you do run into him, tell him the roof and fence are already fixed.").await;
            s.wait(12).await;
            s.say(philippa, "Actually, never mind—let him feel useful when he gets back.").await;
            s.gift("cod", 4);
            s.gift("emerald", 3);
        }
        None => return true,
    }
    s.learn(20);
    s.until(300, || s.away(philippa) > 14.0).await;
    true
}

// ---------- in a sunken street ----------

pub async fn wet_floor(s: Stage) -> bool {
    let ina = haunt(&s, "ina", "Ina", s.at());
    s.holds(ina, "minecraft:wooden_hoe");
    let mut n = 0;
    s.every(24, move |s| {
        n += 1;
        if s.is_there(ina) && n % 5 != 0 {
            s.swing(ina);
            s.sound("item.brush.brushing.sand", &s.place(ina), 1.4, 0.8);
            s.dust("bubble", &s.place(ina).offset(0.0, 0.2, 0.0), 10, 0.5, 0.02);
        }
    });
    if !s.hail(ina, &["Watch the step, I just mopped!", "Wipe your boots before coming in!"], 5.0, 1_100).await {
        return false;
    }
    match s.ask(ina, "Dripping water all over the tiles—were you raised in a boat?", &["Sorry about that.", "We're at the bottom of the ocean.", "Need a hand?"]).await {
        Some(0) => s.say(ina, "At least you've got manners. Last visitor had a trident and zero respect for clean floors.").await,
        Some(1) => {
            s.wait(20).await;
            s.say(ina, "Oh... that explains the leak.").await;
            s.say(ina, "Told my husband it was worse than a damp basement.").await;
        }
        Some(_) => {
            s.say(ina, "Here, grab the other end—nice of you to offer.").await;
            s.feel("haste", 300, 0);
        }
        None => return true,
    }
    s.say(ina, "You look freezing. Take a thermos before you head back out.").await;
    s.give(ItemStack::new("minecraft:potion", 1).named("§rIna's Tea").lore("§7Ice cold, yet somehow refreshing").components("{\"minecraft:potion_contents\":{potion:\"minecraft:long_water_breathing\"}}"));
    s.gift("prismarine_crystals", 6);
    s.feel("water_breathing", 180, 0);
    if crate::plugin::runs("fathoms") {
        s.give(ItemStack::new("fathoms:pearl", 2));
    }
    s.learn(25);
    s.wait(30).await;
    s.say(ina, "And close the door on your way out—don't let the rain in.").await;
    s.wait(50).await;
    unhaunt(&s, ina);
    s.wait(30).await;
    true
}

// ---------- in the Nether's ruins ----------

pub async fn auditor(s: Stage) -> bool {
    let desk = s.on(0.0, 1.1);
    s.block("polished_blackstone", desk, [1.6, 0.8, 0.8]);
    let clerk = s.mob("minecraft:wither_skeleton", "The Auditor", s.at(), "{NoAI:1b,Silent:1b,Invulnerable:1b,PersistenceRequired:1b,CustomName:{text:\"The Auditor\"},CustomNameVisible:1b}");
    s.wears(clerk, EquipmentSlot::MainHand, "minecraft:feather");
    s.item("minecraft:writable_book", desk.offset(0.0, 0.83, 0.0), 0.6, true);
    s.every(70, move |s| s.sound("ui.cartography_table.take_result", &desk, 0.8, 0.9));
    if !s.hail(clerk, &["Next.", "Next in line, please."], 5.0, 1_100).await {
        return false;
    }
    s.say(clerk, "Closing out the ledger on this fortress—two hundred years overdue. Step up and don't smudge the ink.").await;
    // He has counted their pockets already.
    let mut bag: Vec<(String, u32)> = Vec::new();
    for i in server::inventory(s.p().id).into_iter().take(36).flatten() {
        match bag.iter_mut().find(|b| b.0 == i.id) {
            Some(b) => b.1 += i.count as u32,
            None => bag.push((i.id.clone(), i.count as u32)),
        }
    }
    let mut honest = 0;
    for k in 0..2 {
        if bag.is_empty() {
            s.say(clerk, "Declared goods: none. Cleanest zero I've recorded all century.").await;
            honest += 2 - k;
            break;
        }
        let (id, n) = bag.swap_remove(s.below(bag.len()));
        let name = crate::plugin::nice(&id).to_lowercase();
        let wrong = s.chance(0.5);
        let told = if wrong { n + 1 + s.below(3) as u32 } else { n };
        let pick = s.ask(clerk, &format!("{}: {name}. My ledger shows {told}. Accurate?", if k == 0 { "Line one" } else { "Line two" }), &["Yes, that's right.", "No, that's off.", "None of your business."]).await;
        match pick {
            Some(2) => {
                s.say(clerk, "It is literally my only business.").await;
            }
            Some(p @ (0 | 1)) if (p == 1) == wrong => {
                honest += 1;
                s.say(clerk, if wrong { "Good catch—testing your attention. Marked corrected." } else { "Verified. Rare to get an honest traveler down here." }).await;
            }
            Some(_) => {
                s.say(clerk, "Hold on, let me recount...").await;
                s.wait(20).await;
                s.say(clerk, &format!("Exact count is {n}. Do not fudge the audit.")).await;
            }
            None => return true,
        }
    }
    let hearts = s.p().health / 2.0;
    s.say(clerk, &format!("Final line: hearts remaining, {hearts:.0}. Take care of those.")).await;
    s.sound("block.anvil.land", &desk, 0.5, 1.6);
    if honest >= 2 {
        s.say(clerk, "It balances... after two hundred years, the ledger finally balances.").await;
        s.gift("gold_ingot", 9);
        if crate::plugin::runs("emberdeep") {
            s.give(ItemStack::new("emberdeep:ember_shard", 3));
        }
        s.gift("experience_bottle", 6);
        s.learn(35);
        s.wait(30).await;
        s.say(clerk, "Books are closed. I can finally clock out.").await;
        s.dust("ash", &s.at().offset(0.0, 1.0, 0.0), 90, 0.4, 0.02);
        s.sound("entity.skeleton.death", &s.at(), 1.0, 0.6);
        s.remove(clerk);
        s.gift("bone", 3);
    } else {
        s.say(clerk, "Discrepancy noted. I'll have to start the audit over from scratch. Next!").await;
        s.gift("gold_nugget", 5);
        s.learn(12);
    }
    s.wait(80).await;
    true
}

// ---------- in the End ----------

pub async fn one_missing(s: Stage) -> bool {
    let ilvane = s.still("ilvane", "Ilvane", s.at(), NpcPose::Standing);
    s.holds(ilvane, "minecraft:spyglass");
    let tube = s.on(1.3, 0.9);
    s.block("lightning_rod", tube, [1.0, 1.2, 1.0]);
    if !s.hail(ilvane, &["Nine thousand and ten... nine thousand and eleven... damn, lost count.", "Quiet, I'm trying to count!"], 5.0, 1_100).await {
        return false;
    }
    if s.has_done("star_back") {
        s.say(ilvane, "One of them was missing, then it just showed back up on Tuesday with a thumbprint on it.").await;
        s.say(ilvane, "Hold out your hand.").await;
        s.wait(30).await;
        s.say(ilvane, "Huh. Good on you for bringing it back.").await;
        s.gift("diamond", 3);
        s.gift("ender_pearl", 4);
    } else if s.has_done("star_kept") {
        s.say(ilvane, "There should be nine thousand and twelve up there. One's missing—fell into the Overworld somewhere.").await;
        s.say(ilvane, "Wait... what's that shining on your sleeve?").await;
        s.wait(20).await;
    } else {
        s.say(ilvane, "There should be nine thousand and twelve, and I'm short a few. Three of them keep darting out of sight whenever I look.").await;
    }
    if s.ask(ilvane, "Give me a hand? I'll point, you lock eyes on it and don't blink. They'll hold still if someone's watching them.", &["Sure.", "My neck already hurts."]).await != Some(0) {
        return true;
    }
    let mut caught = 0;
    for k in 0..3 {
        let p = s.p().location;
        let turn = [70.0, -100.0, 170.0][k] + s.unit() * 40.0;
        let up = 25.0 + s.unit() * 25.0;
        let far = 15.0;
        let star = Location { y: p.y + 1.6 + up.to_radians().tan() * far, ..along(&p, p.yaw as f64 + turn, far) };
        s.turn(ilvane, &star);
        s.swing(ilvane);
        s.mutter(ilvane, ["Up there! Quick!", "No, the other way!", "Behind you!"][k]);
        let mut held = 0;
        let seen = s
            .until(260, || {
                if s.now().is_multiple_of(4) {
                    s.dust("end_rod", &star, 5, 0.35, 0.01);
                    s.dust("firework", &star, 2, 0.2, 0.02);
                }
                if s.now().is_multiple_of(24) {
                    s.sound("block.amethyst_block.chime", &star, 3.0, 1.4);
                }
                held = if s.aims_at(&star) < 9.0 { held + 1 } else { 0 };
                if held > 0 {
                    s.gauge("Don't blink", held as f64 / 12.0);
                }
                held >= 12
            })
            .await;
        if seen {
            caught += 1;
            s.dust("flash{color:-1}", &star, 1, 0.0, 0.0);
            s.sound("entity.firework_rocket.twinkle", &p, 1.2, 1.2);
            s.mutter(ilvane, ["Got it—hold on, let me write that down.", "Nice! Counted.", "And that's the last one!"][k]);
        } else {
            s.mutter(ilvane, "Slipped behind the others again.");
        }
        s.wait(50).await;
    }
    if caught == 3 {
        s.say(ilvane, "Nine thousand and twelve. Every single one accounted for.").await;
        s.say(ilvane, "...Great, now I have to count the other side.").await;
        s.give(ItemStack::new("minecraft:spyglass", 1).named("§bIlvane's Spare Spyglass").lore("§7Nine thousand and twelve,").lore("§7if anyone asks").enchant("minecraft:unbreaking", 1));
        s.gift("chorus_fruit", 8);
        if crate::plugin::runs("lastlight") {
            s.give(ItemStack::new("lastlight:raw_star", 2));
        }
        s.feel("night_vision", 900, 0);
        s.learn(45);
    } else {
        s.say(ilvane, "Well, closer than yesterday. Back to the start. One, two, three...").await;
        s.gift("ender_pearl", 2);
        s.learn(8 + caught * 6);
    }
    s.until(300, || s.away(ilvane) > 14.0).await;
    true
}

// ---------- with Create ----------

pub async fn it_worked(s: Stage) -> bool {
    let m = s.at();
    s.block("copper_block", m, [1.5, 1.1, 1.1]);
    s.block("blast_furnace[facing=south,lit=true]", m.offset(0.0, 1.1, 0.0), [0.8; 3]);
    s.block("iron_bars", m.offset(0.95, 0.0, 0.0), [0.6, 1.5, 0.6]);
    s.block("lightning_rod", m.offset(-0.55, 1.1, 0.0), [0.9, 1.1, 0.9]);
    let cog = |id: &str, l: Location, size: f64| s.item(&format!("create:{id}"), Location { yaw: 0.0, pitch: 0.0, ..l }, size, true);
    let gears = [(cog("large_cogwheel", m.offset(-1.25, 0.75, 0.3), 1.3), m.offset(-1.25, 0.75, 0.3)), (cog("cogwheel", m.offset(-1.25, 1.35, 0.3), 0.8), m.offset(-1.25, 1.35, 0.3)), (cog("cogwheel", m.offset(1.2, 1.5, 0.0), 0.9), m.offset(1.2, 1.5, 0.0))];
    let speed = std::rc::Rc::new(std::cell::Cell::new(0.12f64));
    let turns = speed.clone();
    let mut a = 0.0f64;
    s.every(4, move |s| {
        a += turns.get() * 70.0;
        for (n, (g, l)) in gears.iter().enumerate() {
            if s.is_there(*g) {
                s.move_to(*g, Location { yaw: (a * if n % 2 == 0 { 1.0 } else { -1.6 }).rem_euclid(360.0) as f32, pitch: 0.0, ..*l });
            }
        }
        if s.now().is_multiple_of(16) {
            s.dust("campfire_cosy_smoke", &m.offset(0.0, 2.1, 0.0), 1 + (turns.get() * 4.0) as u32, 0.1, 0.04);
            s.sound("block.wooden_button.click_on", &m, 0.8, 0.6 + turns.get() as f32);
        }
    });
    let tilda = s.person("tilda", "Tilda Brack", s.on(-2.4, 1.6));
    s.wears(tilda, EquipmentSlot::MainHand, "create:wrench");
    if !s.hail(tilda, &["It worked yesterday, I swear!", "Hey, you! Know anything about steam pressure?"], 5.5, 1_100).await {
        return false;
    }
    s.say(tilda, "Six years of work and four hundred cogs. Runs on steam, does one job, and does it right.").await;
    if s.ask(tilda, "I need someone on the crank while I hold the lid down. Too slow and it stalls. Too fast and we lose our eyebrows.", &["I'll crank it.", "What does it actually do?", "I'd rather keep my eyebrows."]).await.is_none_or(|n| n == 2) {
        return true;
    }
    s.hint("§7Tap §fsneak§7 to crank. Keep the gauge in the green.");
    s.wait(50).await;
    let (mut full, mut down, mut good) = (0.25f64, s.p().sneaking, 0);
    let mut beat = 0u32;
    s.until(1_300, || {
        beat += 1;
        let now = s.p().sneaking;
        if now && !down && s.away(tilda) < 9.0 {
            full += 0.13;
            s.sound("block.chain.step", &m, 1.0, 0.7 + full as f32 * 0.6);
        }
        down = now;
        full = (full - 0.0075).max(0.0);
        speed.set(full * 0.8);
        let right = (0.5..0.78).contains(&full);
        good = if right { good + 1 } else { (good - 1).max(0) };
        if beat.is_multiple_of(2) {
            let n = (full.min(1.0) * 24.0) as usize;
            let bar: String = (0..24).map(|k| format!("§{}|", match (k < n, (12..19).contains(&k)) { (true, true) => "a", (true, false) => "e", (false, true) => "2", (false, false) => "8" })).collect();
            s.hint(&format!("§fSteam {bar}"));
        }
        if beat.is_multiple_of(75) {
            s.mutter(tilda, if right { "Right there! Hold it steady!" } else if full < 0.5 { "Pressure's dropping! Faster!" } else { "Ease off! Too fast, you're gonna blow the lid!" });
        }
        full >= 1.0 || good >= 110
    })
    .await;
    if good < 110 {
        if full >= 1.0 {
            s.shout(tilda, "Get down!");
            s.wait(10).await;
            s.sound("entity.generic.explode", &m, 2.0, 1.2);
            s.dust("explosion", &m.offset(0.0, 1.0, 0.0), 3, 0.6, 0.0);
            s.dust("campfire_cosy_smoke", &m.offset(0.0, 1.0, 0.0), 30, 0.8, 0.05);
            s.wait(40).await;
            s.say(tilda, "...Are my eyebrows still there?").await;
            s.say(tilda, "They're gone, aren't they.").await;
            s.gift("copper_ingot", 6);
        } else {
            s.say(tilda, "Lost pressure. That's fine. Totally fine. Only took six years.").await;
        }
        s.learn(12);
        return true;
    }
    speed.set(0.9);
    s.sound("block.beacon.activate", &m, 1.0, 1.6);
    s.say(tilda, "It's kicking in! Stand back and watch the slot!").await;
    for _ in 0..5 {
        s.sound("block.piston.extend", &m, 1.0, 1.4);
        s.wait(8).await;
    }
    s.sound("entity.experience_orb.pickup", &m, 1.5, 0.6);
    s.wait(16).await;
    let _ = server::drop_item(&ItemStack::new("minecraft:bread", 1).named("§rSlice of Toast").lore("§7Evenly browned on both sides"), s.on(0.0, 1.4).offset(0.0, 1.2, 0.0));
    s.say(tilda, "Toast.").await;
    s.wait(16).await;
    s.say(tilda, "Look at that! Evenly browned on both sides!").await;
    s.give(ItemStack::new("create:goggles", 1));
    s.give(ItemStack::new("create:bar_of_chocolate", 4));
    s.gift("emerald", 5);
    s.learn(35);
    s.until(300, || s.away(tilda) > 14.0).await;
    true
}

// ---------- with Skills ----------

const TRADES: [(&str, &str); 19] = [
    ("acrobatics", "Light on your feet. Hardly heard you walk up."), ("alchemy", "You smell like half a brewing stand and a burned sleeve."), ("archery", "One shoulder's broader than the other. Bow user."), ("axes", "Heavy hands, wide stance. You swing an axe."),
    ("crossbows", "You check every corner before stepping through. Crossbow."), ("excavation", "Still got half a hillside under your fingernails."), ("fishing", "You actually know how to stand still. Must do a lot of fishing."), ("herbalism", "You stepped right around that flower without looking down. Herbalist."),
    ("maces", "Always looking for high ground to jump from. Mace fighter, huh?"), ("mining", "You're squinting in plain daylight. Spend a lot of time underground?"), ("repair", "You've been staring at my broken belt buckle since you got here. You fix things."), ("salvage", "You're sizing up my gear for scrap, aren't you?"),
    ("smelting", "Singed knuckles. You spend your time around furnaces."), ("spears", "You keep everyone at arm's reach. Spear fighter."), ("swords", "Left foot forward when you stop. Swordsman."), ("taming", "Covered in fur. How many wolves are following you around?"),
    ("tridents", "Salt in your hair and calluses on your throwing hand. Trident."), ("unarmed", "No weapon on your belt, and you don't seem bothered. That's a warning sign."), ("woodcutting", "You were sizing up the timber on the walk over, weren't you?"),
];

pub async fn old_master(s: Stage) -> bool {
    let oren = s.person("oren", "Master Oren", s.at());
    s.holds(oren, "minecraft:stick");
    if !s.hail(oren, &["Your posture is terrible. Come over here.", "Hey. Stop slouching and get over here."], 5.0, 1_100).await {
        return false;
    }
    let uuid = s.p().uuid.clone();
    let level = |k: &str| server::ask("skills", "level", &format!("{uuid} {k}")).ok().flatten().and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(0);
    let best = TRADES.iter().map(|t| (level(t.0), t)).max_by_key(|t| t.0).filter(|t| t.0 > 0);
    let (skill, line) = best.map_or(("acrobatics", "Soft hands. Haven't trained much, have you? Fine—fewer bad habits to break."), |(_, t)| *t);
    s.say(oren, line).await;
    if s.ask(oren, "I'll teach you the one drill that matters. Do what I call out, the second I call it. Not a beat early.", &["Alright, I'm ready.", "No thanks, I'm good."]).await != Some(0) {
        return true;
    }
    s.say(oren, "Good. Stand still and don't move until I give the order.").await;
    let mut right = 0;
    for round in 0..7 {
        s.wait(24 + s.below(40) as u64).await;
        let what = s.below(5);
        let from = s.p().location;
        s.sound("block.wooden_button.click_on", &s.place(oren), 1.2, 1.2);
        s.mutter(oren, ["Crouch!", "Jump!", "Turn around!", "Don't move!", "Look up!"][what]);
        let time = 40 - round * 2;
        let mut moved = false;
        let done = s
            .until(time, || {
                let p = s.p();
                moved |= flat(&p.location, &from) > 0.25 || p.sneaking || p.location.y > from.y + 0.2;
                match what {
                    0 => p.sneaking,
                    1 => p.location.y > from.y + 0.25,
                    2 => (p.location.yaw - from.yaw + 540.0).rem_euclid(360.0) - 180.0 > 110.0 || (p.location.yaw - from.yaw + 540.0).rem_euclid(360.0) - 180.0 < -110.0,
                    4 => p.location.pitch < -45.0,
                    _ => moved,
                }
            })
            .await;
        if done != (what == 3) {
            right += 1;
            s.sound("entity.experience_orb.pickup", &from, 0.7, 0.8 + round as f32 * 0.1);
        } else {
            s.sound("entity.player.attack.weak", &from, 1.0, 0.7);
            s.swing(oren);
            s.mutter(oren, s.one(&["Too slow.", "Wrong.", "Did you even hear me?"]));
            s.wait(16).await;
        }
    }
    s.wait(20).await;
    if right >= 6 {
        s.say(oren, "Not bad.").await;
        s.say(oren, "Take the compliment—I don't hand them out often.").await;
    } else if right >= 3 {
        s.say(oren, "Sloppy, but you've got decent reflexes.").await;
    } else {
        s.say(oren, "I've trained fence posts with faster reactions. Come back when you're awake.").await;
    }
    if crate::plugin::runs("skills") && right > 0 {
        server::publish("skills:add_xp", &format!("{uuid} {skill} {}", right * 160));
        s.hint(&format!("§7You picked up a few pointers on §f{}§7.", crate::plugin::nice(skill).to_lowercase()));
    }
    s.learn(right * 4);
    s.leave(oren, 0.7);
    s.wait(60).await;
    true
}

// ---------- with Unique Mobs ----------

pub async fn bounty(s: Stage) -> bool {
    let vex = s.person("harrow", "Harrow", s.at());
    s.holds(vex, "minecraft:crossbow");
    if !s.hail(vex, &["Keep it down—stay low. Actually, just stay quiet.", "Watch it, you're stepping on his tracks."], 5.5, 1_100).await {
        return false;
    }
    let (kind, name) = [("butcher", "the Butcher"), ("plague_doctor", "the Plague Doctor"), ("gravedigger", "the Gravedigger"), ("riot_guard", "the Riot Guard")][s.below(4)];
    s.say(vex, &format!("I've been tracking {name} for three weeks across eight villages. He's just ahead, stopping to eat.")).await;
    match s.ask(vex, "He recognizes me on sight, so I can't walk straight in. You take the front, I'll flank from behind, and we split the bounty.", &["Deal. Let's go.", "Count me out."]).await {
        Some(0) => {}
        Some(_) => {
            s.say(vex, "Fair enough. No split for you, then.").await;
            return true;
        }
        None => return true,
    }
    s.reach(130.0);
    let back = facing(&s.at(), &s.p().location) as f64;
    let den = [180.0, 150.0, 210.0, 110.0, 250.0].into_iter().map(|t| along(&s.at(), back + t, 26.0)).find_map(|l| crate::land::ground(l.dimension, l.x.floor() as i32, l.z.floor() as i32).filter(|g| !g.wet && !g.built).map(|g| Location { y: g.y as f64 + 1.0, ..l })).unwrap_or(s.on(0.0, -12.0));
    let words = format!("{kind} 1 {} {:.1} {:.1} {:.1}", den.dimension.id(), den.x, den.y, den.z);
    let foe = match server::ask("uniquemobs", "crown", &words).ok().flatten().and_then(|u| server::entity_by_uuid(&u)) {
        Some(e) => s.adopt(e.id, name),
        None => s.foe("byways:robber", name, den),
    };
    s.leave_to(vex, &along(&den, back + 180.0, 12.0), 1.1);
    s.hint("§7Something is moving just ahead. It hasn't spotted you yet.");
    let won = s.beaten(&[foe], 4_800).await;
    if !won {
        return true;
    }
    s.wait(30).await;
    let l = s.round(150.0, 6.0);
    let vex = s.person("harrow", "Harrow", l);
    s.go(vex, &s.p().location, 1.2);
    s.until(200, || s.away(vex) < 3.5).await;
    s.stop(vex);
    s.say(vex, "Hey—I was right behind you. Got held up flanking. Way around the back.").await;
    match s.ask(vex, "Three weeks tracking him, and you just walked up and dropped him. Alright... fifty-fifty?", &["Split it.", "I did all the work.", "Keep the emeralds, you need them more."]).await {
        Some(0) => s.gift("emerald", 10),
        Some(1) => {
            s.say(vex, "Yeah, alright, fair point. Still putting myself in the story when I tell it at the tavern, though.").await;
            s.gift("emerald", 16);
        }
        Some(_) => {
            s.say(vex, "Come on, don't be generous when I'm running on no sleep. Here, take this instead.").await;
            s.give(ItemStack::new("minecraft:crossbow", 1).named("§rHarrow's Crossbow").lore("§7Strictly for flanking from the rear").enchant("minecraft:quick_charge", 3).enchant("minecraft:piercing", 3).enchant("minecraft:unbreaking", 2));
        }
        None => {}
    }
    s.learn(40);
    s.leave(vex, 1.0);
    s.wait(60).await;
    true
}

// ---------- with Saga ----------

pub async fn no_name(s: Stage) -> bool {
    let man = s.still("nameless", "", s.at(), NpcPose::Standing);
    s.holds(man, "minecraft:name_tag");
    let chapter = server::ask("saga", "chapter", &s.p().uuid).ok().flatten().and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(0);
    if !s.until(1_100, || s.away(man) < 5.0).await {
        return false;
    }
    s.turn(man, &s.p().location);
    s.say(man, "Sorry, this is going to sound weird, but do we know each other?").await;
    if chapter >= 11 {
        s.say(man, "Wait, don't tell me—it's actually coming back to me. Been piecing it together all morning.").await;
        s.wait(20).await;
        server::set_entity_name(man.0, Some("Alder"));
        s.sound("block.amethyst_block.resonate", &s.at(), 1.5, 1.2);
        s.dust("end_rod", &s.at().offset(0.0, 2.0, 0.0), 14, 0.3, 0.02);
        s.say(man, "Alder! My name is Alder! I've got a brother—no, two brothers!").await;
        s.gift("golden_apple", 2);
        s.gift("emerald", 6);
        s.learn(35);
        s.leave(man, 1.4);
        s.wait(70).await;
        return true;
    }
    let n = s.ask(man, "I know I had a name this morning, I've checked every pocket. Even have this name tag, and it's completely blank.", &["You look like a Thomas.", "You look like a Robin.", "I'll remember you either way."]).await;
    let name = match n {
        Some(0) => "Thomas",
        Some(1) => "Robin",
        Some(_) => "",
        None => return true,
    };
    if name.is_empty() {
        s.wait(20).await;
        s.say(man, "Yeah?").await;
        s.say(man, "Nobody's said that yet. Everyone else just tells me it'll come back eventually.").await;
        s.gift("name_tag", 1);
        s.gift("diamond", 1);
    } else {
        s.wait(16).await;
        s.say(man, &format!("{name}...")).await;
        s.say(man, &format!("{name}. Doesn't quite ring a bell, but it beats having nothing. Mind if I use it for now?")).await;
        server::set_entity_name(man.0, Some(name));
        s.sound("block.note_block.chime", &s.at(), 1.0, 1.2);
        s.gift("emerald", 5);
        s.gift("bread", 4);
    }
    s.learn(25);
    s.leave(man, 0.7);
    s.wait(90).await;
    if !name.is_empty() {
        s.hint(&format!("§7You can still hear him testing it out as he walks away: §f{name}, {name}, {name}."));
        s.wait(50).await;
    }
    true
}

// ---------- with Tidewright ----------

pub async fn periscope(s: Stage) -> bool {
    s.from_afar();
    s.reach(200.0);
    let deep = s.at().offset(0.0, -1.6, 0.0);
    let mast = s.block("cut_copper", deep, [0.35, 1.6, 0.35]);
    let eye = s.block("copper_block", deep.offset(0.0, 1.5, 0.0), [0.5, 0.45, 0.5]);
    let glass = s.block("light_blue_stained_glass", deep.offset(0.0, 1.55, 0.3), [0.36, 0.3, 0.2]);
    let mut up = 0.0f64;
    let mut a = s.unit() * 360.0;
    let l0 = s.at();
    // It comes up and goes once round the boat, looking at it all the while.
    let mut turned = 0.0;
    s.sound("entity.generic.splash", &l0, 1.5, 0.6);
    s.until(420, || {
        up = (up + 0.04).min(1.0);
        a += 1.1;
        turned += 1.1;
        let p = s.p().location;
        let at = along(&p, a, 6.5 + (1.0 - up) * 3.0);
        let y = l0.y - 1.6 + up * 1.3;
        let look = facing(&at, &p) as f64;
        s.move_to(mast, Location { y, yaw: 0.0, pitch: 0.0, ..at });
        s.move_to(eye, Location { y: y + 1.5, yaw: 0.0, pitch: 0.0, ..at });
        let g = along(&at, look, 0.28);
        s.move_to(glass, Location { y: y + 1.57, yaw: 0.0, pitch: 0.0, ..g });
        if s.now().is_multiple_of(8) {
            s.dust("splash", &Location { y: l0.y, ..at }, 5, 0.2, 0.05);
        }
        if s.now().is_multiple_of(60) {
            s.sound("block.copper.step", &at, 1.4, 0.7);
        }
        turned >= 330.0
    })
    .await;
    // And then the whole thing comes up beside them.
    let p = s.p().location;
    let hull = Location { y: l0.y, yaw: 0.0, pitch: 0.0, ..along(&p, a, 5.0) };
    [mast, eye, glass].iter().for_each(|w| s.remove(*w));
    s.shift(Location { yaw: facing(&hull, &p), ..hull });
    s.dust("splash", &hull, 90, 1.6, 0.3);
    s.sound("entity.player.splash.high_speed", &hull, 1.6, 0.6);
    s.block("exposed_cut_copper", hull.offset(0.0, -0.5, 0.0), [4.4, 0.7, 1.8]);
    s.block("copper_block", hull.offset(0.0, 0.2, 0.0), [1.4, 0.9, 1.3]);
    s.block("copper_trapdoor[half=bottom,open=true]", hull.offset(-0.7, 1.05, 0.0), [0.9; 3]);
    s.block("cut_copper", hull.offset(0.5, 1.1, 0.0), [0.3, 1.2, 0.3]);
    let captain = s.still("nemony", "Captain Nemony", Location { yaw: facing(&hull, &p), ..hull.offset(0.0, 0.35, 0.0) }, NpcPose::Standing);
    s.sound("block.copper_trapdoor.open", &hull, 1.4, 0.8);
    s.wait(24).await;
    let n = s.ask(captain, "Are you a whale?", &["Yes.", "No.", "Moo."]).await;
    match n {
        Some(0) => {
            s.shout(captain, "It says it's a whale! Log it, Finch! I told you they talked!");
            s.wait(50).await;
            s.say(captain, "Eleven weeks they've been telling me I was crazy down there.").await;
        }
        Some(1) => s.say(captain, "Course not. Never is. Put it down with the rest, Finch—still not a whale.").await,
        Some(_) => {
            s.wait(20).await;
            s.shout(captain, "Finch! It's a sea cow! Do we even have a page for sea cows?");
            s.wait(50).await;
        }
        None => return true,
    }
    let n = s.ask(captain, "You wouldn't happen to have any milk on you, would you? We packed everything else—even a piano—and forgot milk.", &["Here, take a bucket.", "Sorry, none on me."]).await;
    if n == Some(0) && s.take("milk_bucket", 1) {
        s.gift("bucket", 1);
        s.say(captain, "You have no idea how much this means. Three grown sailors are about to weep down there.").await;
        s.gift("nautilus_shell", 5);
        s.gift("gold_ingot", 6);
    } else {
        s.say(captain, "Black tea again, then. There's going to be a mutiny before sunset.").await;
        s.gift("nautilus_shell", 2);
    }
    if crate::plugin::runs("fathoms") {
        s.give(ItemStack::new("fathoms:pearl", 1));
    }
    s.gift("prismarine_crystals", 8);
    s.learn(30);
    s.say(captain, "Take her down! Not you, stay up here. Dive!").await;
    s.sound("block.copper_trapdoor.close", &hull, 1.4, 0.8);
    s.remove(captain);
    s.wait(6).await;
    s.clear();
    for _ in 0..8 {
        s.dust("splash", &hull, 40, 1.4, 0.2);
        s.dust("bubble_pop", &hull, 20, 1.2, 0.05);
        s.sound("block.bubble_column.upwards_inside", &hull, 1.5, 0.7);
        s.wait(8).await;
    }
    true
}

// ---------- with Skywright ----------

pub async fn which_way(s: Stage) -> bool {
    // It goes wherever the ship goes.
    s.reach(f64::INFINITY);
    s.from_afar();
    let p = s.p().location;
    let from = p.yaw as f64 + if s.chance(0.5) { 62.0 } else { -62.0 };
    let place = std::rc::Rc::new(std::cell::Cell::new((from, 34.0f64, 6.0f64)));
    let mut parts: Vec<(Who, [f64; 3])> = Vec::new();
    for (block, y, size) in [("red_wool", 3.4, [1.8, 0.8, 1.8]), ("white_wool", 4.1, [3.2, 1.0, 3.2]), ("red_wool", 5.0, [4.0, 1.3, 4.0]), ("white_wool", 6.2, [3.4, 1.0, 3.4]), ("red_wool", 7.1, [2.0, 0.6, 2.0])] {
        parts.push((s.block(block, p.offset(0.0, y, 0.0), size), [0.0, y, 0.0]));
    }
    parts.push((s.block("barrel[facing=up]", p, [1.3, 0.9, 1.3]), [0.0, -0.3, 0.0]));
    for (x, z) in [(-0.55, -0.55), (0.55, -0.55), (-0.55, 0.55), (0.55, 0.55)] {
        parts.push((s.block("iron_chain", p, [0.5, 2.9, 0.5]), [x, 0.6, z]));
    }
    parts.push((s.block("campfire[lit=true]", p, [0.5; 3]), [0.0, 2.5, 0.0]));
    let loft = s.still("loft", "Mr. Loft", p.offset(0.0, 6.0, 0.0), NpcPose::Standing);
    let at = place.clone();
    s.every(2, move |s| {
        let (turn, far, up) = at.get();
        let p = s.p().location;
        let l = along(&p, turn, far).offset(0.0, up + (s.now() as f64 * 0.06).sin() * 0.25, 0.0);
        for (w, [x, y, z]) in &parts {
            s.move_to(*w, Location { yaw: 0.0, pitch: 0.0, ..l.offset(*x, *y, *z) });
        }
        if s.is_there(loft) {
            s.move_to(loft, Location { yaw: facing(&l, &p), pitch: 0.0, ..l.offset(0.0, 0.1, 0.0) });
        }
    });
    s.shout(loft, "Hey! Over here! Excuse me!");
    s.sound("entity.breeze.idle_air", &p, 1.5, 0.7);
    // It drifts closer, until one can talk.
    while place.get().1 > 5.2 {
        let (t, far, up) = place.get();
        place.set((t, far - 0.16, (up - 0.05).max(0.2)));
        s.wait(2).await;
    }
    let n = s.ask(loft, "Which way is down?", &["Straight below you.", "Let some air out.", "Are you lost up here?"]).await;
    match n {
        Some(0) => {
            s.say(loft, "Tried that. Somehow I just keep going higher.").await;
            s.say(loft, "Nineteen days up here. I only climbed in to fix a weathervane.").await;
        }
        Some(1) => {}
        Some(_) => {
            s.say(loft, "Lost? I know exactly where I am—I'm right here, same basket for nineteen days.").await;
            s.say(loft, "It's the ground that won't stay put.").await;
        }
        None => {}
    }
    if n != Some(1) && s.ask(loft, "Is there a release valve or something? Nobody explained how to land it, they just yelled 'hold on'.", &["Try pulling the plug.", "Just enjoy the view."]).await == Some(1) {
        s.say(loft, "Oh, the view's great. Problem is I left the kettle on.").await;
        while place.get().1 < 40.0 {
            let (t, far, up) = place.get();
            place.set((t, far + 0.2, up + 0.1));
            s.wait(2).await;
        }
        s.learn(15);
        return true;
    }
    s.say(loft, "Wait, this big cork? I've been using it as a hat rack.").await;
    for i in [ItemStack::new("minecraft:phantom_membrane", 3), ItemStack::new("minecraft:firework_rocket", 12), ItemStack::new("minecraft:emerald", 6)] {
        s.give(i);
    }
    s.say(loft, "Here, take my supplies, I'll be home by dinn—").await;
    s.sound("entity.creeper.primed", &s.p().location, 1.4, 1.6);
    s.shout(loft, "Whoa—aaaaaaah!");
    let (t, far, up) = place.get();
    for k in 0..70 {
        let f = k as f64;
        place.set((t + f * 13.0, far + f * 0.32, up + (f * 0.55).sin() * 3.0 - f * 0.06));
        if k % 4 == 0 {
            let p = s.p().location;
            s.sound("entity.breeze.wind_burst", &p, 0.8, 1.6);
            s.dust("cloud", &s.place(loft), 14, 0.5, 0.1);
        }
        s.wait(2).await;
    }
    s.shout(loft, "Thanks anyway!");
    s.learn(25);
    s.wait(40).await;
    true
}

// ---------- with Waystones ----------

pub async fn queue(s: Stage) -> bool {
    let spot = s.at();
    let arrive = |s: &Stage, skin: &str, name: &str| {
        s.dust("reverse_portal", &spot.offset(0.0, 1.0, 0.0), 60, 0.3, 0.05);
        s.sound("entity.enderman.teleport", &spot, 1.0, 1.1);
        s.still(skin, name, Location { yaw: facing(&spot, &s.p().location), pitch: 0.0, ..spot }, NpcPose::Standing)
    };
    let gone = |s: &Stage, w: Who| {
        s.dust("portal", &spot.offset(0.0, 1.0, 0.0), 60, 0.3, 0.4);
        s.sound("entity.enderman.teleport", &spot, 1.0, 0.8);
        s.remove(w);
    };
    let mut man = arrive(&s, "edwin", "Edwin");
    s.wait(16).await;
    s.say(man, "Excuse me, there's a line here.").await;
    s.turn(man, &spot.offset(3.0, 0.0, 2.0));
    s.wait(16).await;
    s.say(man, "...Wait. This isn't Harrowgate.").await;
    gone(&s, man);
    s.wait(70).await;
    // And again, each time somewhat the worse for it.
    for (hat, line) in [("minecraft:turtle_helmet", "Is this—no. You again."), ("minecraft:carved_pumpkin", "Don't say a word."), ("minecraft:dragon_head", "I just want to go home.")] {
        if s.away(man) < f64::INFINITY || flat(&s.p().location, &spot) > 24.0 {
            return true;
        }
        man = arrive(&s, "edwin", "Edwin");
        s.wears(man, EquipmentSlot::Head, hat);
        s.wait(12).await;
        s.say(man, line).await;
        if hat != "minecraft:dragon_head" {
            gone(&s, man);
            s.wait(60).await;
        }
    }
    let n = s.ask(man, "I touch the stone, picture Harrowgate, and end up in a swamp or worse. What am I doing wrong?", &["Picture your front door.", "Harrowgate burned down.", "Ever tried walking?"]).await;
    match n {
        Some(0) => {
            s.say(man, "The front door... the green one by the road. Oh, that's way clearer.").await;
            s.say(man, "Here, take my spare scrolls. I'm done with teleporting for a while.").await;
        }
        Some(1) => {
            s.wait(20).await;
            s.say(man, "Wait, it did? When? ...Okay, that explains the ash and smoke earlier.").await;
            s.say(man, "Guess I'll try my sister's place instead. Thanks for telling me—take these.").await;
        }
        Some(_) => {
            s.say(man, "Walking?").await;
            s.wait(16).await;
            s.say(man, "On foot, all that way? How would I even know when I'm close?").await;
            s.say(man, "Take these. You're braver than I am.").await;
        }
        None => return true,
    }
    if crate::plugin::runs("waystones") {
        s.give(ItemStack::new("waystones:warp_scroll", 2));
    }
    s.gift("ender_pearl", 3);
    s.learn(20);
    gone(&s, man);
    s.wait(80).await;
    thanks(&s, false);
    s.hint("§7A small parcel drops out of thin air. A note reads: \"It was the door. —E.\"");
    s.wait(50).await;
    true
}
