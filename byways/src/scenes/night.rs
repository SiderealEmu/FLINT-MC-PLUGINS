//! What there is after dark.

use crate::land::{along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

pub async fn bride(s: Stage) -> bool {
    let elsbeth = s.person("elsbeth", "Elsbeth", s.at());
    s.holds(elsbeth, "minecraft:lily_of_the_valley");
    let here = s.at();
    s.every(60, move |s| {
        if s.place(elsbeth).distance(&here) < 1.5 {
            s.sound("block.note_block.chime", &here, 1.6, 0.7);
        }
    });
    if !s.hail(elsbeth, &["Please... are you going that way?"], 5.0, 1_000).await {
        return false;
    }
    s.say(elsbeth, "I've missed the others. It isn't far. I only don't like to go alone.").await;
    let n = s.ask(elsbeth, "I'll walk behind you. But don't look round until we're there. Promise me. I'd be so embarrassed.", &["I promise.", "I have to go."]).await;
    if n != Some(0) {
        return n.is_some();
    }
    s.reach(120.0);
    let p = s.p().location;
    let ahead = facing(&p, &s.at()) as f64;
    let spot = [0.0, 25.0, -25.0, 50.0, -50.0, 80.0, -80.0].into_iter().map(|t| along(&s.at(), ahead + t, 46.0)).find_map(|l| crate::land::ground(l.dimension, l.x as i32, l.z as i32).filter(|g| !g.wet && !g.built && !g.tree).map(|g| Location { y: g.y as f64 + 1.0, ..l })).unwrap_or(s.on(0.0, -40.0));
    let home = s.ground(&spot);
    s.block("cobblestone_wall", home.offset(1.6, 0.0, 0.0), [1.0, 1.4, 1.0]);
    s.block("soul_lantern", home.offset(1.6, 1.4, 0.0), [1.0; 3]);
    s.every(40, move |s| {
        s.dust("soul_fire_flame", &home.offset(1.6, 2.0, 0.0), 2, 0.1, 0.01);
        s.dust("end_rod", &home.offset(1.6, 3.5, 0.0), 2, 0.1, 0.02);
    });
    s.mutter(elsbeth, "There, the blue light. I'm right behind you.");
    // One has a moment to turn towards the light.
    s.until(160, || s.looks_at(&home, 40.0) && !s.looks_at(&s.place(elsbeth), 60.0)).await;
    let mut step = 0;
    let mut looked = false;
    let mut seen = 0;
    let lines = ["You walk just like him.", "It's cold, isn't it? I always forget.", "Are you still not looking? Good.", "There used to be a gate here.", "Nearly. I can smell the bread."];
    let mut said = 0;
    let arrived = s
        .until(2_400, || {
            step += 1;
            let p = s.p().location;
            let behind = s.ground(&along(&p, facing(&home, &p) as f64, 2.6));
            if flat(&s.place(elsbeth), &behind) > 1.0 {
                s.move_to(elsbeth, Location { yaw: facing(&behind, &p), pitch: 0.0, ..behind });
            }
            if step % 9 == 0 {
                s.sound("block.grass.step", &behind, 0.7, 1.2);
            }
            if step % 130 == 60 {
                s.sound("block.amethyst_block.chime", &behind, 0.5, 0.7);
                s.p().send_action_bar(&format!("§7Behind you: §f\"{}\"", lines[said % lines.len()]));
                said += 1;
            }
            seen = if step > 20 && s.looks_at(&s.place(elsbeth), 48.0) { seen + 1 } else { 0 };
            looked = seen >= 3;
            looked || flat(&p, &home) < 4.0
        })
        .await;
    if looked {
        let l = s.place(elsbeth);
        s.sound("entity.allay.death", &l, 1.0, 0.6);
        s.mutter(elsbeth, "Oh.");
        s.wait(26).await;
        s.dust("white_ash", &l.offset(0.0, 1.0, 0.0), 120, 0.4, 0.02);
        s.dust("cloud", &l.offset(0.0, 1.0, 0.0), 12, 0.3, 0.01);
        s.remove(elsbeth);
        s.item("minecraft:lily_of_the_valley", l, 0.7, true);
        s.sound("block.fire.extinguish", &home, 1.0, 0.6);
        s.hint("§7Nobody is there. A few flowers lie in the grass.");
        s.gift("lily_of_the_valley", 3);
        s.wait(100).await;
        return true;
    }
    if !arrived {
        return true;
    }
    // Home is a stone with moss on it.
    let stone = s.ground(&home.offset(0.0, 0.0, 0.0));
    s.block("mossy_stone_bricks", stone, [0.9, 1.1, 0.25]);
    s.block("mossy_cobblestone", stone, [1.1, 0.2, 0.5]);
    s.sound("block.bell.resonate", &home, 1.0, 0.8);
    s.p().send_action_bar("§7Behind you: §f\"This is it. You can look now.\"");
    s.until(200, || s.looks_at(&s.place(elsbeth), 40.0)).await;
    s.words("§7Elsbeth Marr\n§8She was on her way home", stone.offset(0.0, 1.3, 0.0), 0.7);
    s.say(elsbeth, "You kept your promise. Do you know how many don't?").await;
    let l = s.place(elsbeth);
    for k in 0..12 {
        s.move_to(elsbeth, l.offset(0.0, k as f64 * 0.12, 0.0));
        s.dust("end_rod", &l.offset(0.0, 1.0 + k as f64 * 0.12, 0.0), 4, 0.3, 0.01);
        s.wait(2).await;
    }
    s.remove(elsbeth);
    s.sound("block.amethyst_block.resonate", &l, 1.5, 1.2);
    s.did("elsbeth_home");
    s.give(ItemStack::new("minecraft:gold_nugget", 1).named("§eElsbeth's Ring").lore("§7It is still warm").enchant("minecraft:unbreaking", 1));
    s.gift("golden_apple", 2);
    s.feel("regeneration", 15, 1);
    s.learn(45);
    s.wait(120).await;
    true
}

pub async fn campfire(s: Stage) -> bool {
    let fire = s.at();
    let flame = s.block("campfire[lit=true]", fire, [1.0; 3]);
    let sideways = matches!(((fire.yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    let log = if sideways { "spruce_log[axis=x]" } else { "spruce_log[axis=z]" };
    let size = if sideways { [2.2, 0.55, 0.6] } else { [0.6, 0.55, 2.2] };
    s.block(log, s.on(0.0, -2.3), size);
    let seat = s.on(0.0, 2.3);
    s.block(log, seat, size);
    let old = s.still("tolliver", "Old Tolliver", Location { yaw: fire.yaw, ..s.on(0.0, -1.9) }, NpcPose::Standing);
    s.holds(old, "minecraft:bowl");
    let lit = std::rc::Rc::new(std::cell::Cell::new(true));
    let burns = lit.clone();
    s.every(24, move |s| {
        if burns.get() {
            s.sound("block.campfire.crackle", &fire, 1.6, 1.0);
            s.dust("campfire_cosy_smoke", &fire.offset(0.0, 0.8, 0.0), 1, 0.1, 0.03);
            s.dust("flame", &fire.offset(0.0, 0.4, 0.0), 3, 0.15, 0.01);
        }
    });
    if !s.hail(old, &["There's room by the fire, if you want it.", "It's only stew. It won't bite."], 6.0, 1_100).await {
        return false;
    }
    let n = s.ask(old, "Sit, sit. You'll want to hear this one, going the way you're going.", &["Sit down.", "I can't stay."]).await;
    if n != Some(0) {
        s.say(old, "No. The last one couldn't, either.").await;
        return n.is_some();
    }
    // They really sit, on something that is not seen.
    let stool = s.mob("minecraft:text_display", "The seat", Location { yaw: facing(&seat, &fire), pitch: 0.0, ..seat.offset(0.0, 0.45, 0.0) }, "{text:{text:\"\"},background:0}");
    let _ = server::mount(s.p().id, stool.0);
    s.gift("mushroom_stew", 1);
    let far = |s: &Stage, turn: f64, l: f64| s.round(turn, l);
    s.say(old, "Forty years I hunted this stretch. Deer, mostly. And one winter, something that wasn't.").await;
    s.wait(16).await;
    s.sound("entity.wolf.howl", &far(&s, 150.0, 22.0), 2.0, 0.7);
    s.wait(40).await;
    s.say(old, "It never came close. That was the thing. You'd only hear it when you'd stopped walking.").await;
    let step = far(&s, 190.0, 11.0);
    for _ in 0..3 {
        s.sound("block.sweet_berry_bush.break", &step, 1.2, 0.6);
        s.wait(22).await;
    }
    s.say(old, "Don't turn round. It's shy of faces.").await;
    // Eyes, at the edge of the light.
    let eyes: Vec<Who> = [130.0, 230.0, 165.0].iter().map(|t| s.words("§e•  •", far(&s, *t, 13.0).offset(0.0, 1.3, 0.0), 0.9)).collect();
    s.say(old, "So one night I made my fire big, and I sat with my back to a stone, and I waited for it to come and sit across from me.").await;
    eyes.iter().for_each(|e| s.remove(*e));
    s.sound("entity.phantom.flap", &far(&s, 180.0, 6.0), 1.0, 0.5);
    s.wait(30).await;
    s.sound("block.fire.extinguish", &fire, 0.6, 0.8);
    s.change_block(flame, "soul_campfire[lit=true]");
    s.say(old, "And it did.").await;
    s.wait(24).await;
    s.say(old, "It had the manners to offer me some stew.").await;
    s.wait(30).await;
    // And then nobody is there, and never was.
    lit.set(false);
    s.sound("entity.warden.heartbeat", &fire, 2.0, 0.6);
    s.sound("block.fire.extinguish", &fire, 1.5, 0.6);
    s.change_block(flame, "campfire[lit=false]");
    s.dust("large_smoke", &fire.offset(0.0, 0.5, 0.0), 30, 0.3, 0.02);
    s.dust("large_smoke", &s.place(old).offset(0.0, 1.0, 0.0), 20, 0.3, 0.02);
    let where_he_sat = s.place(old);
    s.remove(old);
    s.feel("blindness", 2, 0);
    s.wait(50).await;
    s.item("minecraft:iron_sword", where_he_sat, 0.9, true);
    s.hint("§7The ashes are cold. They have been for years.");
    server::dismount(s.p().id);
    let knife = s.grip("Something in the grass", where_he_sat, 1.4, 0.8);
    if s.clicked(knife, 700).await || s.away(knife) < 5.0 {
        s.give(ItemStack::new("minecraft:iron_sword", 1).named("§rTolliver's Skinning Knife").lore("§7Rusted through, and sharp as ever").enchant("minecraft:looting", 2).enchant("minecraft:sharpness", 2));
    }
    s.learn(35);
    true
}

pub async fn star(s: Stage) -> bool {
    let fall = s.at();
    // It comes down over the player's head.
    let from = land_line(&s.p().location, &fall);
    s.sound("entity.firework_rocket.launch", &s.p().location, 1.6, 0.5);
    let body = s.block("pearlescent_froglight", from, [1.1; 3]);
    let _ = server::merge_entity_data(body.0, "{brightness:{sky:15,block:15}}");
    for k in 0..=26 {
        let f = k as f64 / 26.0;
        let l = Location { x: from.x + (fall.x - from.x) * f, y: from.y + (fall.y - from.y) * f, z: from.z + (fall.z - from.z) * f, ..fall };
        s.move_to(body, Location { yaw: 0.0, pitch: 0.0, ..l });
        s.dust("end_rod", &l, 14, 0.25, 0.02);
        s.dust("firework", &l, 6, 0.15, 0.03);
        s.wait(2).await;
    }
    s.sound("entity.generic.explode", &fall, 5.0, 1.4);
    s.sound("block.amethyst_cluster.break", &fall, 4.0, 0.6);
    s.dust("explosion", &fall.offset(0.0, 0.5, 0.0), 3, 0.6, 0.0);
    for k in 0..7 {
        let l = s.ground(&along(&fall, k as f64 * 51.0, 1.3 + (k % 2) as f64 * 0.5));
        s.block(["blackstone", "magma_block", "basalt"][k % 3], l, [0.7, 0.35, 0.7]);
    }
    s.remove(body);
    let body = s.block("pearlescent_froglight", fall.offset(0.0, 0.35, 0.0), [0.45; 3]);
    let _ = server::merge_entity_data(body.0, "{brightness:{sky:15,block:15}}");
    let grip = s.grip("A fallen star", fall, 1.3, 1.4);
    s.every(6, move |s| {
        if s.is_there(body) {
            s.dust("end_rod", &s.place(body).offset(0.0, 0.4, 0.0), 1, 0.3, 0.02);
        }
    });
    // A pillar of light tells where, for whoever looked the other way.
    let beam = s.block("white_stained_glass", fall.offset(0.0, 0.8, 0.0), [0.22, 46.0, 0.22]);
    let _ = server::merge_entity_data(beam.0, "{brightness:{sky:15,block:15}}");
    s.every(20, move |s| {
        if s.is_there(grip) {
            for k in 0..8 {
                s.dust("end_rod", &fall.offset(0.0, 2.0 + k as f64 * 2.5, 0.0), 1, 0.05, 0.0);
            }
        }
    });
    let mut hum = 0;
    s.events();
    let found = s
        .until(1_800, || {
            hum += 1;
            if hum % 45 == 0 {
                s.sound("block.amethyst_block.resonate", &fall, 2.5, 1.0 + (hum % 4) as f32 * 0.12);
            }
            s.events().iter().any(|e| matches!(e, Event::Click { on, .. } | Event::Blow { on, .. } if *on == grip))
        })
        .await;
    if !found {
        s.puff(body);
        s.remove(beam);
        return s.away(grip) < 20.0;
    }
    s.remove(grip);
    s.remove(beam);
    s.sound("entity.allay.item_taken", &fall, 1.0, 1.3);
    s.hint("§7It is warm. It hums louder when you lift your arms.");
    // It floats beside whoever carries it.
    let mut a = 0.0f64;
    let (mut jumps, mut on_ground, mut still) = (0, true, 0);
    let mut chosen = 0;
    s.until(1_500, || {
        a += 0.14;
        let p = s.p();
        s.move_to(body, Location { yaw: 0.0, pitch: 0.0, ..p.location.offset(a.cos() * 0.9, 1.5 + (a * 1.7).sin() * 0.15, a.sin() * 0.9) });
        // Thrown up by jumping, kept by crouching.
        let ground = server::on_ground(p.id);
        if on_ground && !ground && !p.sneaking {
            jumps += 1;
            s.sound("block.amethyst_block.chime", &p.location, 1.0, 0.8 + jumps as f32 * 0.25);
        }
        on_ground = ground;
        still = if p.sneaking { still + 1 } else { 0 };
        if s.now().is_multiple_of(70) {
            s.hint(if (a as i32) % 2 == 0 { "§7Jump three times to throw it back" } else { "§7Hold §fsneak§7 to put it in your bag" });
        }
        chosen = if jumps >= 3 { 1 } else if still > 28 { 2 } else { 0 };
        chosen > 0
    })
    .await;
    let l = s.place(body);
    match chosen {
        1 => {
            s.sound("entity.firework_rocket.launch", &l, 1.5, 0.8);
            for k in 0..30 {
                let up = l.offset(0.0, (k as f64).powf(1.6) * 0.35, 0.0);
                s.move_to(body, Location { yaw: 0.0, pitch: 0.0, ..up });
                s.dust("end_rod", &up, 8, 0.1, 0.02);
                s.wait(2).await;
            }
            s.remove(body);
            s.sound("entity.firework_rocket.twinkle", &s.p().location, 1.5, 1.0);
            for k in 0..10 {
                s.dust("firework", &l.offset((k as f64 * 1.3).sin() * 5.0, 24.0, (k as f64 * 1.3).cos() * 5.0), 12, 0.5, 0.1);
            }
            s.did("star_back");
            s.wait(50).await;
            // One gets a wish for that.
            s.hint("§7Up there, one of them is winking.");
            s.feel("luck", 600, 1);
            s.feel("night_vision", 300, 0);
            s.learn(40);
            s.wait(60).await;
            let l = s.round(20.0, 3.0);
            s.sound("entity.item.pickup", &l, 1.0, 0.6);
            s.dust("end_rod", &l.offset(0.0, 0.6, 0.0), 20, 0.3, 0.03);
            s.gift("diamond", 2);
        }
        2 => {
            s.did("star_kept");
            s.sound("block.beacon.deactivate", &l, 1.0, 1.2);
            s.remove(body);
            s.hint("§7The humming stops.");
            s.give(ItemStack::new("minecraft:glowstone_dust", 1).named("§eA Cold Star").lore("§7It was warm when you found it").components("{\"minecraft:enchantment_glint_override\":1b}"));
            s.gift("diamond", 1);
            s.gift("glowstone", 6);
            s.learn(12);
            server::set_weather(Weather::Rain, Some(2_400));
        }
        _ => s.puff(body),
    }
    s.wait(60).await;
    true
}

/// Where in the sky something comes from that goes over one place and lands at another.
fn land_line(over: &Location, at: &Location) -> Location {
    let back = facing(at, over) as f64;
    let l = along(over, back, 30.0);
    Location { y: over.y + 55.0, ..l }
}

pub async fn market(s: Stage) -> bool {
    let stalls = [(-4.4, 0.4, "purple_wool"), (0.0, -2.2, "black_wool"), (4.4, 0.4, "blue_wool")];
    let sideways = matches!(((s.at().yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    let size = |long: f64, high: f64, deep: f64| if sideways { [long, high, deep] } else { [deep, high, long] };
    let mut folk = Vec::new();
    for (n, (x, z, cloth)) in stalls.into_iter().enumerate() {
        let l = s.on(x, z);
        s.block("dark_oak_planks", put(&l, 0.0, 0.0, 0.9), size(2.4, 0.9, 0.7));
        s.block(cloth, l.offset(0.0, 2.7, 0.0), size(2.8, 0.12, 2.4));
        for side in [-1.2, 1.2] {
            s.block("dark_oak_fence", put(&l, side, 0.0, 0.9), [1.0, 2.7, 1.0]);
            s.block("lantern[hanging=true]", put(&l, side, 1.9, 1.1), [0.9; 3]);
        }
        let ware = ["minecraft:phantom_membrane", "minecraft:clock", "minecraft:spyglass"][n];
        s.item(ware, put(&l, 0.0, 0.95, 0.9), 0.6, true);
        folk.push(s.still(["hood_a", "hood_b", "hood_c"][n], "", Location { yaw: s.at().yaw, ..l }, NpcPose::Standing));
        if let Some(npc) = server::get_npc(folk[n].0) {
            let _ = server::set_npc(folk[n].0, &Npc { watches: 14.0, ..npc });
        }
    }
    let mid = s.at();
    s.every(90, move |s| {
        s.sound("block.note_block.chime", &mid, 2.4, [0.6, 0.75, 0.9][(s.now() / 90 % 3) as usize]);
    });
    let item = |id: &str, n: u8| ItemStack::new(&format!("minecraft:{id}"), n);
    let wares: [Vec<TradeOffer>; 3] = [
        vec![
            TradeOffer::new(item("rotten_flesh", 24), item("golden_carrot", 6)).times(2),
            TradeOffer::new(item("bone", 12), item("experience_bottle", 6)).times(2),
            TradeOffer::new(item("spider_eye", 8), item("ender_pearl", 2)).times(2),
            TradeOffer::new(item("dirt", 64), item("dirt", 1).named("§rGood Dirt").lore("§7From before")).times(1),
        ],
        vec![
            TradeOffer::new(item("clock", 1), item("emerald", 9)).times(1),
            TradeOffer::new(item("poisonous_potato", 1), item("diamond", 1)).times(2),
            TradeOffer::new(item("emerald", 12), item("name_tag", 1)).times(2),
            TradeOffer::new(item("feather", 16), item("elytra", 1).named("§rSomebody's Old Wings").components("{\"minecraft:damage\":400}")).and(item("diamond", 12)).times(1),
        ],
        vec![
            TradeOffer::new(item("emerald", 5), item("lantern", 1).named("§rA Lantern That Was Here Before You")).times(1),
            TradeOffer::new(item("glass_bottle", 3), item("honey_bottle", 3)).times(2),
            TradeOffer::new(item("emerald", 9), item("spyglass", 1).named("§rThe Other Eye").enchant("minecraft:unbreaking", 1)).times(1),
            TradeOffer::new(item("lapis_lazuli", 16), item("amethyst_shard", 12)).times(3),
        ],
    ];
    if !s
        .until(1_400, || {
            if s.now().is_multiple_of(200) && flat(&s.p().location, &mid) > 12.0 {
                s.hint("§7There are lights ahead that were not there before.");
            }
            folk.iter().any(|f| s.away(*f) < 7.0)
        })
        .await
    {
        return false;
    }
    s.words("§7We do not say where it is from", s.on(0.0, -1.0).offset(0.0, 3.2, 0.0), 0.8);
    s.events();
    // It stays for a while, or until somebody lifts a hand against it.
    let mut bought = false;
    let mut struck = false;
    s.until(4_200, || {
        for e in s.events() {
            match e {
                Event::Click { by, on } => {
                    if let (Some(n), Some(p)) = (folk.iter().position(|f| *f == on), server::get_player(by)) {
                        bought = true;
                        if s.now() > 0 && p.open_trades("...", &wares[n]).is_err() {
                            s.sound("entity.enderman.ambient", &mid, 0.6, 0.6);
                        }
                    }
                }
                Event::Blow { on, .. } => struck |= folk.contains(&on),
                _ => {}
            }
        }
        struck || flat(&s.p().location, &mid) > 40.0 || !(12_500..23_200).contains(&(server::time_of_day() % 24_000))
    })
    .await;
    for f in &folk {
        s.sound("block.candle.extinguish", &s.place(*f), 1.6, 0.7);
        s.wait(12).await;
        s.dust("large_smoke", &s.place(*f).offset(0.0, 1.0, 0.0), 24, 0.5, 0.02);
        s.remove(*f);
    }
    s.sound("block.fire.extinguish", &mid, 1.5, 0.5);
    if struck {
        s.feel("darkness", 6, 0);
    } else if bought {
        s.learn(15);
    }
    true
}

pub async fn funeral(s: Stage) -> bool {
    // Four of them carry him across the way, two before and two behind.
    let line = |x: f64, side: f64| s.on(x, 4.0 + side);
    let mut x = -15.0;
    let places = [(1.3, 0.7), (1.3, -0.7), (-1.3, 0.7), (-1.3, -0.7)];
    let men: Vec<Who> = places.iter().map(|(dx, side)| s.still("bearer", "", line(x + dx, *side), NpcPose::Standing)).collect();
    let first = s.still("bearer", "", line(x + 4.0, 0.0), NpcPose::Standing);
    s.holds(first, "minecraft:lantern");
    let sideways = matches!(((s.at().yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    let size = |long: f64, high: f64, deep: f64| if sideways { [long, high, deep] } else { [deep, high, long] };
    let coffin = s.block("dark_oak_planks", line(x, 0.0).offset(0.0, 1.35, 0.0), size(2.3, 0.55, 0.8));
    let lid = s.block("spruce_planks", line(x, 0.0).offset(0.0, 1.9, 0.0), size(2.1, 0.12, 0.6));
    let (mut bowed, mut struck, mut near) = (0, false, false);
    let mut beat = 0;
    s.events();
    s.until(1_900, || {
        beat += 1;
        let p = s.p();
        let mid = line(x, 0.0);
        let far = flat(&p.location, &mid);
        near |= far < 16.0;
        let blocked = flat(&p.location, &line(x + 4.6, 0.0)) < 1.9;
        if !blocked && (near || beat % 2 == 0) {
            x += 0.09;
        }
        let ahead = facing(&line(0.0, 0.0), &line(1.0, 0.0));
        let sway = (beat as f64 * 0.16).sin() * 0.05;
        for (m, (dx, side)) in men.iter().zip(places) {
            s.move_to(*m, Location { yaw: ahead, pitch: 12.0, ..line(x + dx, side) });
        }
        s.move_to(first, Location { yaw: if blocked { facing(&line(x + 4.0, 0.0), &p.location) } else { ahead }, pitch: 0.0, ..line(x + 4.0, 0.0) });
        s.move_to(coffin, Location { yaw: 0.0, pitch: 0.0, ..mid.offset(0.0, 1.35 + sway, 0.0) });
        s.move_to(lid, Location { yaw: 0.0, pitch: 0.0, ..mid.offset(0.0, 1.9 + sway, 0.0) });
        if beat % 60 == 0 {
            s.sound("block.bell.use", &line(x + 4.0, 0.0), 2.6, 0.5);
        }
        if beat % 12 == 0 {
            s.sound("block.gravel.step", &mid, 1.0, 0.7);
        }
        if far < 13.0 && p.sneaking {
            bowed += 1;
        }
        struck |= s.events().iter().any(|e| matches!(e, Event::Blow { on, .. } if men.contains(on) || *on == first));
        struck || x > 15.0
    })
    .await;
    if struck {
        // All of them turn their heads.
        let p = s.p().location;
        for m in men.iter().chain([&first]) {
            s.turn(*m, &p);
        }
        s.sound("entity.enderman.stare", &p, 0.8, 0.5);
        s.wait(50).await;
        for w in men.iter().chain([&first, &coffin, &lid]) {
            s.dust("large_smoke", &s.place(*w).offset(0.0, 1.0, 0.0), 12, 0.3, 0.01);
            s.remove(*w);
        }
        s.feel("darkness", 8, 0);
        s.feel("unluck", 300, 0);
        s.wait(40).await;
        return true;
    }
    if bowed > 40 {
        // The last one stays behind for a moment.
        let last = men[2];
        let l = s.place(last);
        s.move_to(last, Location { yaw: facing(&l, &s.p().location), pitch: 0.0, ..l });
        s.mutter(last, "He'd have liked that.");
        s.wait(56).await;
        s.gift("gold_ingot", 4);
        s.feel("luck", 600, 0);
        s.learn(25);
    }
    for w in men.iter().chain([&first, &coffin, &lid]) {
        s.dust("cloud", &s.place(*w).offset(0.0, 1.0, 0.0), 6, 0.4, 0.01);
        s.remove(*w);
    }
    near
}
