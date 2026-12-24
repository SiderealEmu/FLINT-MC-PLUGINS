//! People who are on the way somewhere.

use super::{cart_of, thanks};
use crate::land::{along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

pub async fn letter(s: Stage) -> bool {
    let pell = s.still("pell", "Pell", s.at(), NpcPose::Crouching);
    s.holds(pell, "minecraft:paper");
    if !s.hail(pell, &["Hey! Hey, are you fast?", "Please! I can't walk, and this can't wait!"], 6.0, 1_000).await {
        return false;
    }
    s.say(pell, "Stepped in a rabbit hole. It's gone fat as a melon, look at it.").await;
    let took = s.ask(pell, "There's a woman waiting under a lantern, up the road. Red scarf. She leaves in two minutes, and she has to have this before she does.", &["Give it here.", "Can't, sorry."]).await;
    if took != Some(0) {
        s.say(pell, "No. No, of course. I'll... hop.").await;
        return took.is_some();
    }
    s.give(ItemStack::new("minecraft:paper", 1).named("§rSealed Letter").lore("§7For the woman with the red scarf"));
    s.holds(pell, "");
    s.reach(260.0);
    // Up the road is the way the player was going.
    let p = s.p().location;
    let ahead = facing(&s.at(), &p) as f64 + 180.0;
    let mut goal = along(&s.at(), ahead, 118.0);
    if !server::is_loaded(goal.block()) {
        goal = along(&s.at(), ahead, 74.0);
    }
    for turn in [0.0, 14.0, -14.0, 28.0, -28.0, 45.0, -45.0, 70.0, -70.0] {
        let l = along(&s.at(), ahead + turn, flat(&s.at(), &goal));
        let ground = crate::land::ground(l.dimension, l.x as i32, l.z as i32);
        if let Some(g) = ground.filter(|g| !g.wet && !g.built && !g.tree) {
            goal = Location { y: g.y as f64 + 1.0, ..l };
            break;
        }
    }
    goal.yaw = facing(&goal, &s.at());
    s.say(pell, "That way! See the smoke? Straight at it. Go, go!").await;
    let post = s.block("spruce_fence", goal.offset(1.2, 0.0, 0.0), [1.0, 1.6, 1.0]);
    let _ = post;
    s.block("lantern", goal.offset(1.2, 1.6, 0.0), [1.0; 3]);
    let ada = s.person("ada", "Ada", goal);
    let end = s.now() + 2_400;
    s.block("campfire[lit=true]", goal.offset(-1.6, 0.0, 0.4), [1.0; 3]);
    s.smoke(goal.offset(-1.6, 1.0, 0.4));
    let near = s
        .until(2_400, || {
            let left = end.saturating_sub(s.now()) / 20;
            if s.now().is_multiple_of(20) {
                s.hint(&format!("§7She leaves in §f{}:{:02}", left / 60, left % 60));
            }
            s.away(ada) < 4.5
        })
        .await;
    if !near {
        s.leave_to(ada, &along(&goal, ahead, 40.0), 0.9);
        s.hint("§7The lantern is still there. She isn't.");
        s.wait(80).await;
        return true;
    }
    s.say(ada, "I was about to... oh. You're not Pell.").await;
    s.take("paper", 1);
    s.holds(ada, "minecraft:paper");
    s.sound("item.book.page_turn", &goal, 1.0, 1.0);
    s.wait(40).await;
    match s.below(3) {
        0 => {
            s.say(ada, "He says yes.").await;
            s.say(ada, "He says YES! Eleven weeks! I had my bags packed!").await;
            s.dust("heart", &goal.offset(0.0, 2.0, 0.0), 8, 0.6, 0.1);
            s.say(ada, "Here. I was going to buy a new life with this. You have it.").await;
            s.gift("emerald", 8);
        }
        1 => {
            s.say(ada, "It's a bill.").await;
            s.say(ada, "He sprained his ankle to bring me a bill. For HATS.").await;
            s.say(ada, "You ran, didn't you. I'm so sorry. Take a hat.").await;
            s.give(ItemStack::new("minecraft:leather_helmet", 1).named("§rA Very Expensive Hat").enchant("minecraft:unbreaking", 3).enchant("minecraft:protection", 2));
        }
        _ => {
            s.say(ada, "\"Don't come. It's not safe here any more. I'll find you.\"").await;
            s.wait(20).await;
            s.say(ada, "Two minutes later and I'd have been on that road.").await;
            s.say(ada, "I don't know what to give a person for that.").await;
            s.gift("diamond", 2);
        }
    }
    s.learn(20);
    s.leave(ada, 0.8);
    s.wait(60).await;
    true
}

pub async fn cart(s: Stage) -> bool {
    cart_of(&s, 0.0, 0.0, true, &["barrel", "hay_block", "barrel"]);
    let trap = s.fights() && s.chance(0.4);
    let bram = s.person("bram", "Bram", s.on(-2.8, 1.2));
    // In the one case there is somebody behind the cart, for those who look.
    let mut hidden = Vec::new();
    if trap {
        for (x, z) in [(3.4, -3.2), (-3.0, -3.6)] {
            hidden.push(s.still("robber_a", "", s.on(x, z), NpcPose::Crouching));
            s.block("oak_leaves[persistent=true]", s.on(x, z + 0.8), [1.1, 0.9, 0.7]);
        }
    }
    let lines: &[&str] = if trap { &["Oh, thank goodness. You there! A hand?", "Over here! Just you, are you?"] } else { &["You with the arms! Got a minute?", "It's not heavy! It's a bit heavy!"] };
    if !s.hail(bram, lines, 6.5, 1_100).await {
        return false;
    }
    let text = if trap { "Wheel's come off. If you crouch down there and lift, I'll slide it on. Both hands, mind." } else { "Wheel came off, and I've got cheese in there that won't last. You lift, I'll swear at it." };
    let picks: &[&str] = if trap { &["All right.", "Who's that in the bush?", "I'm busy."] } else { &["All right.", "I'm busy."] };
    let n = s.ask(bram, text, picks).await;
    if trap && n == Some(1) {
        s.say(bram, "What bush.").await;
        for h in &hidden {
            s.pose(*h, NpcPose::Standing);
        }
        s.say(hidden[0], "I told you we needed a bigger bush.").await;
        s.say(bram, "Right. Well. This is embarrassing. We'll just... we'll be off.").await;
        hidden.iter().chain([&bram]).for_each(|w| s.leave(*w, 1.1));
        s.gift("emerald", 2);
        s.hint("§7One of them has dropped his purse.");
        s.learn(15);
        s.wait(80).await;
        return true;
    }
    if n != Some(0) {
        if n.is_some() {
            s.say(bram, "Suit yourself. Cheese for the crows, then.").await;
        }
        return n.is_some();
    }
    let spot = s.on(-1.6, 1.6);
    let mut lifted = 0;
    let ok = s
        .until(900, || {
            let p = s.p();
            let there = flat(&p.location, &spot) < 3.2;
            if there && p.sneaking {
                lifted += 1;
                if lifted % 8 == 0 {
                    s.sound("block.wood.place", &spot, 0.8, 0.6 + lifted as f32 / 100.0);
                }
            } else {
                lifted = (lifted - 1).max(0);
            }
            if there && !p.sneaking && lifted == 0 {
                s.hint("§7Hold §fsneak§7 beside the wheel to lift");
            } else {
                s.gauge("Lift", lifted as f64 / 50.0);
            }
            lifted >= if trap { 34 } else { 50 }
        })
        .await;
    if !ok {
        s.say(bram, "Never mind. I'll wait for somebody with a mule.").await;
        return true;
    }
    if !trap {
        s.sound("block.anvil.land", &spot, 0.5, 1.4);
        s.say(bram, "HOLD it, hold it... there! Ha! Look at that. Like it grew there.").await;
        let n = s.ask(bram, "I can't pay you, but I can spare a barrel. Don't ask me what's in which. I've lost the list.", &["The left one.", "The one that smells.", "The one that rattles."]).await;
        match n {
            Some(0) => {
                s.gift("baked_potato", 16);
                s.say(bram, "Potatoes! Still warm, some of them. Don't ask me how.").await;
            }
            Some(1) => {
                s.give(ItemStack::new("minecraft:pumpkin_pie", 6).named("§rBram's Blue Cheese").lore("§7It has a skin. The skin has a skin."));
                s.say(bram, "A person of taste!").await;
            }
            Some(_) => {
                s.gift("iron_ingot", 7);
                s.say(bram, "Horseshoes. I thought I'd lost those.").await;
            }
            None => {}
        }
        s.learn(15);
        return true;
    }
    s.sound("entity.pillager.celebrate", &spot, 1.0, 1.1);
    s.mutter(bram, "Lovely. Stay just like that.");
    s.wait(24).await;
    let mut foes = Vec::new();
    for h in hidden {
        let l = s.place(h);
        s.remove(h);
        foes.push(s.foe("byways:robber", "Robber", l));
    }
    s.leave(bram, 1.2);
    if s.beaten(&foes, 2_400).await {
        s.hint("§7The cart is full of other people's things.");
        thanks(&s, true);
        s.gift("emerald", 4);
        s.learn(30);
    }
    s.wait(60).await;
    true
}

pub async fn loose_horse(s: Stage) -> bool {
    let start = s.on(6.0, -4.0);
    let horse = s.mob("minecraft:horse", "The horse", start, "{Tame:1b,Variant:3,equipment:{saddle:{id:\"minecraft:saddle\",count:1}},drop_chances:{saddle:0f}}");
    let dot = s.person("dot", "Dot", s.on(9.0, -9.0));
    let p = s.p().location;
    let past = along(&p, facing(&s.at(), &p) as f64 + 60.0, 14.0);
    s.sound("entity.horse.angry", &start, 2.0, 1.0);
    s.go(horse, &s.ground(&past), 1.7);
    s.every(9, move |s| {
        if s.is_there(horse) && server::is_walking(horse.0) {
            s.sound("entity.horse.gallop", &s.place(horse), 1.2, 1.0);
        }
    });
    s.go(dot, &s.on(3.0, 0.0), 1.2);
    s.wait(30).await;
    s.shout(dot, "Stop that horse! Stop her! STOP THAT HORSE!");
    s.reach(120.0);
    let mut told = 0;
    let mut spooked = 0;
    let caught = s
        .until(2_800, || {
            if !s.is_there(horse) {
                return true;
            }
            let p = s.p();
            // Whoever sits up on her is thrown off again.
            if server::vehicle(p.id) == Some(horse.0) {
                server::dismount(p.id);
            }
            let far = s.away(horse);
            let bait = p.held_item.as_ref().is_some_and(|i| ["wheat", "apple", "carrot", "sugar", "hay"].iter().any(|w| i.id.contains(w)));
            if far < 2.8 && (p.sneaking || bait) {
                return true;
            }
            if s.now().is_multiple_of(10) && far < 7.5 && !p.sneaking && !bait {
                spooked += 1;
                let l = s.place(horse);
                let away = facing(&p.location, &l) as f64 + s.unit() * 90.0 - 45.0;
                s.go(horse, &s.ground(&along(&l, away, 13.0)), 1.9);
                s.sound("entity.horse.ambient", &l, 1.2, 1.1);
            }
            if s.away(dot) < 26.0 && s.now() > told {
                told = s.now() + 260;
                s.shout(dot, if spooked < 2 { "Slowly! Don't run at her!" } else { "Crouch down! Make yourself small! Or give her something to eat!" });
            }
            if s.now().is_multiple_of(40) {
                s.go(dot, &s.ground(&along(&s.place(horse), 0.0, 14.0)), 1.0);
            }
            false
        })
        .await;
    if !caught || !s.is_there(horse) {
        s.hint("§7She is over the hill. Dot is still running.");
        s.leave_to(dot, &s.place(horse), 1.2);
        return true;
    }
    s.sound("entity.horse.breathe", &s.place(horse), 1.0, 1.0);
    s.dust("heart", &s.place(horse).offset(0.0, 1.6, 0.0), 4, 0.4, 0.1);
    s.hint("§7She lets you take the reins. Now bring her back to Dot.");
    let back = s
        .until(1_800, || {
            if s.now().is_multiple_of(10) {
                let p = s.p().location;
                if s.away(horse) > 3.2 {
                    s.go(horse, &p, 1.3);
                }
                s.go(dot, &p, 1.0);
            }
            flat(&s.place(horse), &s.place(dot)) < 5.0
        })
        .await;
    if !back {
        return true;
    }
    s.stop(dot);
    s.stop(horse);
    s.say(dot, "Oh, you BAD girl. You bad, bad... did she bite you?").await;
    s.say(dot, "She bites everybody. She likes you. I'm a little hurt, honestly.").await;
    s.say(dot, "Here. That's what the last person got for not catching her, so it's more than fair.").await;
    s.gift("emerald", 5);
    s.give(ItemStack::new("minecraft:golden_carrot", 6).named("§rHorse Biscuits").lore("§7Dot says people can eat them, too"));
    s.learn(20);
    let _ = server::mount(dot.0, horse.0);
    s.leave(horse, 1.5);
    s.leave(dot, 1.0);
    s.wait(60).await;
    true
}

pub async fn child(s: Stage) -> bool {
    s.block("oak_log", s.on(0.0, 0.8), [1.0; 3]);
    s.block("oak_log[axis=x]", s.on(0.9, 0.7), [1.0; 3]);
    let pim = s.still("pim", "Pim", s.at(), NpcPose::Crouching);
    let _ = server::set_attribute(pim.0, "minecraft:scale", 0.6);
    let sniff = s.at();
    let mut n = 0;
    s.every(50, move |s| {
        n += 1;
        if n < 24 && s.away(pim) > 5.0 && s.place(pim).distance(&sniff) < 2.0 {
            s.sound("entity.villager.no", &sniff, 1.8, 1.9);
        }
    });
    s.hint("§7Somebody is sniffling close by.");
    if !s.until(1_100, || s.away(pim) < 5.0).await {
        return false;
    }
    s.say(pim, "Shh! You'll give me away!").await;
    s.say(pim, "I've been here AGES. I'm winning.").await;
    s.wait(20).await;
    if s.ask(pim, "...I think they went home.", &["Shall we go and look?", "Keep hiding, then."]).await != Some(0) {
        s.say(pim, "I will. I'm really good.").await;
        return true;
    }
    s.reach(150.0);
    // Somewhere out there somebody calls. One has to go by ear.
    let mut spot = s.at();
    for _ in 0..24 {
        let l = along(&s.at(), s.unit() * 360.0, 56.0 + s.unit() * 14.0);
        if let Some(g) = crate::land::ground(l.dimension, l.x as i32, l.z as i32).filter(|g| !g.wet && !g.built) {
            spot = Location { y: g.y as f64 + 1.0, ..l };
            break;
        }
    }
    let mother = s.person("pims_mother", "Pim's mother", spot);
    if let Some(n) = server::get_npc(pim.0) {
        let _ = server::set_npc(pim.0, &Npc { pose: NpcPose::Standing, immovable: false, ..n });
    }
    s.mutter(pim, "You go first. I'll guard the back.");
    s.wait(50).await;
    let mut calls = 0;
    let found = s
        .until(3_600, || {
            if s.now().is_multiple_of(10) {
                let p = s.p().location;
                if s.away(pim) > 3.0 {
                    s.go(pim, &p, if s.away(pim) > 9.0 { 1.5 } else { 1.1 });
                }
            }
            if s.now().is_multiple_of(120) {
                calls += 1;
                s.sound("entity.villager.ambient", &spot, 5.0, 1.15);
                s.sound("block.bell.use", &spot, 4.0, 1.5);
                s.hint(s.one(&["§7Somewhere: §f\"Pim! PIM!\"", "§7Somewhere: §f\"Pim, it's supper!\"", "§7Somewhere: §f\"You've won! You can come out!\""]));
                if calls % 3 == 0 {
                    s.look(pim, &spot);
                    s.mutter(pim, s.one(&["That's mum! It came from... there. No, there.", "I can hear her! Can you hear her?", "My feet are tired. Are your feet tired?"]));
                }
            }
            flat(&s.place(pim), &spot) < 6.0 || s.away(mother) < 4.0
        })
        .await;
    if !found {
        return true;
    }
    s.go(pim, &spot, 1.5);
    s.say(mother, "PIM! Where in the... we looked EVERYWHERE!").await;
    s.say(pim, "I know. I won.").await;
    s.dust("heart", &spot.offset(0.0, 1.8, 0.0), 6, 0.5, 0.1);
    s.say(mother, "Four hours. He was behind a log for four hours. Thank you. Please, take these, I baked when I was worried.").await;
    s.gift("cookie", 16);
    s.gift("emerald", 3);
    s.learn(20);
    s.say(pim, "Your turn to hide!").await;
    s.leave(mother, 0.8);
    s.leave(pim, 0.9);
    s.wait(40).await;
    true
}

pub async fn prisoner(s: Stage) -> bool {
    let guard = s.person("guard", "Constable Rusk", s.on(1.0, -3.0));
    let joss = s.person("joss", "Joss", s.on(-0.6, -4.6));
    s.holds(guard, "minecraft:iron_sword");
    s.wears(guard, EquipmentSlot::Head, "minecraft:iron_helmet");
    // They walk towards the player.
    let p = s.p().location;
    s.go(guard, &p, 0.6);
    s.go(joss, &p, 0.6);
    if !s.until(900, || {
        if s.now().is_multiple_of(20) {
            let p = s.p().location;
            s.go(guard, &p, 0.6);
            s.go(joss, &s.place(guard), 0.6);
        }
        s.away(joss) < 7.0
    }).await
    {
        return false;
    }
    s.stop(guard);
    s.stop(joss);
    s.say(joss, "You! You look decent. Tell him. Do I look like a man who burns down a mill?").await;
    s.say(guard, "He had soot up to his elbows.").await;
    s.say(joss, "I'm a BAKER.").await;
    let guilty = s.chance(0.5);
    let n = s.ask(guard, "Walk on, friend. It's half a day to the lockup and he hasn't stopped talking once.", &["What did he do?", "Take 5 emeralds and look the other way.", "I'm walking."]).await;
    if n.is_none() {
        return true;
    }
    if n == Some(2) {
        s.say(joss, "Decent, I said. Ha.").await;
        s.leave(guard, 0.6);
        s.leave(joss, 0.6);
        s.wait(80).await;
        return true;
    }
    if n == Some(1) {
        if s.take("emerald", 5) {
            s.say(guard, "...I do need to retie my boot. Could take me a while.").await;
            return freed(&s, guard, joss, guilty).await;
        }
        s.say(guard, "You'd have to have them, for that to work.").await;
    } else {
        s.say(guard, "Tanner's Mill, two nights back. Went up like a haystack. He was stood right there, watching.").await;
        s.say(joss, if guilty { "I was... passing. On my way. From a place." } else { "I ran TO it! I live next door! Who d'you think carried the cat out?" }).await;
    }
    s.say(guard, "Hold on. Boot.").await;
    s.pose(guard, NpcPose::Crouching);
    let l = s.place(joss);
    s.turn(guard, &along(&l, facing(&l, &s.place(guard)) as f64, 9.0));
    let n = s.ask(joss, "He's not looking. The knot's behind me. Come on. Come ON.", &["Cut the rope.", "Leave it tied."]).await;
    if n == Some(0) {
        return freed(&s, guard, joss, guilty).await;
    }
    s.pose(guard, NpcPose::Standing);
    if let Some(n) = server::get_npc(guard.0) {
        let _ = server::set_npc(guard.0, &Npc { watches: 12.0, ..n });
    }
    s.say(guard, "I heard that, Joss.").await;
    s.say(guard, "And you, thanks for not being stupid. Most people are, about this time of day.").await;
    s.gift("emerald", 2);
    s.leave(guard, 0.6);
    s.leave(joss, 0.6);
    s.learn(10);
    s.wait(60).await;
    true
}

async fn freed(s: &Stage, guard: Who, joss: Who, guilty: bool) -> bool {
    s.sound("entity.sheep.shear", &s.place(joss), 1.0, 1.0);
    s.did("freed");
    if guilty {
        s.did("freed_guilty");
    } else {
        s.forget("freed_guilty");
    }
    s.mutter(joss, if guilty { "Ha! Oh, you're a lamb. Bye!" } else { "I won't forget this. I mean it. I WON'T." });
    s.leave(joss, 1.5);
    s.wait(70).await;
    s.pose(guard, NpcPose::Standing);
    s.say(guard, "Well. There goes my supper.").await;
    s.leave(guard, 1.1);
    s.learn(15);
    s.wait(40).await;
    true
}

pub async fn mapmaker(s: Stage) -> bool {
    let table = s.on(0.0, 1.1);
    s.block("cartography_table", table, [0.9; 3]);
    let linnea = s.person("linnea", "Linnea", s.at());
    s.holds(linnea, "minecraft:feather");
    if !s.hail(linnea, &["Excuse me! Do you know where we are?", "Hello? I only need three things!"], 5.5, 1_000).await {
        return false;
    }
    s.say(linnea, "I'm making a map. It's going very well. I'm completely lost.").await;
    let mut right = 0;
    // The land.
    let id = server::biome(s.at().block());
    let here = crate::plugin::nice(&id);
    let mut names: Vec<String> = ["Windswept Swamp", "Lesser Desert", "Mostly Forest", "Upper Meadow", "Some Hills"].iter().map(|n| n.to_string()).filter(|n| *n != here).collect();
    let mut picks = vec![here.clone(), names.remove(s.below(names.len())), names.remove(s.below(names.len()))];
    picks.swap(0, s.below(3));
    let shown: Vec<&str> = picks.iter().map(String::as_str).collect();
    match s.ask(linnea, "First. What do people call this bit of land?", &shown).await {
        Some(n) => {
            right += (picks[n] == here) as u32;
            s.say(linnea, &format!("{}. I'd have said soup.", picks[n])).await;
        }
        None => return true,
    }
    // North: one has to look there.
    s.mutter(linnea, "Second. Which way is north? Don't tell me, I'll mix it up. Look at it, and crouch.");
    let mut faced = None;
    s.until(700, || {
        let p = s.p();
        if p.sneaking {
            faced = Some(p.location.yaw.rem_euclid(360.0));
        } else if s.now().is_multiple_of(60) {
            s.hint("§7Look to the north and §fsneak");
        }
        faced.is_some()
    })
    .await;
    let Some(yaw) = faced else {
        s.say(linnea, "I'll put a question mark.").await;
        return true;
    };
    let north = (yaw - 180.0).abs() < 35.0;
    right += north as u32;
    s.say(linnea, if north { "Ha. I had it pointing at my lunch." } else { "That way? Really? There goes the coastline." }).await;
    // How high.
    let y = s.at().y as i32;
    let mut highs = [y, y + 40 + s.below(30) as i32, y - 40 - s.below(20) as i32];
    highs.swap(0, s.below(3));
    let words: Vec<String> = highs.iter().map(|h| format!("About {h}.")).collect();
    let shown: Vec<&str> = words.iter().map(String::as_str).collect();
    match s.ask(linnea, "Last one. How high up are we? In blocks. From wherever one starts counting.", &shown).await {
        Some(n) => right += (highs[n] == y) as u32,
        None => return true,
    }
    s.sound("ui.cartography_table.take_result", &table, 1.0, 1.0);
    s.say(linnea, "And... done. It's beautiful. I'll make you a copy.").await;
    s.gift("map", 1);
    if right == 3 {
        s.say(linnea, "You know, you're the first today who didn't guess. Here, that's my good compass. I clearly don't use it.").await;
        let compass = ItemStack::new("minecraft:compass", 1).named("§rLinnea's Good Compass");
        match s.find("#byways:worth_a_walk", 160).await.filter(|(_, at)| flat(&at.center(), &s.at()) < 6_000.0) {
            Some((id, at)) => {
                // It really is there.
                let what = crate::plugin::nice(&id);
                s.give(compass.lore("§7It does not point north.").components(&format!("{{\"minecraft:lodestone_tracker\":{{target:{{dimension:\"{}\",pos:[I;{},{},{}]}},tracked:0b}}}}", at.dimension.id(), at.x, s.at().y as i32, at.z)));
                s.say(linnea, "It doesn't do north, that one. It does somewhere better.").await;
                s.say(linnea, &format!("There's a {}, about {} blocks that way. I never got there. My ankles.", what.to_lowercase(), (flat(&at.center(), &s.at()) / 50.0).round() * 50.0)).await;
                s.mark("linnea", &format!("{what} (Linnea's map)"), at);
            }
            None => s.give(compass.lore("§7Hardly used").components("{\"minecraft:enchantment_glint_override\":1b}")),
        }
        s.gift("emerald", 4);
        s.learn(25);
    } else {
        s.say(linnea, "If anybody gets lost with it, I'll say it was you.").await;
        s.gift("emerald", right as u8 + 1);
        s.learn(8);
    }
    s.wait(40).await;
    true
}

pub async fn glass(s: Stage) -> bool {
    // They cross in front of the player, from the left to the right.
    let line = |x: f64| s.on(x, 4.0);
    let a = s.person("glazier_a", "Ned", line(-9.0));
    let b = s.person("glazier_b", "Ted", line(-12.4));
    let sideways = matches!(((s.at().yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    let pane = |x: f64, y: f64| {
        let l = put(&line(x), 0.0, y, 0.0);
        s.block("light_blue_stained_glass", l, if sideways { [1.0, 1.0, 0.08] } else { [0.08, 1.0, 1.0] })
    };
    let panes: Vec<(Who, f64, f64)> = [0.7, 1.7].into_iter().flat_map(|x| [0.35, 1.35].map(|y| (pane(-12.4 + x, y), x, y))).collect();
    s.mutter(b, "Left. Left! My left!");
    let mut words = ["Your left IS my left.", "It isn't. I'm walking backwards.", "Then walk forwards!", "Somebody has to look at the glass, Ned.", "Nearly there. Nice and steady.", "If you sneeze I will leave you here."].into_iter().enumerate();
    let mut x = -9.0;
    let mut smashed = false;
    let mut waited = 0;
    let mut noticed = false;
    s.until(1_400, || {
        let p = s.p().location;
        let mid = (s.place(a).x + s.place(b).x) / 2.0;
        let l = Location { x: mid, z: (s.place(a).z + s.place(b).z) / 2.0, ..s.place(b) };
        noticed |= flat(&p, &l) < 24.0;
        if flat(&p, &l) < 1.15 {
            smashed = true;
            return true;
        }
        // Somebody in the way: they stop.
        let way = flat(&p, &line(x + 1.5)) < 2.6;
        if way {
            waited += 1;
            if waited % 50 == 10 {
                s.mutter(a, s.one(&["'Scuse us. Coming through.", "Bit in the way there, friend.", "It's not getting any lighter."]));
            }
        } else if noticed || s.now().is_multiple_of(8) {
            x += 0.11;
        }
        let (la, lb) = (line(x), line(x - 3.4));
        let look = facing(&lb, &la);
        s.move_to(a, Location { yaw: look + 180.0, ..la });
        s.move_to(b, Location { yaw: look, ..lb });
        for (w, dx, y) in &panes {
            s.move_to(*w, Location { yaw: 0.0, pitch: 0.0, ..put(&line(x - 3.4 + 0.2 + dx), 0.0, *y, 0.0) });
        }
        if s.now().is_multiple_of(90)
            && !way
            && let Some((n, w)) = words.next()
        {
            s.mutter(if n % 2 == 0 { a } else { b }, w);
        }
        x > 11.0
    })
    .await;
    if !smashed {
        s.say(b, "Thank you kindly for not running through it.").await;
        s.say(a, "You'd be surprised how many do.").await;
        if noticed {
            s.gift("glass_pane", 8);
            s.learn(10);
        }
        s.leave_to(a, &line(40.0), 0.5);
        s.leave_to(b, &line(38.0), 0.5);
        for (w, ..) in panes {
            s.remove(w);
        }
        return noticed;
    }
    for (w, ..) in &panes {
        let l = s.place(*w);
        s.sound("block.glass.break", &l, 1.5, 0.8 + s.unit() as f32 * 0.4);
        s.dust("block{block_state:\"minecraft:light_blue_stained_glass\"}", &l.offset(0.0, 0.5, 0.0), 40, 0.4, 0.1);
        s.remove(*w);
    }
    s.wait(50).await;
    s.say(b, "...").await;
    s.say(a, "That was for the chapel.").await;
    let n = s.ask(a, "Two years they've been saving up for that.", &["Take 4 emeralds. I'm sorry.", "You came out of nowhere!"]).await;
    if n == Some(0) && s.take("emerald", 4) {
        s.say(a, "That's... actually more than it cost.").await;
        s.say(b, "Ned. Don't TELL them.").await;
        s.gift("spyglass", 1);
        s.learn(15);
    } else {
        s.say(b, "It was a big blue window. In a field.").await;
    }
    s.leave(a, 0.7);
    s.leave(b, 0.7);
    s.wait(40).await;
    true
}

pub async fn tonic(s: Stage) -> bool {
    cart_of(&s, 0.0, -1.4, false, &["barrel", "brewing_stand", "barrel"]);
    let fen = s.person("fenwick", "Fenwick", s.on(0.0, 1.0));
    s.holds(fen, "minecraft:honey_bottle");
    if !s.hail(fen, &["Tired? Bald? Haunted? Come closer!", "Fenwick's Fortifying Tonic! It fixes what you've got!", "It also works on boots!"], 5.5, 1_000).await {
        return false;
    }
    let mut text = "Good for the bones, the blood and the hair. First sip's free. After that it's one emerald, because I've got to eat, too.";
    for sip in 0..5 {
        let n = s.ask(fen, text, &[if sip == 0 { "Go on, then." } else { "Another. (1 emerald)" }, "What's in it?", "No, thanks."]).await;
        match n {
            Some(0) => {
                if sip > 0 && !s.take("emerald", 1) {
                    s.say(fen, "Ah. The purse is empty. That's one thing it doesn't fix.").await;
                    break;
                }
                let p = s.p().location;
                s.sound("entity.generic.drink", &p, 1.0, 1.0);
                s.wait(24).await;
                let (effect, secs, level, line) = [
                    ("jump_boost", 40, 3, "Springy! That's the frogs. I mean, that's the ferns."),
                    ("levitation", 3, 2, "Oh, that one! Bend your knees when you come down."),
                    ("speed", 60, 2, "There, see? You could catch a rabbit. Don't, though, they're in it."),
                    ("glowing", 60, 0, "You're supposed to glow a bit. That's health."),
                    ("night_vision", 180, 0, "Good for the eyes! Don't look at anything white for a while."),
                    ("nausea", 8, 0, "Keep it down, keep it DOWN. That's the good part."),
                    ("invisibility", 45, 0, "Where'd you... hello? You still owe me for that. Hello?"),
                    ("strength", 60, 1, "Look at those arms! Were those always there?"),
                    ("regeneration", 20, 2, "That's odd. That actually looks like it's working."),
                ][s.below(9)];
                s.feel(effect, secs, level);
                s.dust("witch", &p.offset(0.0, 1.2, 0.0), 20, 0.4, 0.1);
                s.say(fen, line).await;
                text = "Same again? It's never the same again, that's the beauty of it.";
            }
            Some(1) => {
                s.say(fen, s.one(&["Nature.", "Mostly bottle.", "You wouldn't ask a cook. All right, you would. Don't ask me."])).await;
                text = "So? Are we drinking or are we chatting?";
            }
            _ => break,
        }
    }
    s.did("tonic");
    s.say(fen, "Tell your friends! Not about the frogs!").await;
    s.learn(10);
    s.wait(100).await;
    true
}

pub async fn brothers(s: Stage) -> bool {
    let cow = s.mob("minecraft:cow", "The cow", s.at(), "{NoAI:1b}");
    let harl = s.person("harl", "Harl", s.on(-3.2, 0.6));
    let garl = s.person("garl", "Garl", s.on(3.2, 0.6));
    let mut n = 0;
    let near = s
        .until(1_100, || {
            if s.now().is_multiple_of(76) && s.away(harl) < 44.0 {
                let (who, line) = [(harl, "She's MINE, you thieving turnip!"), (garl, "I raised her from a bucket!"), (harl, "It was my bucket!"), (garl, "She doesn't even like you!"), (harl, "She winked at me. This morning.")][n % 5];
                s.shout(who, line);
                n += 1;
            }
            s.away(cow) < 7.0
        })
        .await;
    if !near {
        return false;
    }
    s.sound("entity.cow.ambient", &s.at(), 1.0, 0.9);
    s.say(harl, "There! That one'll settle it. You've got an honest face.").await;
    s.say(garl, "It's a face, anyway.").await;
    s.shout(harl, "Go on! Who gets the cow?");
    let mut asked = None;
    // One can go to either of them.
    s.events();
    s.until(900, || {
        for e in s.events() {
            if let Event::Click { on, .. } = e
                && (on == harl || on == garl)
            {
                asked = Some(on);
            }
        }
        if s.now().is_multiple_of(60) {
            s.hint("§7Click on one of the brothers");
        }
        asked.is_some() || s.away(cow) > 22.0
    })
    .await;
    let Some(who) = asked else { return true };
    let other = if who == harl { garl } else { harl };
    s.mutter(who, "Well?");
    match s.ask(who, "Look at her. Look at me. Look at him. So, who does she belong to?", &["To you.", "To your brother.", "Cut her in half."]).await {
        Some(k @ (0 | 1)) => {
            let (wins, loses) = if k == 0 { (who, other) } else { (other, who) };
            s.did("brothers");
            s.did(if wins == harl { "cow_harl" } else { "cow_garl" });
            s.forget(if wins == harl { "cow_garl" } else { "cow_harl" });
            s.say(wins, "HA! Did you hear that? The law has spoken!").await;
            s.say(loses, "I hope she kicks you. I hope she kicks you every day.").await;
            let _ = server::merge_entity_data(cow.0, "{NoAI:0b}");
            s.say(wins, "Here, for the court. I'd give you milk, but she only does that when she wants to.").await;
            s.gift("emerald", 3);
            s.leave(wins, 0.7);
            s.leave(cow, 1.1);
            s.wait(30).await;
            s.leave(loses, 0.8);
        }
        Some(_) => {
            s.say(harl, "In HALF?").await;
            s.say(garl, "What's WRONG with you?").await;
            s.wait(20).await;
            s.say(harl, "...Give her to Garl. Just don't let this one near her.").await;
            s.say(garl, "No. No, you have her. You cried when she was born.").await;
            s.say(harl, "Mondays to Thursdays?").await;
            s.say(garl, "And you get the calf.").await;
            s.dust("heart", &s.at().offset(0.0, 1.8, 0.0), 6, 1.0, 0.1);
            s.did("brothers");
            s.did("cow_shared");
            s.say(harl, "We had this put by for a lawyer. I think you've earned it. You're horrible.").await;
            s.gift("emerald", 8);
            let _ = server::merge_entity_data(cow.0, "{NoAI:0b}");
            [harl, garl, cow].iter().for_each(|w| s.leave(*w, 0.8));
            s.learn(20);
        }
        None => {}
    }
    s.learn(10);
    s.wait(60).await;
    true
}
