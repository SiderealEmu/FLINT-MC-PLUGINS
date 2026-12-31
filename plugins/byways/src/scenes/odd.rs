//! Things that one tells at the inn, and nobody believes them.

use crate::land::{along, facing, flat};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

pub async fn scarecrow(s: Stage) -> bool {
    s.reach(130.0);
    let crow = s.still("scarecrow", "", Location { yaw: s.at().yaw, ..s.at() }, NpcPose::Standing);
    s.wears(crow, EquipmentSlot::Head, "minecraft:carved_pumpkin");
    s.holds(crow, "minecraft:wooden_hoe");
    let post = s.block("oak_fence", s.at(), [0.8, 2.2, 0.8]);
    // First it only stands there, until it has been seen.
    if !s.until(900, || s.away(crow) < 34.0 && s.looks_at(&s.place(crow), 25.0)).await {
        return false;
    }
    let (mut unseen, mut moves, mut struck) = (0, 0, false);
    s.events();
    let met = s
        .until(3_600, || {
            struck |= s.events().iter().any(|e| matches!(e, Event::Blow { on, .. } if *on == crow));
            if struck {
                return true;
            }
            let (l, p) = (s.place(crow), s.p().location);
            let far = flat(&l, &p);
            if s.looks_at(&l, 72.0) && far < 60.0 {
                unseen = 0;
                return moves >= 3 && far < 4.2 && s.looks_at(&l, 35.0);
            }
            unseen += 1;
            if unseen < 14 {
                return false;
            }
            unseen = 0;
            if far > 2.6 {
                if moves == 0 {
                    s.remove(post);
                }
                moves += 1;
                let next = (far * 0.55).clamp(2.0, 26.0);
                let to = s.ground(&along(&p, facing(&p, &l) as f64, next));
                s.move_to(crow, Location { yaw: facing(&to, &p), pitch: 0.0, ..to });
                s.sound(["block.grass.step", "block.wood.step", "block.hay_block.step"][moves % 3], &to, 1.0, 0.7);
            } else if s.now().is_multiple_of(60) {
                s.sound("block.hay_block.break", &l, 0.7, 0.6);
            }
            false
        })
        .await;
    if !met {
        return moves > 0;
    }
    let l = s.place(crow);
    if struck {
        s.sound("block.hay_block.break", &l, 1.5, 0.8);
        s.dust("block{block_state:\"minecraft:hay_block\"}", &l.offset(0.0, 1.0, 0.0), 80, 0.4, 0.1);
        s.remove(crow);
        s.wait(30).await;
        s.sound("entity.witch.celebrate", &s.round(180.0, 3.0), 1.0, 1.3);
        s.gift("wheat", 9);
        s.gift("pumpkin", 1);
        s.learn(10);
        s.wait(40).await;
        return true;
    }
    s.sound("entity.enderman.stare", &l, 0.5, 1.6);
    s.wait(60).await;
    s.mutter(crow, "Boo.");
    s.wait(50).await;
    s.sound("entity.witch.celebrate", &l, 1.0, 1.3);
    s.mutter(crow, "Gotcha!");
    s.wait(50).await;
    s.gift("pumpkin_pie", 3);
    s.give(ItemStack::new("minecraft:carved_pumpkin", 1).named("§rScarecrow's Spare Head").lore("§7Feels like it's watching you"));
    s.learn(25);
    s.dust("poof", &l.offset(0.0, 1.0, 0.0), 20, 0.3, 0.02);
    s.remove(crow);
    s.item("minecraft:wheat", l, 0.9, true);
    s.wait(80).await;
    true
}

