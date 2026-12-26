//! Powder, spyglasses, benches: with Powderkeg, Farsight, Pastimes and Handiwork.

use super::fields::step;
use super::thanks;
use crate::land::{self, along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

/// A blast that hurts nobody.
fn boom(s: &Stage, at: &Location) {
    s.sound("powderkeg:cannon", at, 2.5, 1.0);
    s.dust("explosion_emitter", at, 1, 0.0, 0.0);
    s.dust("campfire_cosy_smoke", at, 24, 0.8, 0.05);
}

pub async fn cannonball(s: Stage) -> bool {
    s.reach(130.0);
    let gun = s.on(1.5, -0.5);
    let gun = Location { yaw: 0.0, pitch: 0.0, ..gun };
    // Where there is open ground to come down on: square to the world, like the gun.
    let good = |yaw: f64| (0..=5).all(|k| land::ground(gun.dimension, along(&gun, yaw, 18.0 + k as f64).x.floor() as i32, along(&gun, yaw, 18.0 + k as f64).z.floor() as i32).is_some_and(|g| !g.wet && !g.built && (g.y as f64 - gun.y).abs() < 6.0));
    let ways: Vec<f64> = [90.0, -90.0, 180.0, 0.0].into_iter().map(|t| s.at().yaw as f64 + t).filter(|y| good(*y)).collect();
    let Some(&way) = ways.first() else { return false };
    let side = ["south", "west", "north", "east"][((way.rem_euclid(360.0) + 45.0) / 90.0) as usize % 4];
    s.block(&format!("powderkeg:cannon[facing={side},bare=false]"), gun, [2.2; 3]);
    let mark = s.ground(&along(&gun, way, 20.0));
    let mark = Location { yaw: 0.0, pitch: 0.0, ..mark };
    for (block, wide, high) in [("red_wool", 7.0, 0.06), ("white_wool", 4.6, 0.09), ("red_wool", 2.2, 0.12)] {
        s.block(block, mark, [wide, high, wide]);
    }
    s.block("hay_block", mark.offset(0.0, 0.0, 0.0), [1.4, 0.35, 1.4]);
    let boss = s.person("barnabas", "Barnabas the Great", s.on(-1.0, 1.0));
    s.holds(boss, "minecraft:torch");
    if !s.hail(boss, &["You! You look about the right size!", "Roll up! Yes, you! There's nobody else!"], 6.0, 1_200).await {
        return false;
    }
    let n = s.ask(boss, "I need a human cannonball. The last one resigned. In the air, he resigned.", &["Load me up.", "Has anybody been hurt?", "No. Goodbye."]).await;
    match n {
        None => return true,
        Some(0) => {}
        Some(1) => {
            s.say(boss, "Define \"hurt\".").await;
            if s.ask(boss, "It's one push of a torch, and you get to see your house from up there.", &["Fine. Load me up.", "No."]).await != Some(0) {
                s.say(boss, "Then I'll use the goat again.").await;
                return true;
            }
        }
        Some(_) => {
            s.say(boss, "Then I'll use the goat again. She's very good. She just won't bow afterwards.").await;
            return true;
        }
    }
    s.mutter(boss, "In you get! Arms down! JUMP when the powder's right: not too little, not too much!");
    let mut tries = 0;
    loop {
        tries += 1;
        s.sound("powderkeg:load_big", &gun, 1.4, 1.0);
        // One stands at the muzzle, and comes back there if one wanders off.
        let muzzle = Location { yaw: way as f32, pitch: -30.0, ..along(&gun, way, 0.9).offset(0.0, 1.25, 0.0) };
        let stool = s.block("spruce_planks", Location { yaw: 0.0, pitch: 0.0, ..muzzle.offset(0.0, -0.2, 0.0) }, [0.9, 0.18, 0.9]);
        server::teleport(s.player(), Location { pitch: 8.0, ..muzzle });
        s.wait(2).await;
        let seat = s.seat(Who(s.player()), muzzle.offset(0.0, 0.1, 0.0));
        s.events();
        let t0 = s.now();
        let speed = 58.0 + s.unit() * 14.0;
        let (mut power, mut set) = (0.0f64, false);
        s.until(700, || {
            power = (((s.now() - t0) as f64 / speed).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            let n = (power * 24.0).round() as usize;
            let bar: String = (0..25).map(|k| if k == n { "§f█" } else if (15..=17).contains(&k) { "§a|" } else if (12..=20).contains(&k) { "§e|" } else { "§8|" }).collect();
            s.hint(&format!("§7Powder {bar} §7Jump to fire!"));
            let keys = server::held_keys(s.player()).is_some_and(|k| k.jump);
            // (On some devices a jump is also how one gets off.)
            set = s.now() > t0 + 30 && (keys || server::vehicle(s.player()).is_none() || s.events().iter().any(|e| matches!(e, Event::Click { .. } | Event::Blow { .. })));
            set
        })
        .await;
        s.remove(seat);
        s.remove(stool);
        if !set {
            s.say(boss, "Cold feet? The last one had those. Well, he had them after.").await;
            return true;
        }
        s.sound("powderkeg:fuse", &gun, 1.4, 1.0);
        s.shout(boss, "Three! Two!");
        s.wait(16).await;
        boom(&s, &muzzle);
        // 16 of 24 is just right.
        let off = power * 24.0 - 16.0;
        let far = 20.0 + off * 1.15;
        s.feel("resistance", 9, 4);
        let to = along(&Location { x: 0.0, y: 0.0, z: 0.0, ..muzzle }, way, 1.0);
        let (id, t1) = (s.player(), s.now());
        server::teleport(id, Location { yaw: way as f32, pitch: -10.0, ..muzzle.offset(0.0, 0.3, 0.0) });
        s.wait(2).await;
        // Air takes 9 parts of 100 off the way ahead each tick, and the flight is long.
        let flat_speed = (far - 0.9) * 0.09;
        server::set_velocity(id, Vec3::new(to.x * flat_speed, 1.55, to.z * flat_speed));
        s.sound("entity.firework_rocket.launch", &muzzle, 2.0, 0.7);
        // At the top it is seen to that one comes down where the powder said: every client flies a little differently.
        let goal = along(&gun, way, far);
        let (mut high, mut falls) = (f64::MIN, false);
        s.until(200, || {
            let p = s.p().location;
            if s.now() % 4 == 0 {
                s.dust("campfire_cosy_smoke", &p, 2, 0.1, 0.01);
            }
            if !falls && p.y > gun.y + 4.0 && p.y < high {
                falls = true;
                server::set_velocity(id, Vec3::new((goal.x - p.x) * 0.096, -0.1, (goal.z - p.z) * 0.096));
            }
            high = high.max(p.y);
            s.now() > t1 + 24 && (server::on_ground(id) || p.y < gun.y - 8.0)
        })
        .await;
        let l = s.p().location;
        let miss = flat(&l, &mark);
        s.dust("block{block_state:\"minecraft:hay_block\"}", &l, 40, 0.6, 0.2);
        s.sound("block.grass.fall", &l, 1.6, 0.6);
        if miss <= 2.6 {
            for k in 0..3 {
                s.sound("entity.firework_rocket.blast", &mark, 2.0, 0.9 + k as f32 * 0.15);
                s.dust("firework", &mark.offset(0.0, 3.0, 0.0), 40, 0.6, 0.18);
                s.wait(8).await;
            }
            s.leave_to(boss, &s.ground(&along(&mark, way + 180.0, 3.0)), 1.6);
            let boss = {
                s.wait(50).await;
                s.person("barnabas", "Barnabas the Great", s.ground(&along(&mark, facing(&mark, &gun) as f64, 3.4)))
            };
            s.did("cannonball");
            s.say(boss, "On the SPOT! Did you see that? Did ANYBODY see that? Nobody. Typical.").await;
            s.say(boss, "Your wages. And your hat. Everybody who lands it gets the hat.").await;
            s.give(ItemStack::new("minecraft:golden_helmet", 1).named("§rThe Cannonball's Hat").enchant("minecraft:blast_protection", 4).enchant("minecraft:unbreaking", 3));
            s.gift("emerald", 6);
            s.gift("firework_rocket", 12);
            s.learn(36);
            s.wait(70).await;
            return true;
        }
        s.shout(boss, if far < 20.0 { "Too little! You went PLOP!" } else { "Too much! Come back! You're in the next village!" });
        if tries == 3 {
            s.wait(70).await;
            s.shout(boss, "Never mind! Same time tomorrow! Keep the change!");
            s.gift("emerald", 3);
            s.gift("firework_rocket", 6);
            s.learn(14);
            s.wait(70).await;
            return true;
        }
        s.wait(60).await;
        s.hint("§7Go back to Barnabas for another go, or walk on.");
        if !s.until(900, || s.away(boss) < 6.0).await {
            return true;
        }
        if s.ask(boss, "Again? You were lovely in the middle bit.", &["Again!", "That will do."]).await != Some(0) {
            s.gift("firework_rocket", 4);
            s.learn(8);
            return true;
        }
    }
}

pub async fn fuse(s: Stage) -> bool {
    let keg = Location { yaw: 0.0, pitch: 0.0, ..s.at() };
    s.block("powderkeg:powder_keg", keg, [1.0; 3]);
    s.block("powderkeg:powder_keg", keg.offset(0.8, 0.0, -0.6), [0.9; 3]);
    let ignaz = s.still("ignaz", "Ignaz", Location { yaw: s.at().yaw, ..keg.offset(0.0, 0.5, 0.0) }, NpcPose::Standing);
    let stool = s.seat(ignaz, Location { yaw: s.at().yaw, ..keg.offset(0.0, 0.95, 0.0) });
    // Three trails of powder, winding away from the keg.
    let trails: Vec<Vec<Location>> = [70.0, -70.0, 10.0]
        .iter()
        .map(|t| {
            let mut l = along(&keg, s.at().yaw as f64 + t, 1.1);
            let mut way = s.at().yaw as f64 + t;
            (0..16)
                .map(|k| {
                    way += ((k as f64 * 0.9 + t).sin()) * 24.0;
                    l = s.ground(&along(&l, way, 0.62));
                    Location { yaw: 0.0, pitch: 0.0, ..l }
                })
                .collect()
        })
        .collect();
    let grains: Vec<Vec<Who>> = trails.iter().map(|t| t.iter().map(|l| s.block("black_concrete_powder", l.offset(0.0, 0.01, 0.0), [0.5, 0.05, 0.5])).collect()).collect();
    if !s.hail(ignaz, &["Lovely day! Come and sit down! Mind the powder!", "I wouldn't stand there! Or there!"], 11.0, 1_100).await {
        return false;
    }
    s.say(ignaz, "I dropped my match. It's all right. It goes out by itself.").await;
    s.hint("§cThe powder burns! §7Get to the spark and stamp it out: stand on it.");
    let mut out = 0;
    for (n, trail) in trails.iter().enumerate() {
        let steps = trail.len();
        let spark = s.block("shroomlight", trail[steps - 1], [0.22; 3]);
        s.sound("item.flintandsteel.use", &trail[steps - 1], 1.4, 1.0);
        let mut at = steps - 1;
        let pace = [15, 12, 10][n];
        let mut beat = 0u32;
        let mut stamped = false;
        let mut lost = false;
        s.until(700, || {
            beat += 1;
            let l = trail[at];
            if beat.is_multiple_of(2) {
                s.dust("small_flame", &l.offset(0.0, 0.15, 0.0), 3, 0.1, 0.02);
                s.dust("smoke", &l.offset(0.0, 0.3, 0.0), 2, 0.08, 0.01);
            }
            if beat % 18 == 1 {
                s.sound("powderkeg:fuse", &l, 1.0, 1.1);
            }
            let p = s.p().location;
            if flat(&p, &l) < 0.95 && (p.y - l.y).abs() < 1.3 {
                stamped = true;
                return true;
            }
            if beat.is_multiple_of(pace) {
                s.change_block(grains[n][at], "gray_concrete_powder");
                if at == 0 {
                    lost = true;
                    return true;
                }
                at -= 1;
                s.move_to(spark, trail[at]);
            }
            false
        })
        .await;
        s.remove(spark);
        if lost || !stamped {
            break;
        }
        out += 1;
        s.sound("block.fire.extinguish", &trail[at], 1.2, 1.2);
        s.dust("campfire_cosy_smoke", &trail[at], 3, 0.1, 0.01);
        if n < 2 {
            s.say(ignaz, ["See? Went out by itself. Now, where did I put my other match...", "And that one, too. They always do. Oh, whoops."][n]).await;
        }
    }
    if out == 3 {
        s.wait(20).await;
        s.say(ignaz, "Three matches, and not one of them lit it. They don't make them like they used to.").await;
        let n = s.ask(ignaz, "You're out of breath. Were you dancing? You should sit down more.", &["I put them OUT.", "I like to dance."]).await;
        s.say(ignaz, if n == Some(1) { "I thought so. Lovely footwork. Here, get yourself some shoes." } else { "Put what out?" }).await;
        s.gift("emerald", 5);
        s.gift("gunpowder", 12);
        if s.chance(0.5) {
            thanks(&s, false);
        }
        s.learn(28);
        s.wait(60).await;
        return true;
    }
    // Nobody is hurt but his feelings.
    s.say(ignaz, "Huh. That one didn't.").await;
    s.remove(stool);
    s.remove(ignaz);
    boom(&s, &keg.offset(0.0, 0.5, 0.0));
    s.sound("entity.generic.explode", &keg, 2.5, 0.8);
    s.clear();
    let p = s.p().location;
    if flat(&p, &keg) < 7.0 {
        let to = along(&Location { x: 0.0, y: 0.0, z: 0.0, ..p }, facing(&keg, &p) as f64, 0.8);
        server::set_velocity(s.player(), Vec3::new(to.x, 0.5, to.z));
    }
    s.wait(50).await;
    let sooty = s.still("ignaz_sooty", "Ignaz", Location { yaw: facing(&keg, &p), ..keg }, NpcPose::Standing);
    for _ in 0..4 {
        s.dust("smoke", &keg.offset(0.0, 1.9, 0.0), 8, 0.15, 0.01);
        s.wait(12).await;
    }
    s.say(sooty, "...").await;
    s.say(sooty, "I've gone deaf. Say something. Did you say something?").await;
    s.say(sooty, "It's very peaceful. Here, have what's left of the other keg.").await;
    s.gift("gunpowder", 6 + out as u8 * 2);
    s.gift("charcoal", 5);
    s.learn(8 + out * 4);
    s.wait(60).await;
    true
}

pub async fn neighbours(s: Stage) -> bool {
    s.reach(120.0);
    // The other one lives across the way, in plain sight.
    let eye = s.at().offset(0.0, 1.6, 0.0);
    let far = [52.0, 46.0, 40.0, 34.0].into_iter().flat_map(|f| [55.0, -55.0, 75.0, -75.0, 100.0, -100.0, 35.0, -35.0].map(|t| (f, t))).find_map(|(f, turn)| {
        let l = along(&s.at(), s.at().yaw as f64 + 180.0 + turn, f);
        let g = land::ground(l.dimension, l.x.floor() as i32, l.z.floor() as i32).filter(|g| !g.built)?;
        let l = Location { y: (g.y + 1) as f64, ..l };
        let to = Vec3::new(l.x - eye.x, l.y + 2.4 - eye.y, l.z - eye.z);
        let long = (to.x * to.x + to.y * to.y + to.z * to.z).sqrt();
        (l.y - eye.y > -12.0 && server::raycast(eye, to, long, RayStops::BLOCKS, None).is_none()).then_some(l)
    });
    let Some(over) = far else { return false };
    let over = Location { yaw: facing(&over, &s.at()), pitch: 0.0, ..over };
    let ulf = s.still("ulf", "Ulf", over, NpcPose::Standing);
    let post = Location { yaw: 0.0, ..put(&over, 1.6, 0.0, 0.2) };
    s.block("oak_fence", post, [1.0, 2.0, 1.0]);
    let board = post.offset(0.0, 2.3, 0.0);
    let sign = |text: &str| {
        let on = s.words(text, board, 1.0);
        // Letters on brown wood.
        let _ = server::merge_entity_data(on.0, "{background:-9745877}");
        on
    };
    let old = s.person("albrecht", "Albrecht", s.on(0.0, 0.0));
    if !s.hail(old, &["You've got young eyes! Come here!", "What's he say? What's he SAY?"], 6.0, 1_100).await {
        return false;
    }
    s.say(old, "That's Ulf, over there. We don't speak. We've not spoken for nine years. We put up signs.").await;
    s.say(old, "Only my eyes have gone. Here, take the glass. What's he put up?").await;
    s.give(ItemStack::new("minecraft:spyglass", 1));
    s.look(old, &over);
    // What the sign says, and what one may claim that it says.
    let signs: [(&str, [&str; 3], &str); 3] = [
        ("YOUR GOAT\nIS UGLY", ["\"Your goat is ugly.\"", "\"Your coat is ugly.\"", "\"You got it, Ugly.\""], "She is NOT! She's got her mother's face! ...Well. That's true, about the mother."),
        ("STILL HAVE\nYOUR LADDER", ["\"Still have your letter.\"", "\"Still have your ladder.\"", "\"Sell me your ladder.\""], "NINE YEARS! I've been getting on the roof with a CHAIR!"),
        ("SOUP TONIGHT?\nI MADE TOO MUCH", ["\"Stop that light! It's too much.\"", "\"Soup? You eat too much.\"", "\"Soup tonight? I made too much.\""], ""),
    ];
    let mut wrong = 0;
    for (n, (text, picks, reply)) in signs.iter().enumerate() {
        let on = sign(text);
        s.sound("block.wood.place", &over, 2.5, 0.9);
        s.hint("§7Look over there through the spyglass, and read his sign. Then tell Albrecht.");
        let truth = [0, 1, 2][n];
        let Some(k) = s.ask(old, ["What's it say?", "He's changed it! What's it say now?", "And now? He's taking his time. What is it?"][n], picks).await else { return true };
        s.remove(on);
        if k != truth {
            wrong += 1;
            s.say(old, ["That doesn't sound like him. He's an idiot, but he can write.", "Why would he... What's that supposed to mean?", "He said WHAT? After nine years?"][n]).await;
            if n == 2 {
                s.shout(old, "SAME TO YOU, ULF!");
                s.wait(60).await;
                s.say(old, "Nine more years, then. Keep the glass. I've heard enough.").await;
                s.learn(10);
                s.wait(50).await;
                return true;
            }
        } else if n < 2 {
            s.say(old, reply).await;
            s.swing(old);
            s.mutter(old, ["Right. RIGHT. I'm writing back. \"SO IS YOUR FACE.\" There.", "\"KEEP IT. THE GOAT ATE YOUR FENCE.\" Ha! Put that in your pipe."][n]);
            s.wait(70).await;
        }
    }
    s.say(old, "...").await;
    s.say(old, "Soup.").await;
    s.wait(24).await;
    let n = s.ask(old, "What sort of soup? No, doesn't matter. What do I put? I've only got the one board left.", &["\"YES.\"", "\"NO. YOU STARTED IT.\""]).await;
    let wave = |s: &Stage| s.swing(ulf);
    if n == Some(1) {
        s.say(old, "Yes. He did. He did start it.").await;
        s.wait(30).await;
        s.say(old, "...I'll put yes. You're a bad influence.").await;
    } else {
        s.say(old, "Just \"yes\"? Nine years, and just... Yes. All right. Yes.").await;
    }
    wave(&s);
    s.shout(ulf, "ABOUT TIME!");
    s.wait(50).await;
    s.say(old, "Keep the glass. I'll see him fine from across a table.").await;
    s.gift("emerald", 4);
    s.learn(if wrong == 0 { 30 } else { 20 });
    s.leave_to(old, &over, 0.9);
    s.wait(100).await;
    true
}

pub async fn stare(s: Stage) -> bool {
    let turn = s.at().yaw as f64;
    let log = |front: f64| {
        let l = s.on(0.0, front);
        s.block("spruce_wood[axis=y]", Location { yaw: 0.0, ..l }, [0.9, 0.5, 0.9]);
        l
    };
    let (his, mine) = (log(-1.3), log(1.3));
    let gus = s.still("gus", "Gus", Location { yaw: turn as f32, ..his.offset(0.0, 0.5, 0.0) }, NpcPose::Standing);
    s.seat(gus, Location { yaw: turn as f32, pitch: 0.0, ..his.offset(0.0, 0.5, 0.0) });
    if !s.hail(gus, &["Forty years. Nobody's beaten me yet.", "Sit down, if you dare. Look me in the eye."], 5.0, 1_100).await {
        return false;
    }
    let n = s.ask(gus, "Whoever looks away first has lost. Five emeralds says it's you.", &["Sit down.", "I've got something in my eye."]).await;
    if n != Some(0) {
        if n.is_some() {
            s.say(gus, "That's what they all have.").await;
        }
        return n.is_some();
    }
    let me = Location { yaw: turn as f32 + 180.0, pitch: 0.0, ..mine.offset(0.0, 0.5, 0.0) };
    server::teleport(s.player(), me);
    s.wait(2).await;
    let stool = s.seat(Who(s.player()), me);
    let eyes = |s: &Stage| s.place(gus).offset(0.0, 1.35, 0.0);
    s.hint("§7Look him in the eyes. When you do, it begins.");
    if !s.until(400, || s.aims_at(&eyes(&s)) < 9.0).await {
        s.remove(stool);
        s.say(gus, "You haven't even started, and you've lost. That's a record.").await;
        return true;
    }
    s.mutter(gus, "Begin.");
    let start = s.now();
    let side = |t: f64, far: f64| along(&s.p().location, s.p().location.yaw as f64 + t, far);
    let mut done = 0;
    let mut off = 0;
    let mut bird: Option<(Who, Location)> = None;
    s.until(900, || {
        let t = s.now() - start;
        // Whatever happens round about, one keeps looking.
        let due = [70u64, 150, 230, 320, 410, 500];
        if done < due.len() && t >= due[done] {
            match done {
                0 => s.mutter(gus, "Your shoe's undone."),
                1 => {
                    s.sound("entity.creeper.primed", &side(180.0, 2.0), 1.6, 1.0);
                    s.sound("block.grass.step", &side(180.0, 1.5), 1.0, 1.0);
                }
                2 => {
                    let l = side(100.0, 3.0).offset(0.0, 1.6, 0.0);
                    bird = Some((s.block("orange_wool", l, [0.28, 0.1, 0.4]), l));
                    s.sound("entity.parrot.fly", &l, 1.2, 1.4);
                }
                3 => {
                    let l = side(120.0, 9.0).offset(0.0, 7.0, 0.0);
                    s.sound("entity.firework_rocket.large_blast", &l, 2.0, 1.0);
                    s.dust("firework", &l, 60, 0.6, 0.2);
                }
                4 => s.mutter(gus, "Is that your horse, going off with somebody?"),
                _ => {
                    s.sound("entity.villager.trade", &side(180.0, 5.0), 1.5, 1.2);
                    s.sound("block.chest.open", &side(150.0, 3.0), 1.4, 1.0);
                }
            }
            done += 1;
        }
        if let Some((b, l)) = &mut bird {
            // A butterfly, right through the middle.
            let to = side(((t as f64 - 230.0) / 90.0).clamp(0.0, 1.0) * -200.0 + 100.0, 1.6).offset(0.0, 1.5 + (t as f64 * 0.5).sin() * 0.25, 0.0);
            step(&s, *b, l, &to, 0.3);
            if t > 330 {
                s.remove(*b);
                bird = None;
            }
        }
        let aim = s.aims_at(&eyes(&s));
        off = if aim > 13.0 { off + 1 } else { 0 };
        if t % 10 == 0 {
            s.gauge("You stare", t as f64 / 600.0);
        }
        off > 7 || t >= 600 || server::vehicle(s.player()).is_none()
    })
    .await;
    if let Some((b, _)) = bird {
        s.remove(b);
    }
    s.remove(stool);
    if s.now() - start < 600 {
        s.sound("block.note_block.didgeridoo", &his, 1.4, 0.6);
        s.wait(20).await;
        s.say(gus, s.one(&["Ha. It's always the horse.", "You looked. They always look."])).await;
        let paid = s.take("emerald", 5);
        s.say(gus, if paid { "Forty years and a day." } else { "Not got five? Then you owe me a good story. Off you go, have one." }).await;
        s.learn(10);
        s.wait(50).await;
        return true;
    }
    // There is a reason why nobody ever beat him.
    s.wait(24).await;
    s.hint("§7He does not say anything.");
    s.wait(50).await;
    for _ in 0..2 {
        s.sound("entity.fox.sleep", &his, 2.0, 0.6);
        s.wait(44).await;
    }
    s.hint("§7He is asleep. The eyes are painted on his eyelids.");
    s.wait(60).await;
    s.clicked(gus, 300).await;
    s.say(gus, "Wha... did I win?").await;
    let n = s.ask(gus, "You're looking at me funny. What? What is it?", &["You were asleep.", "You won. I blinked."]).await;
    s.did("stare");
    if n == Some(1) {
        s.say(gus, "Thought so. ...You're a good loser. You know what? Have the money. I've got a whole sock of it.").await;
        s.gift("emerald", 8);
    } else {
        s.say(gus, "Forty years. FORTY. And you're the first one who stayed long enough to notice.").await;
        s.say(gus, "Five emeralds. And if you tell anybody, I'll find you. With my eyes open.").await;
        s.gift("emerald", 5);
        s.gift("ender_eye", 1);
    }
    s.learn(30);
    s.wait(60).await;
    true
}

pub async fn wrong_piece(s: Stage) -> bool {
    // What is on the bench: nine squares, which one is wrong and what lies there instead.
    let all: [(&str, [&str; 9], usize, &str, (&str, u8), &str); 6] = [
        ("a pickaxe", ["iron_ingot", "iron_ingot", "iron_ingot", "", "stick", "", "", "stick", ""], 7, "bone", ("iron_pickaxe", 1), "The BONE! That's why the dog follows me to work."),
        ("a cake", ["milk_bucket", "milk_bucket", "milk_bucket", "sugar", "egg", "sugar", "wheat", "wheat", "wheat"], 1, "powder_snow_bucket", ("cake", 1), "That's not milk. That explains the last cake. It explains the wedding."),
        ("a clock", ["", "gold_ingot", "", "gold_ingot", "redstone", "gold_ingot", "", "gold_ingot", ""], 3, "copper_ingot", ("clock", 1), "Copper! No wonder it went green and ran backwards."),
        ("a bow", ["", "stick", "string", "stick", "", "string", "", "stick", "string"], 5, "cobweb", ("bow", 1), "A cobweb? It did feel sticky. I thought that was quality."),
        ("a bookshelf", ["oak_planks", "oak_planks", "oak_planks", "book", "book", "book", "oak_planks", "oak_planks", "oak_planks"], 4, "brick", ("bookshelf", 3), "That's a brick. I've been trying to read that for a week."),
        ("a compass", ["", "iron_ingot", "", "iron_ingot", "redstone", "iron_ingot", "", "iron_ingot", ""], 4, "sweet_berries", ("compass", 1), "A berry. So THAT'S why it always points at the bear."),
    ];
    let bench = Location { yaw: 0.0, pitch: 0.0, ..s.at() };
    s.block("crafting_table", bench, [1.9, 0.9, 1.9]);
    let cleat = s.person("cleat", "Cleat", s.on(0.0, -1.9));
    s.holds(cleat, "minecraft:iron_axe");
    if !s.hail(cleat, &["It's all THERE. Why won't it go?", "You! Do you know anything about anything?"], 4.8, 1_100).await {
        return false;
    }
    s.say(cleat, "Handed down from my father, this bench. He never told me it had OPINIONS.").await;
    let first = s.below(all.len());
    let mut good = 0;
    for round in 0..3 {
        let (what, pieces, bad, instead, (made, count), line) = all[(first + round * 2 + round / 2) % all.len()];
        let mut lying: Vec<(usize, Who, Who)> = Vec::new();
        for (n, piece) in pieces.iter().enumerate() {
            let id = if n == bad { instead } else { piece };
            if id.is_empty() {
                continue;
            }
            // Read from where the player stands: the first row is the far one.
            let l = put(&Location { yaw: s.at().yaw, ..bench }, 0.55 - (n % 3) as f64 * 0.55, 0.93, (n / 3) as f64 * 0.55 - 0.55);
            let thing = s.item(&format!("minecraft:{id}"), Location { yaw: s.at().yaw + 180.0, ..l }, 0.5, true);
            lying.push((n, thing, s.grip(&crate::plugin::nice(id), Location { yaw: 0.0, ..l.offset(0.0, -0.1, 0.0) }, 0.5, 0.3)));
            s.sound("entity.item.pickup", &l, 0.3, 1.4);
            s.wait(3).await;
        }
        s.mutter(cleat, &format!("{} {what}. One of these is wrong. Which one?", ["This wants to be", "Next. This should be", "Last one. That's"][round]));
        let mut misses = 0;
        s.events();
        loop {
            let (mut pick, mut beat) = (None, 0u32);
            s.until(1_300, || {
                beat += 1;
                if beat.is_multiple_of(130) {
                    s.hint("§7Click on the piece that does not belong there.");
                }
                pick = s.events().into_iter().find_map(|e| match e {
                    Event::Click { on, .. } | Event::Blow { on, .. } => lying.iter().find(|l| l.2 == on).map(|l| l.0),
                    _ => None,
                });
                pick.is_some() || s.away(cleat) > 24.0
            })
            .await;
            let Some(n) = pick else { return true };
            if n == bad {
                break;
            }
            misses += 1;
            s.sound("block.note_block.bass", &bench, 1.0, 0.6);
            s.mutter(cleat, if misses == 1 { "No, that one's right. I'm nearly sure that one's right." } else { "You're as bad as I am. Look again." });
            if misses == 3 {
                break;
            }
        }
        if misses < 3 {
            good += (misses == 0) as u32;
            if let Some((_, thing, _)) = lying.iter().find(|l| l.0 == bad) {
                let l = s.place(*thing);
                s.dust("crit", &l, 10, 0.1, 0.2);
                s.sound("block.wood.break", &l, 1.0, 1.4);
            }
            s.say(cleat, line).await;
        } else {
            s.say(cleat, "Leave it. I'll sell it as art.").await;
        }
        for (_, thing, grip) in &lying {
            s.remove(*thing);
            s.remove(*grip);
        }
        if misses < 3 {
            let l = bench.offset(0.0, 1.35, 0.0);
            let done = s.item(&format!("minecraft:{made}"), Location { yaw: s.at().yaw, ..l }, 0.8, false);
            s.sound("block.smithing_table.use", &l, 1.0, 1.2);
            s.dust("happy_villager", &l, 8, 0.3, 0.0);
            s.wait(34).await;
            s.remove(done);
            if round == 2 || made == "cake" {
                s.gift(made, count);
            }
        }
        s.wait(10).await;
    }
    s.say(cleat, if good == 3 { "Three out of three. You're hired. I can't pay you. You're not hired." } else { "Well, that's three things more than I had this morning." }).await;
    s.gift("iron_ingot", 5);
    s.gift("emerald", 1 + good as u8);
    if good == 3 {
        thanks(&s, false);
    }
    s.learn(12 + good as i32 * 6);
    s.wait(60).await;
    true
}
