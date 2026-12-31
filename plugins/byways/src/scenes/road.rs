//! People who are on the way somewhere.

use super::{cart_of, thanks};
use crate::land::{along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

pub async fn letter(s: Stage) -> bool {
    let pell = s.still("pell", "Pell", s.at(), NpcPose::Crouching);
    s.holds(pell, "minecraft:paper");
    if !s.hail(pell, &["Hey! Are you quick on your feet?", "Please—I twisted my ankle and this letter can't wait!"], 6.0, 1_000).await {
        return false;
    }
    s.say(pell, "Stepped right into a rabbit hole. Look at this ankle, it's swollen twice its size.").await;
    let took = s.ask(pell, "There's a woman waiting under a lantern up the road, wearing a red scarf. She leaves in two minutes and she needs this before she goes.", &["Hand it over.", "Sorry, I can't."]).await;
    if took != Some(0) {
        s.say(pell, "Right. Fair enough. Guess I'll try hopping.").await;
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
    s.say(pell, "Up that way! Follow the campfire smoke. Hurry!").await;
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
        s.hint("§7The lantern is still burning, but she's already gone.");
        s.wait(80).await;
        return true;
    }
    s.say(ada, "I was just about to leave... oh. You're not Pell.").await;
    s.take("paper", 1);
    s.holds(ada, "minecraft:paper");
    s.sound("item.book.page_turn", &goal, 1.0, 1.0);
    s.wait(40).await;
    match s.below(3) {
        0 => {
            s.say(ada, "He said yes.").await;
            s.say(ada, "Eleven weeks of waiting, bags packed by the door, and he finally said yes!").await;
            s.dust("heart", &goal.offset(0.0, 2.0, 0.0), 8, 0.6, 0.1);
            s.say(ada, "Here—I won't need my travel coin anymore. Take it.").await;
            s.gift("emerald", 8);
        }
        1 => {
            s.say(ada, "Wait... it's an invoice.").await;
            s.say(ada, "Pell sprained his ankle rushing me a bill for hats.").await;
            s.say(ada, "And you sprinted all this way for it. I'm sorry. Here, take one of the hats.").await;
            s.give(ItemStack::new("minecraft:leather_helmet", 1).named("§rOverpriced Hat").enchant("minecraft:unbreaking", 3).enchant("minecraft:protection", 2));
        }
        _ => {
            s.say(ada, "\"Don't come. It isn't safe here anymore. I'll find you.\"").await;
            s.wait(20).await;
            s.say(ada, "Two minutes later and I would have walked right onto that road.").await;
            s.say(ada, "I don't even know how to thank you for this.").await;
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
    let lines: &[&str] = if trap { &["Thank goodness—hey! Could you give me a hand?", "Over here! Travelling alone?"] } else { &["Hey, friend! Got a minute to lend a shoulder?", "Just need a quick lift—well, a heavy lift."] };
    if !s.hail(bram, lines, 6.5, 1_100).await {
        return false;
    }
    let text = if trap { "Wheel came right off. If you crouch down and lift the axle, I'll slide it back on. Use both hands." } else { "Wheel slipped the axle, and I've got cheese going warm in the sun. You lift, I'll jam it back on." };
    let picks: &[&str] = if trap { &["Sure, I'll lift.", "Who's hiding in that bush?", "Can't right now."] } else { &["Sure, I'll lift.", "Can't right now."] };
    let n = s.ask(bram, text, picks).await;
    if trap && n == Some(1) {
        s.say(bram, "What bush?").await;
        for h in &hidden {
            s.pose(*h, NpcPose::Standing);
        }
        s.say(hidden[0], "Told you that shrub was too small.").await;
        s.say(bram, "Well... that didn't go to plan. Come on, boys, let's clear out.").await;
        hidden.iter().chain([&bram]).for_each(|w| s.leave(*w, 1.1));
        s.gift("emerald", 2);
        s.hint("§7One of them dropped his coin pouch as he ran.");
        s.learn(15);
        s.wait(80).await;
        return true;
    }
    if n != Some(0) {
        if n.is_some() {
            s.say(bram, "Suit yourself. Guess the crows eat well today.").await;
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
        s.say(bram, "Never mind, I'll flag down someone with a mule.").await;
        return true;
    }
    if !trap {
        s.sound("block.anvil.land", &spot, 0.5, 1.4);
        s.say(bram, "Hold it steady... and there! Solid as new.").await;
        let n = s.ask(bram, "I don't have much coin, so take a barrel for your trouble. Lost my manifest, though, so pick blind.", &["The left one.", "The smelly one.", "The one that rattles."]).await;
        match n {
            Some(0) => {
                s.gift("baked_potato", 16);
                s.say(bram, "Baked potatoes! Still warm, somehow.").await;
            }
            Some(1) => {
                s.give(ItemStack::new("minecraft:pumpkin_pie", 6).named("§rBram's Blue Cheese").lore("§7Aged well past polite company"));
                s.say(bram, "Brave choice. Enjoy it.").await;
            }
            Some(_) => {
                s.gift("iron_ingot", 7);
                s.say(bram, "Spare horseshoes. Wondered where those went.").await;
            }
            None => {}
        }
        s.learn(15);
        return true;
    }
    s.sound("entity.pillager.celebrate", &spot, 1.0, 1.1);
    s.mutter(bram, "Hold it right there. Boys!");
    s.wait(24).await;
    let mut foes = Vec::new();
    for h in hidden {
        let l = s.place(h);
        s.remove(h);
        foes.push(s.foe("byways:robber", "Robber", l));
    }
    s.leave(bram, 1.2);
    if s.beaten(&foes, 2_400).await {
        s.hint("§7The cart is packed with stolen goods.");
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
    s.shout(dot, "Stop that horse! Catch her!");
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
                s.shout(dot, if spooked < 2 { "Slow down! Don't charge straight at her!" } else { "Crouch down and go easy, or hold out some food!" });
            }
            if s.now().is_multiple_of(40) {
                s.go(dot, &s.ground(&along(&s.place(horse), 0.0, 14.0)), 1.0);
            }
            false
        })
        .await;
    if !caught || !s.is_there(horse) {
        s.hint("§7The mare disappears over the ridge, with Dot still chasing after her.");
        s.leave_to(dot, &s.place(horse), 1.2);
        return true;
    }
    s.sound("entity.horse.breathe", &s.place(horse), 1.0, 1.0);
    s.dust("heart", &s.place(horse).offset(0.0, 1.6, 0.0), 4, 0.4, 0.1);
    s.hint("§7She calms down and lets you take the reins. Lead her back to Dot.");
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
    s.say(dot, "You stubborn old mare... did she nip you?").await;
    s.say(dot, "She snaps at almost everyone. Seems she actually took a liking to you.").await;
    s.say(dot, "Here, take this. It's more than fair for saving me a three-mile chase.").await;
    s.gift("emerald", 5);
    s.give(ItemStack::new("minecraft:golden_carrot", 6).named("§rHorse Biscuits").lore("§7Dot swears they're fine for people too"));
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
    s.hint("§7You hear someone sniffling nearby.");
    if !s.until(1_100, || s.away(pim) < 5.0).await {
        return false;
    }
    s.say(pim, "Shh! Get down, you'll ruin my spot!").await;
    s.say(pim, "Nobody's found me yet. I'm winning.").await;
    s.wait(20).await;
    if s.ask(pim, "...Actually, it's been really quiet. Do you think they went home?", &["Let's go look for them.", "Better keep hiding."]).await != Some(0) {
        s.say(pim, "Yeah. I'm staying right here.").await;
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
    s.mutter(pim, "You lead the way. I'll watch behind us.");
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
                s.hint(s.one(&["§7In the distance: §f\"Pim! Where are you?\"", "§7In the distance: §f\"Pim, supper's getting cold!\"", "§7In the distance: §f\"You win! Come on out!\""]));
                if calls % 3 == 0 {
                    s.look(pim, &spot);
                    s.mutter(pim, s.one(&["That's my mum! Sounded like it came from over that way.", "I hear her! Can you tell which way?", "My legs are getting tired."]));
                }
            }
            flat(&s.place(pim), &spot) < 6.0 || s.away(mother) < 4.0
        })
        .await;
    if !found {
        return true;
    }
    s.go(pim, &spot, 1.5);
    s.say(mother, "Pim! Where have you been? We've been looking all afternoon!").await;
    s.say(pim, "I was behind a log. Nobody found me.").await;
    s.dust("heart", &spot.offset(0.0, 1.8, 0.0), 6, 0.5, 0.1);
    s.say(mother, "Four hours behind a log... Thank you for bringing him back. Take these—I kept baking to keep my hands busy.").await;
    s.gift("cookie", 16);
    s.gift("emerald", 3);
    s.learn(20);
    s.say(pim, "Okay, your turn to hide!").await;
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
    s.say(joss, "Hey! You look reasonable. Tell him—do I look like an arsonist?").await;
    s.say(guard, "You had soot up to your elbows.").await;
    s.say(joss, "I bake bread for a living!").await;
    let guilty = s.chance(0.5);
    let n = s.ask(guard, "Keep moving, traveller. Still half a day to the lockup and he hasn't shut up for a mile.", &["What's he accused of?", "Take 5 emeralds and look away.", "I'll leave you to it."]).await;
    if n.is_none() {
        return true;
    }
    if n == Some(2) {
        s.say(joss, "Great. Thanks for nothing.").await;
        s.leave(guard, 0.6);
        s.leave(joss, 0.6);
        s.wait(80).await;
        return true;
    }
    if n == Some(1) {
        if s.take("emerald", 5) {
            s.say(guard, "...Wait. My bootlace just came undone. Might take me a minute.").await;
            return freed(&s, guard, joss, guilty).await;
        }
        s.say(guard, "You'll need five emeralds first.").await;
    } else {
        s.say(guard, "Tanner's Mill went up in flames two nights ago. Found him standing right outside watching it burn.").await;
        s.say(joss, if guilty { "I was just... passing through. Coming back from somewhere." } else { "I ran over to help! I live next door—I'm the one who dragged the cat out!" }).await;
    }
    s.say(guard, "Hang on. Bootlace.").await;
    s.pose(guard, NpcPose::Crouching);
    let l = s.place(joss);
    s.turn(guard, &along(&l, facing(&l, &s.place(guard)) as f64, 9.0));
    let n = s.ask(joss, "His back's turned. The knot's right behind my wrists. Hurry up!", &["Cut the rope.", "Leave him tied."]).await;
    if n == Some(0) {
        return freed(&s, guard, joss, guilty).await;
    }
    s.pose(guard, NpcPose::Standing);
    if let Some(n) = server::get_npc(guard.0) {
        let _ = server::set_npc(guard.0, &Npc { watches: 12.0, ..n });
    }
    s.say(guard, "I heard that, Joss.").await;
    s.say(guard, "Appreciate you not falling for it. Most folks on this road are too soft.").await;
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
    s.mutter(joss, if guilty { "Ha! Should've checked my story first. See ya!" } else { "Thank you. I swear I won't forget this." });
    s.leave(joss, 1.5);
    s.wait(70).await;
    s.pose(guard, NpcPose::Standing);
    s.say(guard, "Great. Now I get to explain this to the magistrate.").await;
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
    if !s.hail(linnea, &["Excuse me! Do you know where we are?", "Hello? Just need to check three bearings!"], 5.5, 1_000).await {
        return false;
    }
    s.say(linnea, "I'm charting this stretch of country, except my notes are a mess and I've lost my bearings.").await;
    let mut right = 0;
    // The land.
    let id = server::biome(s.at().block());
    let here = crate::plugin::nice(&id);
    let mut names: Vec<String> = ["Windswept Swamp", "Lesser Desert", "Pine Flats", "Upper Meadow", "Stoney Hills"].iter().map(|n| n.to_string()).filter(|n| *n != here).collect();
    let mut picks = [here.clone(), names.remove(s.below(names.len())), names.remove(s.below(names.len()))];
    picks.swap(0, s.below(3));
    let shown: Vec<&str> = picks.iter().map(String::as_str).collect();
    match s.ask(linnea, "First: what do locals call this stretch of land?", &shown).await {
        Some(n) => {
            right += (picks[n] == here) as u32;
            s.say(linnea, &format!("{}. Good, I'll mark that down.", picks[n])).await;
        }
        None => return true,
    }
    // North: one has to look there.
    s.mutter(linnea, "Second—which way is north? Don't say it, just face north and crouch so I can line up the page.");
    let mut faced = None;
    s.until(700, || {
        let p = s.p();
        if p.sneaking {
            faced = Some(p.location.yaw.rem_euclid(360.0));
        } else if s.now().is_multiple_of(60) {
            s.hint("§7Face north and §fsneak");
        }
        faced.is_some()
    })
    .await;
    let Some(yaw) = faced else {
        s.say(linnea, "Never mind, I'll leave it blank for now.").await;
        return true;
    };
    let north = (yaw - 180.0).abs() < 35.0;
    right += north as u32;
    s.say(linnea, if north { "Hah. I had north pointed straight at my pack." } else { "Wait, that way? Then my whole ridge line is backwards." }).await;
    // How high.
    let y = s.at().y as i32;
    let mut highs = [y, y + 40 + s.below(30) as i32, y - 40 - s.below(20) as i32];
    highs.swap(0, s.below(3));
    let words: Vec<String> = highs.iter().map(|h| format!("About {h}.")).collect();
    let shown: Vec<&str> = words.iter().map(String::as_str).collect();
    match s.ask(linnea, "Last one. Roughly what elevation are we at?", &shown).await {
        Some(n) => right += (highs[n] == y) as u32,
        None => return true,
    }
    s.sound("ui.cartography_table.take_result", &table, 1.0, 1.0);
    s.say(linnea, "There we go—all lined up. Here, take a copy.").await;
    s.gift("map", 1);
    if right == 3 {
        s.say(linnea, "First person all day who actually knew their way around. Take my spare compass—it's wasted on me.").await;
        let compass = ItemStack::new("minecraft:compass", 1).named("§rLinnea's Compass");
        match s.find("#byways:worth_a_walk", 160).await.filter(|(_, at)| flat(&at.center(), &s.at()) < 6_000.0) {
            Some((id, at)) => {
                // It really is there.
                let what = crate::plugin::nice(&id);
                s.give(compass.lore("§7Doesn't point north.").components(&format!("{{\"minecraft:lodestone_tracker\":{{target:{{dimension:\"{}\",pos:[I;{},{},{}]}},tracked:0b}}}}", at.dimension.id(), at.x, s.at().y as i32, at.z)));
                s.say(linnea, "That needle doesn't point north. It's tuned to something more interesting.").await;
                s.say(linnea, &format!("There's a {} about {} blocks out that way. Never made it there myself.", what.to_lowercase(), (flat(&at.center(), &s.at()) / 50.0).round() * 50.0)).await;
                s.mark("linnea", &format!("{what} (Linnea's map)"), at);
            }
            None => s.give(compass.lore("§7Barely used").components("{\"minecraft:enchantment_glint_override\":1b}")),
        }
        s.gift("emerald", 4);
        s.learn(25);
    } else {
        s.say(linnea, "If anyone gets lost using this map, I'm blaming you.").await;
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
    s.mutter(b, "Left! Go left—my left!");
    let mut words = ["Your left is my left.", "No it isn't, I'm walking backwards.", "Then turn around!", "Someone has to watch the corners, Ned.", "Easy now. Watch that root.", "Don't even think about sneezing."].into_iter().enumerate();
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
                s.mutter(a, s.one(&["Excuse us, coming through.", "Mind stepping aside a second?", "This thing isn't getting any lighter."]));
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
        s.say(b, "Thanks for giving us room.").await;
        s.say(a, "You wouldn't believe how many folks try to cut straight through.").await;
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
    s.say(a, "That window was for the chapel.").await;
    let n = s.ask(a, "They spent two years saving up for that glass.", &["Here's 4 emeralds. Sorry.", "You walked right in front of me!"]).await;
    if n == Some(0) && s.take("emerald", 4) {
        s.say(a, "Wait... that's more than it cost us.").await;
        s.say(b, "Keep your voice down, Ned.").await;
        s.gift("spyglass", 1);
        s.learn(15);
    } else {
        s.say(b, "It's a six-foot sheet of blue glass in an open field.").await;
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
    if !s.hail(fen, &["Aches? Fatigue? Bad luck? Step right up!", "Fenwick's Fortifying Tonic! Cures whatever's slowing you down!", "Polishes leather boots in a pinch, too!"], 5.5, 1_000).await {
        return false;
    }
    let mut text = "Good for the joints, the nerves, and the appetite. First sip's on the house. After that it's one emerald a bottle.";
    for sip in 0..5 {
        let n = s.ask(fen, text, &[if sip == 0 { "I'll try a sip." } else { "Pour another. (1 emerald)" }, "What's in this?", "No thanks."]).await;
        match n {
            Some(0) => {
                if sip > 0 && !s.take("emerald", 1) {
                    s.say(fen, "Empty pockets, eh? Afraid the tonic can't cure that.").await;
                    break;
                }
                let p = s.p().location;
                s.sound("entity.generic.drink", &p, 1.0, 1.0);
                s.wait(24).await;
                let (effect, secs, level, line) = [
                    ("jump_boost", 40, 3, "Feel that spring in your step? Secret's in the swamp herbs."),
                    ("levitation", 3, 2, "Whoa—bend your knees when you come back down!"),
                    ("speed", 60, 2, "See? Quick as a hare! Freshly steeped."),
                    ("glowing", 60, 0, "A faint glow just means it's working."),
                    ("night_vision", 180, 0, "Sharpens the eyes right up. Give yourself a minute before looking at torches."),
                    ("nausea", 8, 0, "Easy, hold it down. Means it's clearing out the bad humors."),
                    ("invisibility", 45, 0, "Wait—where did you go? You're still standing here, right?"),
                    ("strength", 60, 1, "Look at that grip! Told you it's strong stuff."),
                    ("regeneration", 20, 2, "Huh. That batch actually turned out pretty well."),
                ][s.below(9)];
                s.feel(effect, secs, level);
                s.dust("witch", &p.offset(0.0, 1.2, 0.0), 20, 0.4, 0.1);
                s.say(fen, line).await;
                text = "Care for another? No two bottles ever turn out quite the same.";
            }
            Some(1) => {
                s.say(fen, s.one(&["Wild roots and mountain spring water. Mostly.", "Trade secret, friend.", "You don't ask a baker how he makes his yeast. Same rule here."])).await;
                text = "So, are you having a taste or just browsing?";
            }
            _ => break,
        }
    }
    s.did("tonic");
    s.say(fen, "Spread the word! And maybe drink some water later.").await;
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
                let (who, line) = [(harl, "She's my cow, you stubborn mule!"), (garl, "I bottle-fed her from a calf!"), (harl, "With my bucket!"), (garl, "She doesn't even like you!"), (harl, "She came right over to me this morning.")][n % 5];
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
    s.say(harl, "Hold on—ask this traveller. They look impartial.").await;
    s.say(garl, "Fine. Let a stranger settle it.").await;
    s.shout(harl, "Come over here! Tell us who gets the cow!");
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
            s.hint("§7Click either brother to weigh in");
        }
        asked.is_some() || s.away(cow) > 22.0
    })
    .await;
    let Some(who) = asked else { return true };
    let other = if who == harl { garl } else { harl };
    s.mutter(who, "Well?");
    match s.ask(who, "Look at the cow, look at me, look at my brother. Who gets her?", &["She's yours.", "Give her to your brother.", "Split her down the middle."]).await {
        Some(k @ (0 | 1)) => {
            let (wins, loses) = if k == 0 { (who, other) } else { (other, who) };
            s.did("brothers");
            s.did(if wins == harl { "cow_harl" } else { "cow_garl" });
            s.forget(if wins == harl { "cow_garl" } else { "cow_harl" });
            s.say(wins, "Ha! Heard it from an outside judge. Case closed.").await;
            s.say(loses, "Hope she steps on your boots every morning.").await;
            let _ = server::merge_entity_data(cow.0, "{NoAI:0b}");
            s.say(wins, "Here, for your time. I'd offer milk, but she's stubborn about it.").await;
            s.gift("emerald", 3);
            s.leave(wins, 0.7);
            s.leave(cow, 1.1);
            s.wait(30).await;
            s.leave(loses, 0.8);
        }
        Some(_) => {
            s.say(harl, "Split her in half?!").await;
            s.say(garl, "Are you out of your mind?").await;
            s.wait(20).await;
            s.say(harl, "...Just give her to Garl. Keep this maniac away from her.").await;
            s.say(garl, "No, you take her. You're the one who stayed up when she was born.").await;
            s.say(harl, "Mondays through Thursdays?").await;
            s.say(garl, "Deal. And you can have her first calf.").await;
            s.dust("heart", &s.at().offset(0.0, 1.8, 0.0), 6, 1.0, 0.1);
            s.did("brothers");
            s.did("cow_shared");
            s.say(harl, "We'd saved this for a magistrate. Take it and get out of here, you monster.").await;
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