pub async fn double(s: Stage) -> bool {
    let me = s.p();
    // The middle between the two, somewhat ahead; the other comes to it as the player does.
    let mid = s.at();
    let across = |p: &Location| Location { x: 2.0 * mid.x - p.x, z: 2.0 * mid.z - p.z, y: p.y, yaw: p.yaw + 180.0, pitch: p.pitch, ..mid };
    let first = across(&me.location);
    let ground = |l: Location| crate::land::ground(l.dimension, l.x.floor() as i32, l.z.floor() as i32).map_or(mid.y, |g| g.y as f64 + 1.0);
    let npc = Npc::new(&me.name).skin(NpcSkin::Player(me.name.clone())).posed(NpcPose::Standing);
    let other = s.npc(npc, Location { y: ground(first), ..first });
    let mut held = String::new();
    let mut crouched = false;
    let mut struck = false;
    let mut noticed = false;
    let mut beat = 0u32;
    s.events();
    let met = s
        .until(1_600, || {
            beat += 1;
            struck |= s.events().iter().any(|e| matches!(e, Event::Blow { on, .. } if *on == other));
            let p = s.p();
            let to = across(&p.location);
            let jump = if server::on_ground(p.id) { 0.0 } else { (p.location.y - ground(p.location)).clamp(0.0, 1.3) };
            s.move_to(other, Location { y: ground(to) + jump, ..to });
            if p.sneaking != crouched {
                crouched = p.sneaking;
                s.pose(other, if crouched { NpcPose::Crouching } else { NpcPose::Standing });
            }
            let now = p.held_item.as_ref().map_or(String::new(), |i| i.id.clone());
            if now != held {
                held = now;
                s.holds(other, &held);
            }
            let far = s.away(other);
            if !noticed && far < 40.0 && s.looks_at(&to, 40.0) {
                noticed = true;
                s.sound("block.amethyst_block.resonate", &p.location, 1.0, 0.5);
            }
            if noticed && beat.is_multiple_of(80) {
                s.sound("block.amethyst_block.chime", &to, 1.5, 0.5 + (20.0 / far.max(10.0)) as f32 * 0.3);
            }
            struck || far < 2.2
        })
        .await;
    if !met {
        s.puff(other);
        return noticed;
    }
    let l = s.place(other);
    s.sound("block.glass.break", &l, 1.5, 0.6);
    if struck {
        s.dust("block{block_state:\"minecraft:glass\"}", &l.offset(0.0, 1.0, 0.0), 120, 0.4, 0.2);
        s.remove(other);
        // Whoever strikes at themself feels it.
        s.feel("blindness", 4, 0);
        s.feel("slowness", 6, 1);
        s.gift("glass_pane", 3);
        s.wait(60).await;
        return true;
    }
    s.swing(other);
    s.wait(16).await;
    s.dust("end_rod", &l.offset(0.0, 1.0, 0.0), 60, 0.3, 0.05);
    s.dust("block{block_state:\"minecraft:glass\"}", &l.offset(0.0, 1.0, 0.0), 40, 0.3, 0.1);
    s.remove(other);
    s.sound("block.amethyst_block.resonate", &l, 1.5, 1.2);
    let p = s.p();
    server::set_health(p.id, p.max_health);
    server::set_food(p.id, 20);
    s.feel("resistance", 60, 0);
    s.give(ItemStack::new("minecraft:amethyst_shard", 1).named("§dMirror Shard").lore("§7Your reflection looks the other way").components("{\"minecraft:enchantment_glint_override\":1b}"));
    s.learn(35);
    s.wait(60).await;
    true
}

