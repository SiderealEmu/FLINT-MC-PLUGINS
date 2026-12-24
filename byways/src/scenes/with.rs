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
    if !s.hail(crail, &["You're late. Muster was at the bell.", "You there! On deck means on DECK!"], 4.5, 1_100).await {
        return false;
    }
    s.say(crail, "When I call somebody who isn't here, you say aye for him. That's how it's always been done.").await;
    let crew = [("sailor_a", "Pike", 125.0, "Aye. Who's that?"), ("sailor_b", "Little Sam", -125.0, "Is it still raining?"), ("sailor_c", "Cook", 175.0, "I've a pot on.")];
    let mut here = Vec::new();
    for (skin, name, turn, line) in crew {
        let mut denied = 0;
        loop {
            match s.ask(crail, &format!("{name}?"), &["Aye.", "He's not here."]).await {
                Some(0) => break,
                Some(_) => {
                    denied += 1;
                    s.say(crail, if denied == 1 { "I know he's not here. He's not been here for a hundred years. SAY it." } else { "I'll stand here until you do. I've got the time." }).await;
                    if denied == 3 {
                        s.say(crail, "No. You're right. Nobody's coming, are they.").await;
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
    let me = s.p().name;
    s.sound("block.bell.resonate", &s.at(), 1.5, 0.5);
    let n = s.ask(crail, &format!("...{me}?"), &["Aye.", "I'm not one of yours."]).await;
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
            s.give(ItemStack::new("minecraft:paper", 1).named("§bShip's Articles").lore(&format!("§7Signed: {me}")).lore("§7The ink is older than you are").components("{\"minecraft:enchantment_glint_override\":1b}"));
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
            s.say(crail, "No. No, you're too warm.").await;
            s.say(here[1], "Let them go home, Bosun. One of us should.").await;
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
    if !s.hail(voice, &["Hello? There's been a mistake!", "I can hear walking! I'm not dead! I'm IN here!"], 4.5, 1_100).await {
        return false;
    }
    let mut asked = false;
    loop {
        match s.ask(voice, "Oh, thank heavens. I only sat down for a minute, and the next thing I know, there's a lid.", &["Hold on, I'll dig.", "When was this?", "You stay there."]).await {
            Some(0) => break,
            Some(1) if !asked => {
                asked = true;
                s.say(voice, "Thursday. The Thursday of the big flood.").await;
                s.say(voice, "Why have you gone quiet? People do keep going quiet.").await;
            }
            Some(_) => {
                s.say(voice, "Stay... where would I GO?").await;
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
        s.say(voice, "Have you stopped? You've stopped.").await;
        return true;
    }
    s.remove(dirt);
    s.remove(voice);
    s.block("spruce_planks", grave, [0.9, 0.12, 2.0]);
    s.sound("block.wooden_door.open", &grave, 1.5, 0.6);
    let pettle = s.mob("minecraft:skeleton", "Mr. Pettle", Location { yaw: facing(&grave, &s.p().location), pitch: 0.0, ..grave }, "{NoAI:1b,Silent:1b,Invulnerable:1b,PersistenceRequired:1b,CustomName:{text:\"Mr. Pettle\"},CustomNameVisible:1b,equipment:{head:{id:\"minecraft:leather_helmet\",count:1,components:{\"minecraft:dyed_color\":2236962}}}}");
    s.wears(pettle, EquipmentSlot::MainHand, "");
    s.wait(24).await;
    s.say(pettle, "AIR! Oh, that's lovely. That goes right through one.").await;
    match s.ask(pettle, "Why are you making that face?", &["Have you seen your hands?", "Nothing. You look well."]).await {
        Some(0) => {
            s.wait(20).await;
            s.sound("entity.skeleton.ambient", &grave, 1.0, 0.8);
            s.say(pettle, "Oh.").await;
            s.say(pettle, "Well, that explains the quiet.").await;
            s.wait(16).await;
            s.say(pettle, "Would you mind putting the lid back? I feel a bit silly now.").await;
            s.say(pettle, "Take my watch. It's stopped as well.").await;
            s.give(ItemStack::new("minecraft:clock", 1).named("§rMr. Pettle's Watch").lore("§7It shows the right time.").lore("§7He never noticed."));
            s.puff(pettle);
            s.block("coarse_dirt", grave, [1.2, 0.18, 2.2]);
            s.sound("block.gravel.place", &grave, 1.0, 0.7);
            s.gift("emerald", 4);
        }
        Some(_) => {
            s.say(pettle, "I FEEL well! I think I've lost weight.").await;
            s.say(pettle, "Wait until Agatha sees me. She'll drop the pan.").await;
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
    ("giant_woke", "So they walk up to the giant, and they PUNCH him. In the ankle. And he says sorry!"),
    ("star_back", "And they caught it, see, the star, one hand, and threw it back up. Too bright, they said."),
    ("magpie", "Forty robbers. FORTY. And they looked at them, just looked, and now they all grow beetroot."),
    ("freed", "They bit through the rope! With their own teeth! Or somebody's teeth!"),
    ("elsbeth_home", "Married a ghost, they did. Lovely service. Nobody turned round once."),
    ("knight_of_the_egg", "And then the chicken knighted them. I'm not making this bit up. This is the bit I'm NOT making up."),
    ("fish_free", "A fish the size of this room, and what do they do? They APOLOGISE to it."),
    ("cards", "Played the king of the piglins for his crown. Won. Didn't want it. Wrong size."),
    ("knocker", "They live under the hill now, with the knockers. Eat stones. Very polite about it."),
    ("signed_on", "Sails with the dead, that one. Every Tuesday. Takes sandwiches."),
    ("odo_owes", "It was Sir Odo who killed the beast. They only held his coat. But they held it WELL."),
    ("wick", "Lost a fortune to a pickpocket and thanked him for his time."),
];

pub async fn tall_tales(s: Stage) -> bool {
    let barnaby = s.still("barnaby", "Old Barnaby", s.at(), NpcPose::Standing);
    s.holds(barnaby, "minecraft:honey_bottle");
    let ear = s.ground(&put(&s.at(), 1.5, 0.0, 0.6));
    let ear = s.still("listener", "Hettie", Location { yaw: facing(&ear, &s.at()), pitch: 0.0, ..ear }, NpcPose::Standing);
    let mut tales: Vec<&str> = TALES.iter().filter(|t| s.has_done(t.0)).map(|t| t.1).collect();
    let known = !tales.is_empty();
    if !known {
        tales.push("There's somebody on the road these days. Nine feet tall. Or was it nine of them? Eats a cow a day.");
    }
    if !s.until(1_100, || s.away(barnaby) < 9.0).await {
        return false;
    }
    let first = tales.remove(s.below(tales.len()));
    s.say(barnaby, first).await;
    s.say(ear, "They never.").await;
    if !tales.is_empty() {
        let second = tales.remove(s.below(tales.len()));
        s.say(barnaby, second).await;
        s.say(ear, "Get away.").await;
    }
    s.turn(barnaby, &s.p().location);
    match s.ask(barnaby, "You've got a look on you. Have you heard this one?", &["That's not how it went.", "It was bigger than that.", "I never heard of them."]).await {
        Some(0) => {
            s.say(barnaby, "Oh, and you were THERE, were you?").await;
            s.wait(24).await;
            s.turn(ear, &s.p().location);
            s.say(ear, "Barnaby. Barnaby, look at the boots.").await;
            s.say(barnaby, "...I'd have made you taller. I'll make you taller.").await;
            s.say(barnaby, "Drink's on me. For the material.").await;
            s.give(ItemStack::new("minecraft:honey_bottle", 3).named("§rBarnaby's Usual"));
            s.gift("emerald", 6);
        }
        Some(1) => {
            s.say(barnaby, "See? SEE? They were there! How much bigger?").await;
            s.say(barnaby, "No, don't tell me. I'll know it when I say it.").await;
            s.dust("happy_villager", &s.at().offset(0.0, 2.0, 0.0), 8, 0.5, 0.0);
            s.gift("emerald", 4);
            s.feel("luck", 900, 0);
        }
        Some(_) => {
            s.say(barnaby, "Never HEARD of them? Sit down. No, sit. Two cows a day.").await;
            s.say(ear, "It was one cow.").await;
            s.say(barnaby, "It was one cow YESTERDAY.").await;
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
    if !s.hail(percy, &["Is that the way out? Are YOU the way out?", "I can hear somebody! Don't turn left!"], 5.0, 1_300).await {
        return false;
    }
    match s.ask(percy, "Day nine. I've got a system. Always left. I've met myself twice.", &["Follow me.", "I'm lost, too."]).await {
        Some(0) => {}
        Some(_) => {
            s.say(percy, "Then we'll be lost together. That's already much nicer.").await;
            s.say(percy, "You go in front. I'll do the worrying.").await;
        }
        None => return true,
    }
    let start = s.at();
    let lines = ["I named that corner. That's Geoffrey.", "We've been here. No, that's a different leaf.", "Left. LEFT! ...All right, right.", "I ate a hedge on day four. It's not bad.", "If I don't make it, tell them I nearly did."];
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
    s.say(percy, "Is that... all of it? The whole outside?").await;
    s.wait(16).await;
    s.say(percy, "It's a bit big, isn't it. I'd forgotten how much of it there was.").await;
    s.say(percy, "Here. My map. It's mostly Geoffrey.").await;
    s.give(ItemStack::new("minecraft:paper", 1).named("§rPercy's Map of the Maze").lore("§7Left, left, left, left,").lore("§7Geoffrey, left"));
    s.gift("emerald", 7);
    s.gift("compass", 1);
    s.learn(35);
    s.wait(24).await;
    s.say(percy, "Oh, no. I've left my hat in there.").await;
    s.leave_to(percy, &start, 1.2);
    s.wait(60).await;
    true
}

// ---------- in a village ----------

pub async fn hear_ye(s: Stage) -> bool {
    let crier = s.still("crier", "The Crier", s.at(), NpcPose::Standing);
    s.holds(crier, "minecraft:bell");
    let news = ["LOST: one goat! FOUND: one goat! The two parties have not yet spoken!", "The baker is SORRY about Tuesday! He knows what he DID!", "The well is NOT haunted! The well has asked me to SAY so!", "Whoever took the ladder! We know you are still UP there!", "The meeting about the meetings is POSTPONED!"];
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
    let last = format!("Something terrible about {friend}.");
    let n = s.ask(crier, &format!("And, arriving in our village... {}! What do you want it to say? It's a slow day."
        , me.name), &["Make it heroic.", "Say I was never here.", &last]).await;
    s.sound("block.bell.use", &s.at(), 2.0, 1.2);
    s.swing(crier);
    match n {
        Some(0) => {
            let deed = match () {
                _ if s.has_done("star_back") => "THROWER OF STARS",
                _ if s.has_done("knight_of_the_egg") => "KNIGHT OF THE EGG",
                _ if s.has_done("giant_woke") => "BOTHERER OF GIANTS",
                _ if s.has_done("elsbeth_home") => "FRIEND OF THE LATE",
                _ if s.has_done("magpie") => "RUIN OF ROBBERS",
                _ => "WIPER OF BOOTS",
            };
            s.shout(crier, &format!("BEHOLD! {}! {deed}! PAYER OF FULL PRICES!", me.name.to_uppercase()));
            s.sound("ui.toast.challenge_complete", &s.at(), 0.7, 1.1);
            s.feel("hero_of_the_village", 600, 0);
            s.wait(70).await;
            s.say(crier, "They'll be nice to you for ten minutes. That's about how long they can hold it.").await;
        }
        Some(1) => {
            s.shout(crier, &format!("{} is NOT here! NOBODY has seen {}! WALK ON!", me.name.to_uppercase(), me.name.to_uppercase()));
            s.wait(70).await;
            s.say(crier, "There. You'd never know.").await;
            s.feel("invisibility", 60, 0);
            s.gift("emerald", 2);
        }
        Some(_) => {
            s.shout(crier, &format!("{} PUTS THE MILK IN FIRST! {} HAS NEVER ONCE SHUT A GATE!", friend.to_uppercase(), friend.to_uppercase()));
            if let Some(f) = server::online_players().into_iter().find(|p| p.name == friend && p.id != me.id) {
                f.send_message(&format!("§7Somewhere far away a crier has just told a whole village that you put the milk in first. §8({} paid for it.)", me.name));
            }
            s.wait(70).await;
            s.say(crier, "Oh, they'll be talking about that for YEARS.").await;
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
    if !s.hail(zelda, &["You. Yes. I knew you'd turn round.", "One emerald! The future, or your emerald back! Not both!"], 5.0, 1_100).await {
        return false;
    }
    match s.ask(zelda, "One emerald, and I tell you what's coming to you. I should warn you, I'm never wrong. It's ruined every party.", &["Here.", "I'd rather not know."]).await {
        Some(0) if s.take("emerald", 1) => {}
        Some(0) => {
            s.say(zelda, "You haven't got one. I did know that. I was being polite.").await;
            return true;
        }
        Some(_) => {
            s.say(zelda, "That's what the cards said you'd say.").await;
            return true;
        }
        None => return true,
    }
    s.say(zelda, "Pick one. Don't think about it. You're thinking about it.").await;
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
            s.hint("§7Click on one of the cards");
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
        s.say(zelda, "It's blank. That's either very good, or I've bought cheap cards again.").await;
        return true;
    };
    s.words(&format!("§d§o{}", fate.title), l.offset(0.0, 1.3, 0.0), 0.9);
    s.wait(30).await;
    s.say(zelda, &format!("\"{}.\" Hm. I don't write them, I only turn them over.", fate.title)).await;
    s.say(zelda, s.one(&["When it happens, act surprised. They like it when you act surprised.", "Soon. On the road. Wear something you can run in.", "I'd tell you how it ends, but then you'd do it differently, and I'd have been wrong."])).await;
    s.fated(fate.id);
    s.learn(15);
    s.until(300, || s.away(zelda) > 12.0).await;
    true
}

// ---------- by the sea ----------

pub async fn wife(s: Stage) -> bool {
    let philippa = s.person("philippa", "Philippa", s.at());
    s.holds(philippa, "minecraft:leather_boots");
    if !s.hail(philippa, &["You! Have you seen a man? About this pink?", "Excuse me! I'm looking for a husband! A particular one!"], 5.0, 1_100).await {
        return false;
    }
    s.say(philippa, "He's called Cuthbert. He says he's in the Nether. On business. He's a florist.").await;
    match s.ask(philippa, "Well? Have you?", &["On a raft. With a parasol.", "In the Nether. Working hard.", "Never seen him."]).await {
        Some(0) => {
            s.say(philippa, "A RAFT?").await;
            s.wait(20).await;
            s.say(philippa, "Is he well? Is he wearing his hat?").await;
            s.wait(12).await;
            s.say(philippa, "Good. Then you never told me. It's the quietest fortnight I've had in eleven years.").await;
            s.gift("emerald", 8);
            s.give(ItemStack::new("minecraft:leather_boots", 1).named("§rCuthbert's Other Boots").lore("§7He'll want them, eventually").enchant("minecraft:depth_strider", 2).enchant("minecraft:unbreaking", 2));
        }
        Some(1) => {
            s.say(philippa, "Working hard. In the Nether. With a beach towel.").await;
            s.say(philippa, "You're a loyal friend and a terrible liar. Take a biscuit.").await;
            s.gift("cookie", 12);
            s.gift("emerald", 3);
        }
        Some(_) => {
            s.say(philippa, "No. Well. If you do, tell him the roof's fixed. And the fence. And tell him nothing burned down.").await;
            s.wait(12).await;
            s.say(philippa, "Actually, don't. He'll think he's not needed.").await;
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
            s.sound("block.sand.brush", &s.place(ina), 1.4, 0.8);
            s.dust("bubble", &s.place(ina).offset(0.0, 0.2, 0.0), 10, 0.5, 0.02);
        }
    });
    if !s.hail(ina, &["Mind the step! I've just done the floor!", "Feet! Wipe your FEET!"], 5.0, 1_100).await {
        return false;
    }
    match s.ask(ina, "Look at you, dripping everywhere. Were you raised in a boat?", &["Sorry.", "We are under water.", "Can I help?"]).await {
        Some(0) => s.say(ina, "Hm. Manners, at least. The last one had a trident and no manners at all.").await,
        Some(1) => {
            s.wait(20).await;
            s.say(ina, "Is THAT what it is.").await;
            s.say(ina, "I told him it was more than damp. Ninety years I've been telling him.").await;
        }
        Some(_) => {
            s.say(ina, "Hold this end. No, the... there. Do you know, nobody has ever asked.").await;
            s.feel("haste", 300, 0);
        }
        None => return true,
    }
    s.say(ina, "You're blue. You'll have a cup of something hot before you go anywhere.").await;
    s.give(ItemStack::new("minecraft:potion", 1).named("§rIna's Tea").lore("§7Stone cold, and somehow just right").components("{\"minecraft:potion_contents\":{potion:\"minecraft:long_water_breathing\"}}"));
    s.gift("prismarine_crystals", 6);
    s.feel("water_breathing", 180, 0);
    if crate::plugin::runs("fathoms") {
        s.give(ItemStack::new("fathoms:pearl", 2));
    }
    s.learn(25);
    s.wait(30).await;
    s.say(ina, "And shut the door behind you. You'll let the wet in.").await;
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
    if !s.hail(clerk, &["Next.", "NEXT, please."], 5.0, 1_100).await {
        return false;
    }
    s.say(clerk, "I am closing the books on this caravan. It is two hundred years late. Stand there. Do not touch the ink.").await;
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
            s.say(clerk, "Goods: none. Hm. Nothing at all. I don't often get to draw that line. It's a lovely line.").await;
            honest += 2 - k;
            break;
        }
        let (id, n) = bag.swap_remove(s.below(bag.len()));
        let name = crate::plugin::nice(&id).to_lowercase();
        let wrong = s.chance(0.5);
        let told = if wrong { n + 1 + s.below(3) as u32 } else { n };
        let pick = s.ask(clerk, &format!("{}: {name}. I have you down for {told}. Is that correct?", if k == 0 { "Item one" } else { "Item two" }), &["Correct.", "No, it's not.", "That's my business."]).await;
        match pick {
            Some(2) => {
                s.say(clerk, "It is precisely not your business. It is mine. That is what the hat was for.").await;
            }
            Some(p @ (0 | 1)) if (p == 1) == wrong => {
                honest += 1;
                s.say(clerk, if wrong { "...So it is. I made that mistake on purpose. Well done." } else { "Correct. You have no idea how rarely I get to say that." }).await;
            }
            Some(_) => {
                s.say(clerk, "One. Two. Three. I will count them all, you know. I have got nothing but time.").await;
                s.wait(20).await;
                s.say(clerk, &format!("{n}. It is {n}. Shame on you.")).await;
            }
            None => return true,
        }
    }
    let hearts = s.p().health / 2.0;
    s.say(clerk, &format!("Item three: hearts, {hearts:.0}. Do take care of those. They're hard to replace.")).await;
    s.sound("block.anvil.land", &desk, 0.5, 1.6);
    if honest >= 2 {
        s.say(clerk, "It tallies. It TALLIES. Two hundred years, and it... give me a moment.").await;
        s.gift("gold_ingot", 9);
        if crate::plugin::runs("emberdeep") {
            s.give(ItemStack::new("emberdeep:ember_shard", 3));
        }
        s.gift("experience_bottle", 6);
        s.learn(35);
        s.wait(30).await;
        s.say(clerk, "The books are closed. I believe I'll sit down.").await;
        s.dust("ash", &s.at().offset(0.0, 1.0, 0.0), 90, 0.4, 0.02);
        s.sound("entity.skeleton.death", &s.at(), 1.0, 0.6);
        s.remove(clerk);
        s.gift("bone", 3);
    } else {
        s.say(clerk, "There is a discrepancy. I shall have to start again. From the beginning. Next.").await;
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
    if !s.hail(ilvane, &["Nine thousand and ten. Nine thousand and eleven. Nine thousand and... bother.", "Shh! I'm counting!"], 5.0, 1_100).await {
        return false;
    }
    if s.has_done("star_back") {
        s.say(ilvane, "There was one missing. And then on Tuesday it came BACK. It's got a thumbprint on it.").await;
        s.say(ilvane, "Let me see your thumb.").await;
        s.wait(30).await;
        s.say(ilvane, "Oh, you lovely person.").await;
        s.gift("diamond", 3);
        s.gift("ender_pearl", 4);
    } else if s.has_done("star_kept") {
        s.say(ilvane, "There should be nine thousand and twelve. One's gone. Fell on the overworld somewhere.").await;
        s.say(ilvane, "...You've got something shiny on your sleeve.").await;
        s.wait(20).await;
    } else {
        s.say(ilvane, "There should be nine thousand and twelve. I'm short by one. Three of them keep hiding when I look.").await;
    }
    if s.ask(ilvane, "Help me. I'll point, and you look right at it and don't blink. They're shy, but they're vain.", &["All right.", "I've got a neck ache."]).await != Some(0) {
        return true;
    }
    let mut caught = 0;
    for k in 0..3 {
        let p = s.p().location;
        let turn = [70.0, -100.0, 170.0][k] + s.unit() * 40.0;
        let up = 25.0 + s.unit() * 25.0;
        let far = 15.0;
        let star = Location { y: p.y + 1.6 + (up as f64).to_radians().tan() * far, ..along(&p, p.yaw as f64 + turn, far) };
        s.turn(ilvane, &star);
        s.swing(ilvane);
        s.mutter(ilvane, ["There! Up there! Quick!", "Other way! OTHER way!", "Behind you! It's laughing!"][k]);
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
            s.mutter(ilvane, ["Got it! Write that down! No, I'll write it down.", "HA! Counted!", "And THAT one!"][k]);
        } else {
            s.mutter(ilvane, "It's gone behind the others. Cheeky.");
        }
        s.wait(50).await;
    }
    if caught == 3 {
        s.say(ilvane, "Nine thousand and twelve. It's all there. Everything's there!").await;
        s.say(ilvane, "...Now I have to do the other side.").await;
        s.give(ItemStack::new("minecraft:spyglass", 1).named("§bIlvane's Spare Eye").lore("§7Nine thousand and twelve,").lore("§7in case anybody asks").enchant("minecraft:unbreaking", 1));
        s.gift("chorus_fruit", 8);
        if crate::plugin::runs("lastlight") {
            s.give(ItemStack::new("lastlight:raw_star", 2));
        }
        s.feel("night_vision", 900, 0);
        s.learn(45);
    } else {
        s.say(ilvane, "Well. That's nearer than yesterday. One. Two. Three.").await;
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
    if !s.hail(tilda, &["It worked yesterday! I swear on my eyebrows!", "You! Do you know anything about pressure?"], 5.5, 1_100).await {
        return false;
    }
    s.say(tilda, "Six years. Four hundred cogs. It runs on steam, and it does ONE thing, and it does it perfectly.").await;
    if s.ask(tilda, "I need somebody on the crank while I hold the lid. Too slow, and it sulks. Too fast, and, well. Eyebrows.", &["I'll crank.", "What does it do?", "I like my eyebrows."]).await.is_none_or(|n| n == 2) {
        return true;
    }
    s.hint("§7Tap §fsneak§7 to crank. Keep it in the green.");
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
            s.mutter(tilda, if right { "Like that! Just like that! Don't breathe!" } else if full < 0.5 { "It's sulking! Faster!" } else { "Slower! SLOWER! Not the eyebrows!" });
        }
        full >= 1.0 || good >= 110
    })
    .await;
    if good < 110 {
        if full >= 1.0 {
            s.shout(tilda, "DOWN!");
            s.wait(10).await;
            s.sound("entity.generic.explode", &m, 2.0, 1.2);
            s.dust("explosion", &m.offset(0.0, 1.0, 0.0), 3, 0.6, 0.0);
            s.dust("campfire_cosy_smoke", &m.offset(0.0, 1.0, 0.0), 30, 0.8, 0.05);
            s.wait(40).await;
            s.say(tilda, "...Are they still there?").await;
            s.say(tilda, "They're not, are they.").await;
            s.gift("copper_ingot", 6);
        } else {
            s.say(tilda, "It's gone cold. No, no. It's fine. It's only six years.").await;
        }
        s.learn(12);
        return true;
    }
    speed.set(0.9);
    s.sound("block.beacon.activate", &m, 1.0, 1.6);
    s.say(tilda, "It's going. It's GOING! Stand back! Watch the slot!").await;
    for _ in 0..5 {
        s.sound("block.piston.extend", &m, 1.0, 1.4);
        s.wait(8).await;
    }
    s.sound("entity.experience_orb.pickup", &m, 1.5, 0.6);
    s.wait(16).await;
    let _ = server::drop_item(&ItemStack::new("minecraft:bread", 1).named("§rA Slice of Toast").lore("§7Perfectly even on both sides"), s.on(0.0, 1.4).offset(0.0, 1.2, 0.0));
    s.say(tilda, "Toast.").await;
    s.wait(16).await;
    s.say(tilda, "LOOK at it! BOTH sides!").await;
    s.give(ItemStack::new("create:goggles", 1));
    s.give(ItemStack::new("create:bar_of_chocolate", 4));
    s.gift("emerald", 5);
    s.learn(35);
    s.until(300, || s.away(tilda) > 14.0).await;
    true
}

// ---------- with Skills ----------

const TRADES: [(&str, &str); 19] = [
    ("acrobatics", "You land like a cat. I heard you not falling over."), ("alchemy", "You smell of three potions and one mistake."), ("archery", "One shoulder's bigger than the other. Archer."), ("axes", "You look at people as if they were logs. Axes."),
    ("crossbows", "You wait before you walk through a door. Crossbows."), ("excavation", "There's half a hill under your nails."), ("fishing", "You can stand still. That's rare. You fish."), ("herbalism", "You stepped round that flower. I saw it."),
    ("maces", "You jump before you hit things. Maces. Lord help us."), ("mining", "You squint in daylight. Miner."), ("repair", "You looked at my buckle and wanted to fix it."), ("salvage", "You looked at my buckle and wanted to take it apart."),
    ("smelting", "No hair on your knuckles. Furnaces."), ("spears", "You keep everybody at arm's length. Two arms' length. Spears."), ("swords", "You walk with your left foot first. Swords."), ("taming", "There's dog on you. All of you."),
    ("tridents", "Salt in the hair, and a grip like a crab. Tridents."), ("unarmed", "Nothing on your belt, and you're not worried. I am."), ("woodcutting", "You counted the trees on the way here. Don't deny it."),
];

pub async fn old_master(s: Stage) -> bool {
    let oren = s.person("oren", "Master Oren", s.at());
    s.holds(oren, "minecraft:stick");
    if !s.hail(oren, &["You walk badly. Come here.", "You. With the shoulders. Stop slouching."], 5.0, 1_100).await {
        return false;
    }
    let uuid = s.p().uuid;
    let level = |k: &str| server::ask("skills", "level", &format!("{uuid} {k}")).ok().flatten().and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(0);
    let best = TRADES.iter().map(|t| (level(t.0), t)).max_by_key(|t| t.0).filter(|t| t.0 > 0);
    let (skill, line) = best.map_or(("acrobatics", "Hands like a duke. You've never done a day's work, have you? Good. Nothing to unlearn."), |(_, t)| *t);
    s.say(oren, line).await;
    if s.ask(oren, "I'll teach you one thing. The only thing. Do as I say, when I say it. No sooner.", &["Yes, Master.", "I'm fine as I am."]).await != Some(0) {
        return true;
    }
    s.say(oren, "Good. Stand there. Do NOTHING until I speak.").await;
    let mut right = 0;
    for round in 0..7 {
        s.wait(24 + s.below(40) as u64).await;
        let what = s.below(5);
        let from = s.p().location;
        s.sound("block.wooden_button.click_on", &s.place(oren), 1.2, 1.2);
        s.mutter(oren, ["Down!", "Jump!", "Behind you!", "Don't move!", "Look up!"][what]);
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
            s.mutter(oren, s.one(&["Slow.", "No.", "I said it out loud. You were there."]));
            s.wait(16).await;
        }
    }
    s.wait(20).await;
    if right >= 6 {
        s.say(oren, "Hm.").await;
        s.say(oren, "That was a compliment. I don't do them often. Don't look at me like that.").await;
    } else if right >= 3 {
        s.say(oren, "You listen like a goat. But goats get up mountains.").await;
    } else {
        s.say(oren, "I've had fence posts that listened better. Come back when you've met one.").await;
    }
    if crate::plugin::runs("skills") && right > 0 {
        server::publish("skills:add_xp", &format!("{uuid} {skill} {}", right * 160));
        s.hint(&format!("§7You have learned something about §f{}", crate::plugin::nice(skill).to_lowercase()));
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
    if !s.hail(vex, &["Quiet. Get down. No, you can stay up. Just quiet.", "You're standing on his tracks."], 5.5, 1_100).await {
        return false;
    }
    let (kind, name) = [("butcher", "the Butcher"), ("plague_doctor", "the Plague Doctor"), ("gravedigger", "the Gravedigger"), ("riot_guard", "the Riot Guard")][s.below(4)];
    s.say(vex, &format!("I've been after {name} for three weeks. Eight villages. He's over there. He's EATING.")).await;
    match s.ask(vex, "He knows my face. He doesn't know yours. You go in the front, I go in the back, we split it.", &["Let's go.", "Not a chance."]).await {
        Some(0) => {}
        Some(_) => {
            s.say(vex, "Smart. Smart people don't get split anything, though.").await;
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
    s.hint(&format!("§7Something moves over there. It has not seen you yet."));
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
    s.say(vex, "I was just coming. I was in the back. I was VERY far in the back.").await;
    match s.ask(vex, "Three weeks. And you just... hit him. All right. Half?", &["Half.", "I did it all!", "Keep it. You need it more."]).await {
        Some(0) => s.gift("emerald", 10),
        Some(1) => {
            s.say(vex, "You did. You did do that. Fine. But I'm telling it with me in it.").await;
            s.gift("emerald", 16);
        }
        Some(_) => {
            s.say(vex, "Don't. Don't be nice, I've had no sleep.").await;
            s.give(ItemStack::new("minecraft:crossbow", 1).named("§rHarrow's Crossbow").lore("§7Never once fired at the front").enchant("minecraft:quick_charge", 3).enchant("minecraft:piercing", 3).enchant("minecraft:unbreaking", 2));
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
    s.say(man, "Sorry. This is going to sound strange. Do we know each other?").await;
    if chapter >= 11 {
        s.say(man, "No, don't tell me! It's coming. It's been coming back all morning, a letter at a time.").await;
        s.wait(20).await;
        server::set_entity_name(man.0, Some("Alder"));
        s.sound("block.amethyst_block.resonate", &s.at(), 1.5, 1.2);
        s.dust("end_rod", &s.at().offset(0.0, 2.0, 0.0), 14, 0.3, 0.02);
        s.say(man, "ALDER! It's Alder! I've got a brother! I've got TWO brothers!").await;
        s.gift("golden_apple", 2);
        s.gift("emerald", 6);
        s.learn(35);
        s.leave(man, 1.4);
        s.wait(70).await;
        return true;
    }
    let n = s.ask(man, "I had a name this morning. I've checked my pockets. There's a tag here, and it's just... it's empty.", &["You look like a Thomas.", "You look like a Robin.", "I'll remember you without one."]).await;
    let name = match n {
        Some(0) => "Thomas",
        Some(1) => "Robin",
        Some(_) => "",
        None => return true,
    };
    if name.is_empty() {
        s.wait(20).await;
        s.say(man, "Will you?").await;
        s.say(man, "Nobody's said that yet. They all say it'll turn up.").await;
        s.gift("name_tag", 1);
        s.gift("diamond", 1);
    } else {
        s.wait(16).await;
        s.say(man, &format!("{name}.")).await;
        s.say(man, &format!("{name}. {name}? {name}! ...No. But it's warmer than nothing. Can I borrow it?")).await;
        server::set_entity_name(man.0, Some(name));
        s.sound("block.note_block.chime", &s.at(), 1.0, 1.2);
        s.gift("emerald", 5);
        s.gift("bread", 4);
    }
    s.learn(25);
    s.leave(man, 0.7);
    s.wait(90).await;
    if !name.is_empty() {
        s.hint(&format!("§7You can hear him for a while, saying it over and over: §f{name}, {name}, {name}."));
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
            s.shout(captain, "HE SAYS HE'S A WHALE! WRITE IT DOWN! I TOLD YOU!");
            s.wait(50).await;
            s.say(captain, "Eleven weeks they've been laughing at me down there.").await;
        }
        Some(1) => s.say(captain, "No. No, they never are. Eleven weeks. Put it with the others, Finch: not a whale.").await,
        Some(_) => {
            s.wait(20).await;
            s.shout(captain, "FINCH! ...IT'S A SEA COW! WE DON'T HAVE A PAGE FOR SEA COWS!");
            s.wait(50).await;
        }
        None => return true,
    }
    let n = s.ask(captain, "You haven't got any milk, have you? We've got everything else. We've got a PIANO.", &["Here, a bucket.", "No, sorry."]).await;
    if n == Some(0) && s.take("milk_bucket", 1) {
        s.gift("bucket", 1);
        s.say(captain, "Oh, you've no idea. Three grown men are going to cry down there.").await;
        s.gift("nautilus_shell", 5);
        s.gift("gold_ingot", 6);
    } else {
        s.say(captain, "Black tea it is, then. Again. There'll be a mutiny.").await;
        s.gift("nautilus_shell", 2);
    }
    if crate::plugin::runs("fathoms") {
        s.give(ItemStack::new("fathoms:pearl", 1));
    }
    s.gift("prismarine_crystals", 8);
    s.learn(30);
    s.say(captain, "DIVE! Not you. You stay there. DIVE!").await;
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
    s.shout(loft, "AHOY! AHOY THERE! EXCUSE ME!");
    s.sound("entity.breeze.idle_air", &p, 1.5, 0.7);
    // It drifts closer, until one can talk.
    while place.get().1 > 5.2 {
        let (t, far, up) = place.get();
        place.set((t, far - 0.16, (up - 0.05).max(0.2)));
        s.wait(2).await;
    }
    let n = s.ask(loft, "Which way is down?", &["Down.", "Let some air out.", "Why, are you lost?"]).await;
    match n {
        Some(0) => {
            s.say(loft, "Yes, I've TRIED that way. It's always further.").await;
            s.say(loft, "Nineteen days. I only went up to fix the weathercock.").await;
        }
        Some(1) => {}
        Some(_) => {
            s.say(loft, "Lost? I know EXACTLY where I am. I'm here. I've been here for nineteen days.").await;
            s.say(loft, "It's everything else that keeps moving.").await;
        }
        None => {}
    }
    if n != Some(1) && s.ask(loft, "Is there something one does? A lever? They never said, they only said 'hold on'.", &["Try the cork.", "Enjoy the view."]).await == Some(1) {
        s.say(loft, "I have been. It's very good. It's just that I've left the kettle on.").await;
        while place.get().1 < 40.0 {
            let (t, far, up) = place.get();
            place.set((t, far + 0.2, up + 0.1));
            s.wait(2).await;
        }
        s.learn(15);
        return true;
    }
    s.say(loft, "Oh, THIS one? The big cork? I've been keeping my hat on it.").await;
    for i in [ItemStack::new("minecraft:phantom_membrane", 3), ItemStack::new("minecraft:firework_rocket", 12), ItemStack::new("minecraft:emerald", 6)] {
        s.give(i);
    }
    s.say(loft, "Have my lunch, I'll be home for supp").await;
    s.sound("entity.creeper.primed", &s.p().location, 1.4, 1.6);
    s.shout(loft, "AAAAAAAAAA");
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
    s.shout(loft, "THANK YOUUUUU");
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
    s.say(man, "Excuse me. There IS a queue.").await;
    s.turn(man, &spot.offset(3.0, 0.0, 2.0));
    s.wait(16).await;
    s.say(man, "...This isn't Harrowgate.").await;
    gone(&s, man);
    s.wait(70).await;
    // And again, each time somewhat the worse for it.
    for (hat, line) in [("minecraft:turtle_helmet", "Is THIS... no. It's you again."), ("minecraft:carved_pumpkin", "Don't. Don't say anything."), ("minecraft:dragon_head", "I'd like to go HOME now.")] {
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
    let n = s.ask(man, "I touch it, I think of Harrowgate, and I end up in a swamp. What am I doing wrong?", &["Think of the front door.", "Harrowgate burned down.", "Have you tried walking?"]).await;
    match n {
        Some(0) => {
            s.say(man, "The front door. The green one. With the... oh. Oh, that's MUCH clearer.").await;
            s.say(man, "Have my spares. I'm never doing this again.").await;
        }
        Some(1) => {
            s.wait(20).await;
            s.say(man, "Did it? When? ...That explains the last place. I thought it was the season.").await;
            s.say(man, "I'll go to my sister's. She's got a stone right by the... thank you. Take these.").await;
        }
        Some(_) => {
            s.say(man, "Walking.").await;
            s.wait(16).await;
            s.say(man, "With my FEET? All that way? How would I know when to stop?").await;
            s.say(man, "Here. You're clearly a lunatic. You'll need these.").await;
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
    s.hint("§7A small parcel drops out of the air. \"IT WAS THE DOOR. E.\"");
    s.wait(50).await;
    true
}
