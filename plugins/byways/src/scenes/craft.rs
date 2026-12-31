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
    if !s.hail(boss, &["Hey! You look just the right size!", "Step right up! Yes, you—nobody else is around!"], 6.0, 1_200).await {
        return false;
    }
    let n = s.ask(boss, "I need a volunteer for the human cannonball act. My last assistant quit mid-flight.", &["Load me in.", "Is this safe?", "No thanks."]).await;
    match n {
        None => return true,
        Some(0) => {}
        Some(1) => {
            s.say(boss, "Mostly! There's a big pile of hay at the landing zone.").await;
            if s.ask(boss, "One fuse, one boom, and you get a bird's-eye view of the countryside. In?", &["Alright, load me in.", "Still no."]).await != Some(0) {
                s.say(boss, "Fine, I'll use the goat again.").await;
                return true;
            }
        }
        Some(_) => {
            s.say(boss, "Suit yourself. Back to launching the goat, I guess.").await;
            return true;
        }
    }
    s.mutter(boss, "Hop in! Keep your arms tucked and jump when the charge gauge hits the green!");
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
            s.hint(&format!("§7Charge {bar} §7Jump to fire!"));
            let keys = server::held_keys(s.player()).is_some_and(|k| k.jump);
            // (On some devices a jump is also how one gets off.)
            set = s.now() > t0 + 30 && (keys || server::vehicle(s.player()).is_none() || s.events().iter().any(|e| matches!(e, Event::Click { .. } | Event::Blow { .. })));
            set
        })
        .await;
        s.remove(seat);
        s.remove(stool);
        if !set {
            s.say(boss, "Changed your mind? Fair enough, it's not for everyone.").await;
            return true;
        }
        s.sound("powderkeg:fuse", &gun, 1.4, 1.0);
        s.shout(boss, "Three... two... fire!");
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
            s.say(boss, "Dead center! Shame there wasn't a crowd to see that.").await;
            s.say(boss, "Here's your pay, plus the helmet. Anyone who nails the bullseye keeps it.").await;
            s.give(ItemStack::new("minecraft:golden_helmet", 1).named("§rCannonball Helmet").enchant("minecraft:blast_protection", 4).enchant("minecraft:unbreaking", 3));
            s.gift("emerald", 6);
            s.gift("firework_rocket", 12);
            s.learn(36);
            s.wait(70).await;
            return true;
        }
        s.shout(boss, if far < 20.0 { "Too short! Needs more powder!" } else { "Overshot it! Way too much powder!" });
        if tries == 3 {
            s.wait(70).await;
            s.shout(boss, "Good effort anyway! Here's a little something for your trouble.");
            s.gift("emerald", 3);
            s.gift("firework_rocket", 6);
            s.learn(14);
            s.wait(70).await;
            return true;
        }
        s.wait(60).await;
        s.hint("§7Walk back to Barnabas to try again, or keep moving.");
        if !s.until(900, || s.away(boss) < 6.0).await {
            return true;
        }
        if s.ask(boss, "Want another shot at the target?", &["Let's go again!", "I'm good."]).await != Some(0) {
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
    if !s.hail(ignaz, &["Nice weather, huh? Pull up a keg—mind the spilled powder!", "Careful where you step around those trails!"], 11.0, 1_100).await {
        return false;
    }
    s.say(ignaz, "Oops, dropped my match. Don't worry, these damp ones always fizzle out.").await;
    s.hint("§cThe fuse is lit! §7Step onto the burning spark to stomp it out!");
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
            s.say(ignaz, ["See? Told you it'd go out. Let me try another match...", "Another dud! Wait—whoops, dropped that one too."][n]).await;
        }
    }
    if out == 3 {
        s.wait(20).await;
        s.say(ignaz, "Three matches and none of them caught. Quality's gone downhill.").await;
        let n = s.ask(ignaz, "Why are you out of breath? Doing a little jig over there?", &["I was stomping out your fuses!", "Just stretching my legs."]).await;
        s.say(ignaz, if n == Some(1) { "Nothing wrong with that. Take some gunpowder for the road." } else { "Wait—they were actually lit? Well, good thing you were here. Take these." }).await;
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
    s.say(ignaz, "Huh. Guess that one wasn't a dud.").await;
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
    s.say(sooty, "*cough*").await;
    s.say(sooty, "My ears are ringing. Did you say something?").await;
    s.say(sooty, "Anyway, here—take what's left of the spare keg before I drop another match.").await;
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
    if !s.hail(old, &["Hey, you with the good eyes! Come here a second!", "Can you read that sign over there for me?"], 6.0, 1_100).await {
        return false;
    }
    s.say(old, "That's my neighbor Ulf across the way. We haven't spoken in nine years—we just argue with signs.").await;
    s.say(old, "My eyesight's failing, though. Borrow my spyglass and tell me what he put up.").await;
    s.give(ItemStack::new("minecraft:spyglass", 1));
    s.look(old, &over);
    // What the sign says, and what one may claim that it says.
    let signs: [(&str, [&str; 3], &str); 3] = [
        ("YOUR GOAT\nIS UGLY", ["\"Your goat is ugly.\"", "\"Your coat is ugly.\"", "\"You got it, Ugly.\""], "She is not! She takes after her mother... alright, fair enough, her mother wasn't much to look at."),
        ("STILL HAVE\nYOUR LADDER", ["\"Still have your letter.\"", "\"Still have your ladder.\"", "\"Sell me your ladder.\""], "Nine years! I've been climbing onto my roof with a stool this whole time!"),
        ("SOUP TONIGHT?\nI MADE TOO MUCH", ["\"Stop that light! It's too much.\"", "\"Soup? You eat too much.\"", "\"Soup tonight? I made too much.\""], ""),
    ];
    let mut wrong = 0;
    for (n, (text, picks, reply)) in signs.iter().enumerate() {
        let on = sign(text);
        s.sound("block.wood.place", &over, 2.5, 0.9);
        s.hint("§7Use the spyglass to read Ulf's sign, then tell Albrecht.");
        let truth = [0, 1, 2][n];
        let Some(k) = s.ask(old, ["What's it say?", "He swapped it out—what's this one say?", "He's putting up another one. What does it say?"][n], picks).await else { return true };
        s.remove(on);
        if k != truth {
            wrong += 1;
            s.say(old, ["That doesn't sound like him. He's stubborn, not illiterate.", "What's that even supposed to mean?", "He wrote that after nine years?"][n]).await;
            if n == 2 {
                s.shout(old, "Same to you, Ulf!");
                s.wait(60).await;
                s.say(old, "Nine more years of silence it is. Keep the spyglass, I'm done.").await;
                s.learn(10);
                s.wait(50).await;
                return true;
            }
        } else if n < 2 {
            s.say(old, reply).await;
            s.swing(old);
            s.mutter(old, ["Hold on, I'm writing back: \"SO IS YOUR FACE.\" There.", "\"KEEP IT, MY GOAT ATE YOUR FENCE.\" Let him chew on that."][n]);
            s.wait(70).await;
        }
    }
    s.say(old, "...").await;
    s.say(old, "Soup?").await;
    s.wait(24).await;
    let n = s.ask(old, "I've only got one blank sign left. What should I write back?", &["\"YES.\"", "\"NO. YOU STARTED IT.\""]).await;
    let wave = |s: &Stage| s.swing(ulf);
    if n == Some(1) {
        s.say(old, "Yeah, he did start it...").await;
        s.wait(30).await;
        s.say(old, "Ah, forget it. I'm writing yes. I'm hungry.").await;
    } else {
        s.say(old, "Just \"yes\" after nine years? Yeah... probably for the best.").await;
    }
    wave(&s);
    s.shout(ulf, "About time!");
    s.wait(50).await;
    s.say(old, "Go ahead and keep the spyglass. I won't need it from across a dinner table.").await;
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
    if !s.hail(gus, &["Forty years undefeated. Care to try?", "Have a seat! Let's see who looks away first."], 5.0, 1_100).await {
        return false;
    }
    let n = s.ask(gus, "Simple rules: first one to look away loses. Five emeralds on it.", &["Deal. Let's sit.", "Pass, I've got dust in my eye."]).await;
    if n != Some(0) {
        if n.is_some() {
            s.say(gus, "Heard that excuse a hundred times.").await;
        }
        return n.is_some();
    }
    let me = Location { yaw: turn as f32 + 180.0, pitch: 0.0, ..mine.offset(0.0, 0.5, 0.0) };
    server::teleport(s.player(), me);
    s.wait(2).await;
    let stool = s.seat(Who(s.player()), me);
    let eyes = |s: &Stage| s.place(gus).offset(0.0, 1.35, 0.0);
    s.hint("§7Look Gus right in the eyes to start.");
    if !s.until(400, || s.aims_at(&eyes(&s)) < 9.0).await {
        s.remove(stool);
        s.say(gus, "Lost before we even started. Must be a new record.").await;
        return true;
    }
    s.mutter(gus, "Go.");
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
                0 => s.mutter(gus, "Hey, your bootlace is untied."),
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
                4 => s.mutter(gus, "Isn't that your horse wandering off?"),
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
            s.gauge("Staring", t as f64 / 600.0);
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
        s.say(gus, s.one(&["Ha! The horse line gets 'em every time.", "You looked away! Streak's still alive."])).await;
        let paid = s.take("emerald", 5);
        s.say(gus, if paid { "Forty years and counting." } else { "Short on emeralds? Don't sweat it—better luck next time." }).await;
        s.learn(10);
        s.wait(50).await;
        return true;
    }
    // There is a reason why nobody ever beat him.
    s.wait(24).await;
    s.hint("§7Gus hasn't moved a muscle...");
    s.wait(50).await;
    for _ in 0..2 {
        s.sound("entity.fox.sleep", &his, 2.0, 0.6);
        s.wait(44).await;
    }
    s.hint("§7He's fast asleep. Those eyes are painted onto his eyelids.");
    s.wait(60).await;
    s.clicked(gus, 300).await;
    s.say(gus, "Huh—what? Did I win?").await;
    let n = s.ask(gus, "Why are you grinning like that?", &["You fell asleep.", "Yeah, you won. I blinked."]).await;
    s.did("stare");
    if n == Some(1) {
        s.say(gus, "Knew it! ...Wait, you're being a real good sport about it. Tell you what, keep the emeralds.").await;
        s.gift("emerald", 8);
    } else {
        s.say(gus, "Forty years, and you're the first person stubborn enough to catch on.").await;
        s.say(gus, "Fine, here's your five emeralds. Keep it quiet, alright?").await;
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
        ("a pickaxe", ["iron_ingot", "iron_ingot", "iron_ingot", "", "stick", "", "", "stick", ""], 7, "bone", ("iron_pickaxe", 1), "A bone! No wonder the dogs keep following me to the workshop."),
        ("a cake", ["milk_bucket", "milk_bucket", "milk_bucket", "sugar", "egg", "sugar", "wheat", "wheat", "wheat"], 1, "powder_snow_bucket", ("cake", 1), "Powder snow instead of milk... that explains why the last cake was so crunchy."),
        ("a clock", ["", "gold_ingot", "", "gold_ingot", "redstone", "gold_ingot", "", "gold_ingot", ""], 3, "copper_ingot", ("clock", 1), "Copper! No wonder the last one oxidized and ran backwards."),
        ("a bow", ["", "stick", "string", "stick", "", "string", "", "stick", "string"], 5, "cobweb", ("bow", 1), "A cobweb? Thought the string felt unusually sticky."),
        ("a bookshelf", ["oak_planks", "oak_planks", "oak_planks", "book", "book", "book", "oak_planks", "oak_planks", "oak_planks"], 4, "brick", ("bookshelf", 3), "A brick! Explains why that one felt a little heavy."),
        ("a compass", ["", "iron_ingot", "", "iron_ingot", "redstone", "iron_ingot", "", "iron_ingot", ""], 4, "sweet_berries", ("compass", 1), "Sweet berries instead of redstone—that's why it wouldn't spin."),
    ];
    let bench = Location { yaw: 0.0, pitch: 0.0, ..s.at() };
    s.block("crafting_table", bench, [1.9, 0.9, 1.9]);
    let cleat = s.person("cleat", "Cleat", s.on(0.0, -1.9));
    s.holds(cleat, "minecraft:iron_axe");
    if !s.hail(cleat, &["Everything's on the table—why won't this craft?", "Hey! Got a minute to look at this recipe?"], 4.8, 1_100).await {
        return false;
    }
    s.say(cleat, "I swear my eyesight gets worse every year. I keep grabbing the wrong ingredient out of the bin.").await;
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
        s.mutter(cleat, &format!("{} {what}. Which ingredient doesn't belong?", ["I'm trying to craft", "Next one should be", "Last one—this is supposed to be"][round]));
        let mut misses = 0;
        s.events();
        loop {
            let (mut pick, mut beat) = (None, 0u32);
            s.until(1_300, || {
                beat += 1;
                if beat.is_multiple_of(130) {
                    s.hint("§7Click the ingredient that doesn't belong in the recipe.");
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
            s.mutter(cleat, if misses == 1 { "Pretty sure that piece is right. Look closer." } else { "Nope, not that one either. Try again." });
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
            s.say(cleat, "Forget it, I'll sort that one out later.").await;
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
    s.say(cleat, if good == 3 { "Three for three! Wish I could hire you, honestly. Here's something for the help." } else { "Appreciate the extra pair of eyes. Take some spare iron." }).await;
    s.gift("iron_ingot", 5);
    s.gift("emerald", 1 + good as u8);
    if good == 3 {
        thanks(&s, false);
    }
    s.learn(12 + good as i32 * 6);
    s.wait(60).await;
    true
}