pub async fn well(s: Stage) -> bool {
    let mid = s.at();
    for (n, (x, z)) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)].into_iter().enumerate() {
        s.block(if n % 3 == 0 { "mossy_cobblestone" } else { "cobblestone" }, mid.offset(x * 0.85, 0.0, z * 0.85), [0.85, 0.9, 0.85]);
    }
    let dark = s.block("black_concrete", mid, [0.9, 0.3, 0.9]);
    for x in [-0.95, 0.95] {
        s.block("oak_fence", mid.offset(x, 0.9, 0.0), [0.8, 1.5, 0.8]);
    }
    s.block("oak_slab[type=bottom]", mid.offset(0.0, 2.4, 0.0), [2.6, 0.5, 1.8]);
    // The voice has no body: it comes out of the dark.
    let voice = s.grip("Somebody down there", mid, 1.3, 1.1);
    let _ = dark;
    let mut n = 0;
    s.every(90, move |s| {
        n += 1;
        if n < 12 && s.away(voice) > 6.0 {
            s.sound("entity.villager.ambient", &mid, 2.2, 0.55);
        }
    });
    if !s.hail(voice, &["Hello? Anyone up there?", "Hey! Up by the rim!"], 5.0, 1_100).await {
        return false;
    }
    s.say(voice, "Oh, a visitor! Got anything interesting? Drop something down the well!").await;
    let mut got = 0;
    while got < 3 {
        s.hint("§7Drop an item into the well");
        let mut thing: Option<(i32, ItemStack)> = None;
        s.until(900, || {
            if s.now().is_multiple_of(6) {
                thing = server::entities_near(mid.offset(0.0, 0.6, 0.0), 1.9).into_iter().find_map(|e| Some((e.id, e.item?)));
            }
            thing.is_some() || s.away(voice) > 18.0
        })
        .await;
        let Some((id, item)) = thing else { break };
        // It wants one of it; the rest stays where it is, for whoever threw it.
        let rest = ItemStack { count: item.count.saturating_sub(1), ..item.clone() };
        if rest.count > 0 {
            s.give(rest);
        }
        server::remove_entity(id);
        got += 1;
        s.sound("entity.generic.splash", &mid, 1.0, 0.7);
        s.wait(30).await;
        let what = item.id.split(':').next_back().unwrap_or("").to_string();
        let any = |w: &[&str]| w.iter().any(|w| what.contains(w));
        let toss = |i: ItemStack| {
            if let Ok(e) = server::drop_item(&i, mid.offset(0.0, 1.4, 0.0)) {
                let p = s.p().location;
                let d = along(&Location::new(0.0, 0.0, 0.0), facing(&mid, &p) as f64, 0.16);
                server::set_velocity(e, Vec3::new(d.x, 0.38, d.z));
            }
            s.sound("entity.fishing_bobber.throw", &mid, 1.0, 0.8);
        };
        let give = |id: &str, n: u8| ItemStack::new(&format!("minecraft:{id}"), n);
        if item.components.is_some() || any(&["_sword", "_pickaxe", "_axe", "_shovel", "_hoe", "bow", "trident", "helmet", "chestplate", "leggings", "boots", "elytra", "shield", "shulker"]) || !item.id.starts_with("minecraft:") {
            // Nothing that somebody would miss.
            toss(item);
            s.say(voice, "Whoa, keep your good gear! Here, catch.").await;
            got -= 1;
        } else if any(&["diamond", "emerald", "gold", "netherite", "amethyst", "lapis"]) {
            s.say(voice, "Shiny stuff? We've got piles of that down here—take yours back plus a couple extras.").await;
            toss(ItemStack { count: 1, ..item });
            toss(give("emerald", 2));
        } else if any(&["bread", "beef", "pork", "chicken", "mutton", "potato", "carrot", "apple", "cookie", "cake", "pie", "stew", "soup", "melon", "berries", "cod", "salmon", "rabbit"]) {
            s.sound("entity.generic.eat", &mid, 1.5, 0.6);
            s.say(voice, s.one(&["Oh man, real food! That hits the spot.", "Haven't tasted anything this good in ages.", "You folks up top eat well. Here, take these!"])).await;
            toss(give("emerald", 3));
        } else if any(&["torch", "lantern", "candle", "glow", "coal"]) {
            s.say(voice, "Ack, put that out! Too bright down here!").await;
            toss(give("glow_ink_sac", 4));
        } else if any(&["rope", "lead", "string", "ladder", "chain", "vine"]) {
            s.say(voice, "Trying to haul me out? No thanks—it rains up there!").await;
            toss(give("prismarine_crystals", 5));
        } else if any(&["feather", "flower", "tulip", "poppy", "dandelion", "rose", "music", "disc", "book", "paper", "map"]) {
            s.say(voice, "Wait, a keepsake from the surface? That's genuinely kind of you. Take this.").await;
            toss(give("nautilus_shell", 1));
        } else {
            s.say(voice, s.one(&["Huh—no use for that down here. Sending it back.", "Already have a whole stack of those. Keep it.", "Not quite what I was hoping for."])).await;
            toss(ItemStack { count: 1, ..item });
        }
    }
    if got == 0 {
        s.say(voice, "Nothing, huh? Alright, see you around.").await;
        return true;
    }
    match s.ask(voice, "Thanks for stopping by. Anything else before you head off?", &["Who are you?", "How many of you are down there?", "Good night."]).await {
        Some(0) => s.say(voice, "Just your downstairs neighbor.").await,
        Some(1) => {
            s.say(voice, "Just me.").await;
            s.wait(16).await;
            s.sound("entity.villager.ambient", &mid, 1.5, 0.5);
            s.sound("entity.villager.no", &mid, 1.2, 0.7);
            s.sound("entity.villager.yes", &mid, 1.0, 0.9);
            s.say(voice, "Shh! Quiet, you guys! Just me!").await;
        }
        _ => s.say(voice, "Always night down here, but thanks!").await,
    }
    s.learn(10 + got * 6);
    s.wait(100).await;
    true
}

pub async fn majesty(s: Stage) -> bool {
    let queen = s.mob("minecraft:chicken", "Her Majesty", s.at(), "{NoAI:1b,CustomName:{text:\"Her Majesty\"},CustomNameVisible:1b}");
    let crown = s.item("minecraft:golden_helmet", s.at().offset(0.0, 0.95, 0.0), 0.35, false);
    let guards = [s.person("swan_a", "Sir Percival", s.on(-1.6, 0.2)), s.person("swan_b", "Dame Gertrude", s.on(1.6, 0.2))];
    guards.iter().for_each(|g| s.holds(*g, "minecraft:trident"));
    let p = s.p().location;
    let way = facing(&s.at(), &p) as f64;
    // They walk; she is carried by her dignity.
    let mut l = s.at();
    s.shout(guards[0], "Make way! Make way for Her Majesty!");
    let mut beat = 0;
    let near = s
        .until(1_100, || {
            beat += 1;
            let p = s.p().location;
            if flat(&p, &l) < 6.0 {
                return true;
            }
            let to = s.ground(&along(&l, way, 0.12));
            l = Location { yaw: way as f32, pitch: 0.0, ..to };
            s.move_to(queen, l);
            s.move_to(crown, Location { yaw: way as f32, pitch: 0.0, ..l.offset(0.0, 0.95 + (beat as f64 * 0.5).sin() * 0.03, 0.0) });
            if beat % 5 == 0 {
                for (g, side) in guards.iter().zip([-1.6, 1.6]) {
                    s.go(*g, &s.ground(&crate::land::put(&l, side, 0.0, 0.8)), 0.75);
                }
            }
            if beat % 70 == 0 {
                s.sound("block.note_block.didgeridoo", &l, 2.0, 1.0);
                s.sound("entity.chicken.ambient", &l, 1.6, 0.8);
            }
            if beat % 130 == 0 {
                s.shout(guards[1], s.one(&["Eyes down! Do not stare at Her Majesty!", "Clear the road for the royal procession!"]));
            }
            false
        })
        .await;
    if !near {
        return false;
    }
    guards.iter().for_each(|g| s.stop(*g));
    s.mutter(guards[0], "Halt, traveler. Kneel before Her Majesty.");
    let mut held = 0;
    let mut warned = false;
    let mut struck = false;
    s.events();
    let t0 = s.now();
    let knelt = s
        .until(420, || {
            held = if s.p().sneaking { held + 1 } else { 0 };
            struck |= s.events().iter().any(|e| matches!(e, Event::Blow { on, .. } if *on == queen));
            if !warned && s.now() > t0 + 170 && held == 0 {
                warned = true;
                s.shout(guards[1], "Kneel! (Hold sneak!)");
            }
            struck || held > 24
        })
        .await;
    if struck || !s.is_there(queen) {
        s.shout(guards[0], "Treason! Guards!");
        s.sound("entity.chicken.hurt", &l, 2.0, 0.8);
        s.wait(50).await;
        s.say(guards[1], "Wait, she's fine—look, she laid an egg.").await;
        s.gift("egg", 1);
    } else if knelt {
        s.sound("entity.chicken.ambient", &l, 1.0, 0.7);
        s.wait(40).await;
        s.say(guards[1], "Quiet—she's deciding your honor.").await;
        s.wait(20).await;
        s.sound("entity.chicken.egg", &l, 1.5, 0.8);
        s.wait(10).await;
        s.shout(guards[0], "Arise!");
        s.sound("ui.toast.challenge_complete", &l, 0.8, 1.1);
        s.wait(30).await;
        let name = s.p().name.clone();
        s.say(guards[0], &format!("Arise, {name}, Knight of the Egg. Mostly ceremonial, of course.")).await;
        s.give(ItemStack::new("minecraft:egg", 1).named("§6Order of the Egg").lore("§7Bestowed by Her Majesty").components("{\"minecraft:enchantment_glint_override\":1b}"));
        s.gift("gold_ingot", 4);
        s.did("knight_of_the_egg");
        s.learn(25);
    } else {
        s.sound("entity.chicken.ambient", &l, 1.0, 1.2);
        s.wait(30).await;
        s.say(guards[1], "Her Majesty is unimpressed by your lack of manners.").await;
        s.say(guards[0], "Move along, then.").await;
        s.learn(5);
    }
    s.remove(crown);
    s.wears(guards[0], EquipmentSlot::OffHand, "minecraft:golden_helmet");
    let _ = server::merge_entity_data(queen.0, "{NoAI:0b}");
    s.leave_to(queen, &along(&l, way + 180.0, 30.0), 1.0);
    guards.iter().for_each(|g| s.leave_to(*g, &along(&l, way + 180.0, 40.0), 0.7));
    s.wait(80).await;
    true
}

pub async fn bees(s: Stage) -> bool {
    s.reach(120.0);
    let man = s.person("beeman", "Mr. Applegarth", s.on(-5.0, -3.0));
    let swarm: Vec<Who> = (0..5).map(|n| s.mob("minecraft:bee", "A bee", s.on(-6.0 - n as f64 * 0.6, -4.0).offset(0.0, 1.4, 0.0), "{NoAI:1b,AngerTime:600}")).collect();
    s.item("minecraft:bee_nest", s.on(-6.0, -5.5).offset(0.0, 0.3, 0.0), 1.2, false);
    let p = s.p().location;
    let way = facing(&s.at(), &p) as f64;
    // He runs right past.
    let legs = [along(&along(&p, way + 90.0, 2.5), way, -2.0), along(&along(&p, way + 100.0, 7.0), way, 14.0), along(&along(&p, way + 60.0, 12.0), way, 40.0)];
    let mut leg = 0;
    let mut words = ["Look out! Don't help, just run!", "Don't swat them—it only makes them madder!", "Is there a pond around here?!", "Ow! Right on the ear!"].into_iter();
    s.shout(man, "Bees! Bees!");
    let mut beat = 0u64;
    let mut close = false;
    s.until(620, || {
        beat += 1;
        let l = s.place(man);
        if beat % 8 == 1 {
            s.go(man, &s.ground(&legs[leg]), 1.45);
            if flat(&l, &legs[leg]) < 3.5 && leg + 1 < legs.len() {
                leg += 1;
            }
        }
        for (n, b) in swarm.iter().enumerate() {
            let a = beat as f64 * 0.5 + n as f64 * 1.3;
            let to = l.offset(a.cos() * (0.9 + n as f64 * 0.12), 1.5 + (a * 1.7).sin() * 0.5, a.sin() * (0.9 + n as f64 * 0.12));
            s.move_to(*b, Location { yaw: facing(&to, &l), pitch: 0.0, ..to });
        }
        if beat.is_multiple_of(28) {
            s.sound("entity.bee.loop_aggressive", &l, 1.6, 1.0);
        }
        if beat % 40 == 20
            && let Some(w) = words.next()
        {
            s.shout(man, w);
        }
        close |= s.away(man) < 14.0;
        close && s.away(man) > 38.0
    })
    .await;
    if !close {
        return false;
    }
    let l = s.place(man);
    s.sound("entity.generic.splash", &l, 4.0, 1.0);
    s.wait(24).await;
    s.shout(man, "Found a pond!");
    s.wait(50).await;
    swarm.iter().for_each(|b| s.remove(*b));
    s.dust("splash", &l.offset(0.0, 0.5, 0.0), 40, 0.6, 0.1);
    s.remove(man);
    // He has lost something on the way.
    let l = s.round(30.0, 2.5);
    for i in [ItemStack::new("minecraft:honeycomb", 5), ItemStack::new("minecraft:honey_bottle", 2), ItemStack::new("minecraft:leather_helmet", 1).named("§rMr. Applegarth's Hat").lore("§7Still faintly buzzing")] {
        let _ = server::drop_item(&i, l.offset(0.0, 0.6, 0.0));
    }
    s.hint("§7He dropped his hat and some honey as he ran by.");
    s.learn(8);
    s.wait(60).await;
    true
}
