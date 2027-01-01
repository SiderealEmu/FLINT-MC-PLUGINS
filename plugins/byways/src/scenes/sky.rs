//! Weather, light, fire and the sea: with Tempest, Cumulus, Torchlight, Caldera and Groundswell.

use super::thanks;
use crate::land::{along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// Rain, here only where Tempest sees to the weather, and everywhere without it: where its storms are, the world's own
/// weather does nothing.
pub fn rain(at: &Location, minutes: f64) {
    if crate::plugin::runs("tempest") {
        weather("rain", at, minutes);
    } else {
        server::set_weather(Weather::Rain, Some((minutes * 1200.0) as u32));
    }
}

/// Has Tempest make some weather right here, for so many minutes.
pub fn weather(kind: &str, at: &Location, minutes: f64) {
    if crate::plugin::runs("tempest") {
        server::run_command(&format!("execute in minecraft:overworld positioned {:.0} {:.0} {:.0} run tempest make {kind} {minutes} 40", at.x, at.y, at.z));
    }
}

pub async fn kite(s: Stage) -> bool {
    let posy = s.person("posy", "Posy", s.on(0.0, 0.0));
    let _ = server::set_attribute(posy.0, "minecraft:scale", 0.8);
    let (wx, wz, _) = crate::plugin::wind();
    let downwind = (-wx).atan2(wz).to_degrees();
    let sail = [s.block("red_wool", s.at().offset(0.0, 9.0, 0.0), [0.9, 1.1, 0.08]), s.block("yellow_wool", s.at().offset(0.0, 9.0, 0.0), [0.55, 0.7, 0.12])];
    let tail: Vec<Who> = (0..4).map(|k| s.block(["blue_wool", "yellow_wool"][k % 2], s.at().offset(0.0, 8.0, 0.0), [0.22, 0.12, 0.08])).collect();
    let line: Vec<Who> = (0..14).map(|_| s.block("white_wool", s.at().offset(0.0, 5.0, 0.0), [0.08; 3])).collect();
    // Where the kite is, for whoever holds the string.
    let fly = {
        let (tail, line) = (tail.clone(), line.clone());
        move |s: &Stage, hand: Location, lift: f64, t: f64| -> Location {
            let (_, _, strong) = crate::plugin::wind();
            let sway = (t * 0.9).sin() * 16.0 + (t * 0.37).sin() * 14.0;
            let k = along(&hand, downwind + sway, 5.0 + lift * 5.0 + strong * 3.0).offset(0.0, 0.6 + lift * 7.5 + (t * 1.7).sin() * 0.5 * lift, 0.0);
            let k = Location { yaw: 0.0, pitch: 0.0, ..k };
            s.move_to(sail[0], k.offset(0.0, -0.55, 0.0));
            s.move_to(sail[1], k.offset(0.0, -0.35, 0.0));
            for (n, w) in tail.iter().enumerate() {
                let far = 0.5 + n as f64 * 0.42;
                let l = along(&k, downwind + (t * 2.4 + n as f64).sin() * 40.0, far * 0.6).offset(0.0, -0.6 - far * 0.7, 0.0);
                s.move_to(*w, Location { yaw: 0.0, ..l });
            }
            for (n, w) in line.iter().enumerate() {
                let f = (n as f64 + 1.5) / 15.0;
                let sag = (f * (1.0 - f)) * 2.2;
                s.move_to(*w, Location { yaw: 0.0, pitch: 0.0, ..hand.offset((k.x - hand.x) * f, (k.y - 0.5 - hand.y) * f - sag, (k.z - hand.z) * f) });
            }
            k
        }
    };
    let mut t = 0.0;
    let mut called = 0;
    if !s
        .until(1_100, || {
            t += 0.1;
            fly(&s, s.place(posy).offset(0.4, 1.2, 0.0), 1.0, t);
            if called == 0 || s.now() > called + 200 {
                called = s.now();
                s.shout(posy, s.one(&["Excuse me! Got a free hand?", "Hey! Quick favor—my shoelace came undone!"]));
            }
            s.away(posy) < 6.0
        })
        .await
    {
        return false;
    }
    s.mutter(posy, "Can you hold the kite string while I tie my shoe? Keep watching it or it'll dive!");
    s.until(90, || {
        t += 0.1;
        fly(&s, s.place(posy).offset(0.4, 1.2, 0.0), 1.0, t);
        false
    })
    .await;
    s.sound("item.lead.tied", &s.p().location, 1.0, 1.0);
    s.hint("§7Keep your crosshair on the kite to keep it aloft.");
    s.pose(posy, NpcPose::Crouching);
    let (mut lift, mut up, mut beat, mut fell) = (1.0f64, 0u32, 0u32, false);
    let mut gust = 1.0f64;
    s.until(2_400, || {
        beat += 1;
        t += 0.1 * gust;
        let p = s.p().location;
        let k = fly(&s, put(&p, -0.35, 1.1, 0.4), lift, t);
        let holds = s.aims_at(&k) < 17.0;
        lift = (lift + if holds { 0.012 } else { -0.016 }).clamp(0.0, 1.0);
        up += holds as u32;
        // It pulls more and more.
        if beat.is_multiple_of(80) {
            gust = 1.0 + s.unit() * 1.2 + up as f64 / 260.0;
            s.sound("entity.breeze.idle_air", &k, 1.2, 1.2);
        }
        if beat.is_multiple_of(5) {
            s.gauge(if holds { "Steady" } else { "Losing altitude!" }, lift);
        }
        match up {
            70 => s.mutter(posy, "Hang on, it's in a double knot..."),
            170 => s.mutter(posy, "Oh great, the other boot came untied too."),
            260 => s.mutter(posy, "Almost done—just pulling the bow tight!"),
            _ => {}
        }
        up += (up == 70 || up == 170 || up == 260) as u32;
        fell = lift <= 0.0;
        fell || up > 330 || s.away(posy) > 26.0
    })
    .await;
    s.pose(posy, NpcPose::Standing);
    if fell {
        s.sound("block.wool.break", &s.p().location, 1.2, 0.8);
        s.say(posy, "Aw, it crashed. Tricky wind today, huh?").await;
        s.say(posy, "At least my boots are tied. Thanks for trying!").await;
        s.gift("string", 4);
        s.gift("cookie", 2);
        s.learn(8);
        s.wait(50).await;
        return true;
    }
    if up <= 330 {
        return true;
    }
    s.mutter(posy, "All tied! Alright, hand it back.");
    let mut n = 0;
    s.until(80, || {
        t += 0.1;
        n += 1;
        fly(&s, s.place(posy).offset(0.4, 1.2, 0.0), 1.0, t);
        false
    })
    .await;
    // And that is the moment it chooses.
    s.sound("item.lead.break", &s.place(posy), 1.4, 1.2);
    s.sound("entity.breeze.wind_burst", &s.place(posy), 1.0, 1.0);
    line.iter().for_each(|w| s.remove(*w));
    let from = s.place(posy).offset(0.4, 1.2, 0.0);
    let mut away = 0.0;
    s.mutter(posy, "Oh—");
    s.until(110, || {
        t += 0.12;
        away += 0.32;
        let k = along(&from, downwind + (t * 0.9).sin() * 6.0, 11.0 + away).offset(0.0, 8.0 + away * 0.5, 0.0);
        let k = Location { yaw: 0.0, pitch: 0.0, ..k };
        s.move_to(sail[0], k);
        s.move_to(sail[1], k.offset(0.0, 0.2, 0.0));
        tail.iter().enumerate().for_each(|(n, w)| s.move_to(*w, k.offset(0.0, -0.4 - n as f64 * 0.4, 0.0)));
        false
    })
    .await;
    sail.iter().chain(&tail).for_each(|w| s.remove(*w));
    s.say(posy, "Welp... at least my shoes are tied tight.").await;
    s.say(posy, "Thanks for holding it for me—here, you can keep my spare string.").await;
    s.gift("string", 12);
    s.gift("wind_charge", 6);
    s.gift("emerald", 3);
    s.learn(24);
    s.wait(60).await;
    true
}

pub async fn forecast(s: Stage) -> bool {
    let post = s.on(-1.6, -0.6);
    s.block("oak_fence", post, [1.0; 3]);
    s.block("tempest:barometer", post.offset(0.0, 1.0, 0.0), [0.8; 3]);
    let plimm = s.person("plimm", "Professor Plimm", s.on(0.0, 0.0));
    s.holds(plimm, "minecraft:writable_book");
    if !s.hail(plimm, &["Fresh forecast! Just checked the barometer!", "Hey there! Want to hear today's weather report?"], 6.0, 1_100).await {
        return false;
    }
    let biome = server::biome(s.at().block());
    let dry = ["desert", "savanna", "badlands", "mesa", "dune", "wastes"].iter().any(|b| biome.contains(b)) || !crate::plugin::runs("tempest");
    if dry {
        s.say(plimm, "Absolute downpour coming any second now. Better find some cover!").await;
        s.wait(70).await;
        s.mutter(plimm, "Any second now...");
        s.wait(120).await;
        s.say(plimm, "Hmm. Looks like it's holding off.").await;
    } else {
        s.say(plimm, "Clear skies all day—not a single drop of rain. I'd bet my hat on it!").await;
        weather("rain", &s.p().location, 1.0);
        s.wait(50).await;
        s.mutter(plimm, "Guaranteed sunshine straight through until evening.");
        s.wait(170).await;
        s.sound("weather.rain.above", &s.place(plimm), 0.8, 1.0);
        s.say(plimm, "...").await;
        s.say(plimm, "Alright, revising the forecast: heavy rain all week.").await;
    }
    let n = s.ask(plimm, "Thirty years as a meteorologist and I've never been right once. My wife makes a fortune betting against me.", &["What are those boxes?", "Good luck with that."]).await;
    if n != Some(0) {
        return n.is_some();
    }
    let boxes = [("red", "The red box"), ("blue", "The blue box"), ("yellow", "The yellow box")];
    let places: Vec<(Who, Who, Location)> = boxes
        .iter()
        .enumerate()
        .map(|(n, (color, name))| {
            let l = Location { yaw: 0.0, ..s.on(n as f64 * 1.5 + 1.6, 1.6 - n as f64 * 0.3) };
            let b = s.block(&format!("{color}_shulker_box"), l, [0.8; 3]);
            s.dust("poof", &l.offset(0.0, 0.5, 0.0), 6, 0.3, 0.02);
            (s.grip(name, l, 0.9, 0.9), b, l)
        })
        .collect();
    s.sound("block.shulker_box.close", &places[1].2, 1.0, 1.0);
    let right = s.below(3);
    let other = (right + 1 + s.below(2)) % 3;
    s.say(plimm, "My wife hides my allowance in one of these every week. Eleven weeks straight I've picked empty boxes.").await;
    s.mutter(plimm, &format!("I've got a strong hunch it's in the {} box. Definitely not the {} one.", boxes[other].0, boxes[right].0));
    let (mut pick, mut beat) = (None, 0u32);
    s.events();
    s.until(1_400, || {
        beat += 1;
        if beat.is_multiple_of(120) {
            s.mutter(plimm, &format!("Try the {} box! Whatever you do, skip the {} one!", boxes[other].0, boxes[right].0));
        }
        pick = s.events().into_iter().find_map(|e| match e {
            Event::Click { on, .. } | Event::Blow { on, .. } => places.iter().position(|p| p.0 == on),
            _ => None,
        });
        pick.is_some() || s.away(plimm) > 24.0
    })
    .await;
    let Some(n) = pick else { return true };
    let (_, lid, l) = places[n];
    s.sound("block.shulker_box.open", &l, 1.2, 1.0);
    s.move_to(lid, l.offset(0.0, 0.25, 0.0));
    s.wait(24).await;
    if n == right {
        s.dust("happy_villager", &l.offset(0.0, 0.9, 0.0), 16, 0.4, 0.0);
        s.say(plimm, "Wait—I ruled that one out! Oh! So that's how my wife keeps winning!").await;
        s.say(plimm, "Let's split it fifty-fifty. I never would've checked that box.").await;
        s.gift("emerald", 7);
        if s.chance(0.4) {
            thanks(&s, true);
        }
        s.learn(26);
    } else {
        s.dust("smoke", &l.offset(0.0, 0.9, 0.0), 10, 0.2, 0.01);
        s.say(plimm, "Empty again... and I was so sure this time.").await;
        s.say(plimm, "Thanks for trusting my gut, at least. Nobody else does. Here's a couple emeralds.").await;
        s.gift("emerald", 2);
        s.learn(12);
    }
    s.say(plimm, "One last prediction before you go: you're going to have awful luck today.").await;
    s.feel("luck", 900, 1);
    s.dust("wax_on", &s.p().location.offset(0.0, 1.0, 0.0), 14, 0.4, 0.4);
    s.wait(60).await;
    true
}

pub async fn two_lights(s: Stage) -> bool {
    weather("fog", &s.at(), 4.0);
    let honest = s.below(2);
    let folk: Vec<Who> = [("lamp_a", "Rowan", -6.0), ("lamp_b", "Hazel", 6.0)]
        .iter()
        .map(|(skin, name, x)| {
            let l = s.on(*x, 0.0);
            let who = s.person(skin, name, l);
            s.holds(who, "minecraft:lantern");
            s.block("lantern[hanging=false]", Location { yaw: 0.0, ..put(&Location { yaw: s.at().yaw, ..l }, x.signum() * -0.9, 0.0, 0.3) }, [0.9; 3]);
            who
        })
        .collect();
    let mut called = 0;
    let mut first = 0;
    if !s
        .until(1_300, || {
            if s.now() > called + 110 {
                called = s.now();
                first += 1;
                s.shout(folk[first % 2], ["Over here! This way!", "Don't listen to them—this way!", "The road's over here, I'm sure of it!", "Ignore them and follow my lantern!"][first % 4]);
            }
            folk.iter().any(|f| s.away(*f) < 5.0)
        })
        .await
    {
        return false;
    }
    s.hint("§7One of them always lies. You can question both before deciding.");
    let (mut asked, mut end) = (0, None);
    let limit = s.now() + 4_000;
    while end.is_none() && s.now() < limit {
        let Some(k) = folk.iter().position(|f| s.away(*f) < 5.5) else {
            if folk.iter().all(|f| s.away(*f) > 34.0) {
                return true;
            }
            s.wait(6).await;
            continue;
        };
        let (who, true_) = (folk[k], k == honest);
        let text = if asked == 0 { "I know the safe path. Follow the other one and you'll end up knee-deep in mud." } else { "Ready to go? Fog's only getting thicker." };
        // (Who walks over to the other one, 12 blocks away, gets no answer here, but there.)
        let n = s.ask_near(who, text, &["Is that a lantern in your hand?", "Is it nighttime?", "Is the other one lying?", "Lead the way."], 6.0, 10).await;
        asked += 1;
        match n {
            None => continue,
            Some(0) => s.say(who, if true_ { "Sure is. Just trimmed the wick." } else { "This? No, it's a baked ham." }).await,
            Some(1) => s.say(who, if true_ { "Last I checked the sky, yeah." } else { "High noon! Don't get sunburned." }).await,
            Some(2) => s.say(who, "Every single word.").await,
            Some(_) => end = Some(k),
        }
    }
    let Some(k) = end else { return true };
    let (who, other) = (folk[k], folk[1 - k]);
    let from = s.place(who);
    let way = facing(&s.p().location, &from) as f64;
    let goal = s.ground(&along(&from, way + 20.0, 15.0));
    if k == honest {
        s.mutter(who, "Stay close to the lantern and watch your step.");
        s.block("campfire[lit=true]", Location { yaw: 0.0, ..goal }, [1.0; 3]);
        s.block("oak_fence", Location { yaw: 0.0, ..s.ground(&along(&goal, way + 80.0, 1.6)) }, [1.0, 1.4, 1.0]);
        s.walk(who, &s.ground(&along(&goal, way + 180.0, 1.7)), 0.75, 500).await;
        if !s.until(700, || s.away(who) < 5.0).await {
            return true;
        }
        s.say(who, "Here we are—warm up by the fire. Good thing you saw through the trick.").await;
        s.say(who, "We've been married forty years. Once you realize they mean the opposite of everything, it's easy.").await;
        s.gift("lantern", 2);
        s.gift("baked_potato", 5);
        s.gift("emerald", 4);
        s.learn(26);
        s.feel("night_vision", 180, 0);
        s.wait(40).await;
        s.shout(other, "I can't stand him and I'm definitely not coming home for dinner!".replace("him", if k == 0 { "him" } else { "her" }).as_str());
        s.wait(50).await;
        s.mutter(who, "See? Sweet as ever.");
        s.wait(70).await;
    } else {
        s.mutter(who, "Smart choice! Dry ground all the way.");
        s.walk(who, &goal, 0.8, 500).await;
        if !s.until(600, || s.away(who) < 4.5).await {
            return true;
        }
        s.sound("block.mud.step", &s.p().location, 1.5, 0.6);
        s.sound("entity.generic.splash", &s.p().location, 1.0, 0.7);
        s.dust("block{block_state:\"minecraft:mud\"}", &s.p().location, 50, 0.6, 0.1);
        s.feel("slowness", 12, 2);
        s.say(who, "Right here—solid road! Have fun.").await;
        s.sound("block.fire.extinguish", &s.place(who), 1.0, 1.2);
        s.puff(who);
        s.wait(50).await;
        let l = s.ground(&along(&s.p().location, s.p().location.yaw as f64 + 25.0, 9.0));
        s.move_to(other, l);
        s.shout(other, "Stuck in the mud? Happens to everyone.");
        s.walk(other, &s.ground(&along(&s.p().location, s.p().location.yaw as f64 + 25.0, 2.4)), 0.9, 200).await;
        s.say(other, "Next time, ask something obvious to test who's lying. Here, take a spare lantern.").await;
        s.gift("lantern", 1);
        s.gift("clay_ball", 6);
        s.learn(12);
        s.wait(60).await;
    }
    true
}

pub async fn own_cloud(s: Stage) -> bool {
    let dorian = s.person("dorian", "Dorian", s.at());
    s.holds(dorian, "minecraft:leather_boots");
    // It is made of blocks, like the ones in the sky.
    let shape = [(0.0, 0.0, 0.0, 2.2, 0.8, 1.6), (1.1, -0.1, 0.3, 1.3, 0.6, 1.2), (-1.1, -0.05, -0.2, 1.4, 0.65, 1.3), (0.3, 0.45, 0.1, 1.3, 0.6, 1.1)];
    let lumps: Vec<Who> = shape.iter().map(|(x, y, z, w, h, d)| s.block("gray_wool", s.at().offset(*x, 4.0 + y, *z), [*w, *h, *d])).collect();
    let bed = {
        let l = s.on(-7.5, 5.5);
        Location { yaw: 0.0, pitch: 0.0, ..l }
    };
    s.block("coarse_dirt", bed.offset(0.0, 0.0, 0.0), [1.4, 0.15, 1.4]);
    let mut plant = s.block("dead_bush", bed.offset(0.0, 0.15, 0.0), [0.9; 3]);
    let at = Rc::new(Cell::new(s.at()));
    let rains = Rc::new(Cell::new(true));
    {
        let (at, rains, lumps) = (at.clone(), rains.clone(), lumps.clone());
        let mut n = 0u32;
        s.every(2, move |s| {
            n += 1;
            let l = at.get();
            if n.is_multiple_of(2) {
                for (w, (x, y, z, ..)) in lumps.iter().zip(shape) {
                    s.move_to(*w, Location { yaw: 0.0, pitch: 0.0, ..l.offset(x, 4.0 + y + (n as f64 * 0.05).sin() * 0.12, z) });
                }
            }
            if rains.get() {
                if n.is_multiple_of(2) {
                    s.dust("falling_water", &l.offset(0.0, 3.8, 0.0), 7, 0.75, 0.0);
                    s.dust("splash", &l.offset(0.0, 0.1, 0.0), 3, 0.6, 0.0);
                }
                if n % 34 == 0 {
                    s.sound("weather.rain", &l, 0.35, 1.3);
                }
            }
        });
    }
    if !s.hail(dorian, &["Hey! Mind giving me a hand here?", "It's completely dry over where you're standing, isn't it?"], 7.0, 1_100).await {
        return false;
    }
    s.say(dorian, "Eleven days this little cloud has been following me around. Even followed me inside my house.").await;
    s.say(dorian, "Can you try luring it off me? Step right under here for a second.").await;
    s.hint("§7Stand underneath the raincloud.");
    let mut n = 0u32;
    let took = s
        .until(900, || {
            n = if flat(&s.p().location, &at.get()) < 2.4 { n + 1 } else { 0 };
            n > 16 || s.away(dorian) > 26.0
        })
        .await;
    if !took || n <= 16 {
        return true;
    }
    s.sound("block.amethyst_block.chime", &at.get(), 1.0, 0.7);
    s.mutter(dorian, "Hey, it latched onto you! Walk slowly so it keeps following!");
    s.hint("§7The cloud is following you. Look nearby for something that needs water.");
    let (mut lost, mut wet, mut beat, mut far_told) = (0u32, 0u32, 0u32, false);
    let done = s
        .until(2_600, || {
            beat += 1;
            let p = s.p().location;
            let c = at.get();
            let away = flat(&p, &c);
            lost = if away > 7.5 { lost + 1 } else { 0 };
            let to = if lost > 20 { s.place(dorian) } else { p };
            let gap = flat(&c, &to);
            if gap > 0.7 {
                let l = along(&c, facing(&c, &to) as f64, (gap - 0.5).min(0.17));
                let y = s.ground(&Location { y: to.y, ..l }).y;
                at.set(Location { y: c.y + (y - c.y).clamp(-0.12, 0.12), ..l });
            }
            if lost == 21 {
                s.mutter(dorian, "Whoa, slow down—it's drifting back to me!");
            }
            if beat.is_multiple_of(110) {
                s.hint(if flat(&c, &bed) < 3.0 { "§7Hold right here for a moment." } else { "§7Lead the cloud slowly over to the dried-out plant nearby." });
            }
            if beat.is_multiple_of(12) && !far_told {
                s.dust("wax_off", &bed.offset(0.0, 0.8, 0.0), 2, 0.3, 0.1);
            }
            if flat(&at.get(), &bed) < 1.9 {
                far_told = true;
                wet += 1;
                if wet.is_multiple_of(10) {
                    s.dust("happy_villager", &bed.offset(0.0, 0.5, 0.0), 4, 0.4, 0.0);
                }
            }
            wet > 60 || s.away(dorian) > 40.0
        })
        .await;
    if !done || wet <= 60 {
        return true;
    }
    s.remove(plant);
    s.sound("item.bone_meal.use", &bed, 1.4, 0.9);
    plant = s.block("sunflower[half=lower]", bed.offset(0.0, 0.15, 0.0), [1.0; 3]);
    s.block("sunflower[half=upper]", bed.offset(0.0, 1.15, 0.0), [1.0; 3]);
    let _ = plant;
    s.dust("happy_villager", &bed.offset(0.0, 1.0, 0.0), 24, 0.5, 0.0);
    s.wait(40).await;
    // It has found what it was for.
    rains.set(false);
    for l in &lumps {
        s.change_block(*l, "white_wool");
    }
    s.sound("block.amethyst_block.resonate", &bed, 1.4, 1.0);
    at.set(Location { y: at.get().y, ..bed });
    s.hint("§7The cloud turns bright white and settles happily over the sunflower.");
    s.go(dorian, &s.ground(&along(&bed, facing(&bed, &s.place(dorian)) as f64, 3.0)), 1.1);
    s.wait(90).await;
    s.say(dorian, "Wait—all it wanted was a plant to water?").await;
    s.say(dorian, "Finally dry! Here, take my rain boots—I'm sick of wearing them.").await;
    s.give(ItemStack::new("minecraft:leather_boots", 1).named("§rDorian's Rain Boots").enchant("minecraft:depth_strider", 3).enchant("minecraft:unbreaking", 2));
    s.gift("sunflower", 2);
    s.gift("emerald", 3);
    s.learn(26);
    s.wait(80).await;
    true
}

pub async fn egg(s: Stage) -> bool {
    let fire = s.on(0.9, 0.0);
    let fire = Location { yaw: 0.0, pitch: 0.0, ..fire };
    s.block("magma_block", fire.offset(0.0, -0.75, 0.0), [0.98; 3]);
    s.block("cauldron", fire.offset(0.0, 0.2, 0.0), [0.6; 3]);
    let pot = fire.offset(0.0, 0.75, 0.0);
    s.every(12, move |s| s.dust("bubble_pop", &pot, 2, 0.12, 0.01));
    let signe = s.person("signe", "Signe", s.on(-0.9, 0.0));
    if !s.hail(signe, &["Hey! Good at keeping time?", "Quick—help me time this egg!"], 5.0, 900).await {
        return false;
    }
    let n = s.ask(signe, "Volcanic vents make the best boiling water, and it's free! Trouble is, this egg needs exactly one minute and I always lose track while chatting.", &["I'll time it.", "Isn't this an active volcano?"]).await;
    match n {
        None => return true,
        Some(0) => {}
        Some(_) => s.say(signe, "Only on bad days. Anyway—").await,
    }
    s.mutter(signe, "Egg's in! Tap me when one minute is up!");
    s.sound("entity.generic.splash", &pot, 0.7, 1.6);
    s.hint("§7Interact with Signe after 60 seconds.");
    s.events();
    let start = s.now();
    // What she says while one counts, and when.
    let talk = [
        (130, "My aunt used to keep fourteen hens, and nine of them were named Doris."),
        (330, "It was forty-one paces from her porch to the market—or thirty-eight if you jogged."),
        (560, "My brother turns fifty-seven next week. Wait, fifty-eight?"),
        (980, "Three emeralds for two eggs, six emeralds for five... wait, that math's off."),
        (1_300, "Gotta be close by now, right? No pressure!"),
    ];
    let (mut next, mut hit, mut shook) = (0, None, false);
    s.until(1_900, || {
        let t = s.now() - start;
        if next < talk.len() && t >= talk[next].0 {
            s.mutter(signe, talk[next].1);
            next += 1;
        }
        if t > 760 && !shook {
            shook = true;
            s.sound("entity.warden.sonic_charge", &pot, 1.6, 0.5);
            s.dust("campfire_cosy_smoke", &pot.offset(0.0, 0.3, 0.0), 6, 0.4, 0.02);
            s.mutter(signe, "Don't mind the rumble, the mountain does that. Keep counting!");
        }
        if s.events().iter().any(|e| matches!(e, Event::Click { on, .. } | Event::Blow { on, .. } if *on == signe)) && t > 20 {
            hit = Some(t);
        }
        hit.is_some() || s.away(signe) > 24.0
    })
    .await;
    let Some(t) = hit else {
        s.sound("entity.generic.explode", &pot, 0.6, 1.8);
        s.dust("item{item:\"minecraft:egg\"}", &pot, 30, 0.3, 0.2);
        s.mutter(signe, "Welp... that was my last egg.");
        s.wait(80).await;
        return true;
    };
    let off = t as f64 / 20.0 - 60.0;
    s.sound("block.brewing_stand.brew", &pot, 0.8, 1.4);
    s.wait(24).await;
    let mind = format!("That was {} seconds, by the way.", t / 20);
    if off.abs() <= 3.0 {
        s.say(signe, "Whoa—look at that yolk! Soft-boiled to perfection!").await;
        s.say(signe, "First time anyone's nailed it while I'm talking. Here, you earned this.").await;
        s.gift("magma_cream", 6);
        s.gift("diamond", 2);
        s.gift("obsidian", 8);
        s.learn(40);
    } else if off.abs() <= 9.0 {
        s.say(signe, if off < 0.0 { "A little runny, but honestly I like it that way." } else { "A little firm, great for egg salad though." }).await;
        s.gift("magma_cream", 4);
        s.gift("emerald", 4);
        s.learn(22);
    } else {
        s.say(signe, if off < 0.0 { "Uh, this is basically still raw." } else { "Hard as cobblestone. Could hammer nails with this thing." }).await;
        s.gift("magma_cream", 2);
        s.learn(10);
    }
    s.mutter(signe, &mind);
    s.feel("fire_resistance", 240, 0);
    s.wait(100).await;
    true
}

pub async fn bottle(s: Stage) -> bool {
    s.from_afar();
    s.reach(220.0);
    let sea = s.at();
    let at = Rc::new(Cell::new(sea));
    let float = |s: &Stage| -> (Who, Who) {
        let l = at.get();
        s.sound("entity.generic.splash", &l, 1.0, 1.4);
        s.dust("splash", &l, 14, 0.3, 0.1);
        (s.item("minecraft:glass_bottle", l, 0.8, false), s.grip("A bottle", l, 1.4, 1.2))
    };
    let (mut glass, mut grip) = float(&s);
    s.mute();
    // It bobs along beside the boat.
    let what = Rc::new(Cell::new((glass, grip)));
    {
        let (at, what) = (at.clone(), what.clone());
        let mut k = 0u32;
        let seat = s.p().location.y;
        s.every(2, move |s| {
            k += 1;
            let p = s.p().location;
            let l = at.get();
            let gap = flat(&l, &p);
            let l = if gap > 2.8 { along(&l, facing(&l, &p) as f64, (gap - 2.7).min(0.55)) } else { l };
            // (A boat on a wave lifts whoever sits in it.)
            let y = l.y + ((sea.y + p.y - seat).clamp(sea.y - 2.0, sea.y + 4.0) - l.y) * 0.3;
            let l = Location { y, yaw: 0.0, pitch: 0.0, ..l };
            at.set(l);
            let (glass, grip) = what.get();
            s.move_to(glass, Location { yaw: k as f32 * 2.0, ..l.offset(0.0, 0.12 + (k as f64 * 0.16).sin() * 0.08, 0.0) });
            s.move_to(grip, l.offset(0.0, -0.1, 0.0));
        });
    }
    s.hint("§7A glass bottle bumps against your boat with a note tucked inside.");
    let first = s.ask(grip, "Help! Marooned on a desert island for a year. Who found this?", &["A friend.", "Where is your island?", "Just someone passing by."]).await;
    let Some(a) = first else { return false };
    // Over the side it goes, and an answer comes at once.
    let post = async |s: &Stage, glass: &mut Who, grip: &mut Who| {
        s.sound("entity.snowball.throw", &s.p().location, 1.0, 0.7);
        what.set((Who(-1), Who(-1)));
        s.remove(*glass);
        s.remove(*grip);
        s.wait(26).await;
        s.sound("entity.generic.splash", &along(&s.p().location, 100.0, 9.0), 1.0, 1.2);
        s.wait(34).await;
        at.set(along(&at.get(), s.p().location.yaw as f64 + 40.0, 3.0));
        (*glass, *grip) = float(s);
        what.set((*glass, *grip));
        s.sound("block.glass.hit", &at.get(), 1.4, 1.2);
    };
    post(&s, &mut glass, &mut grip).await;
    let text = [
        "Nice to meet you! My only friend here is a crab. Quick question: did my gray mare win last spring's race?",
        "Wish I knew! Lots of sand, one tree. Quick question: did my gray mare win last spring's race?",
        "You've got a boat? Lucky you. Quick question: did my gray mare win last spring's race?",
    ][a.min(2)];
    let Some(b) = s.ask(grip, text, &["She won!", "Came in second.", "What race?"]).await else { return true };
    post(&s, &mut glass, &mut grip).await;
    let text = [
        "She won?! I put forty emeralds on her! Wait... I'm still stuck on an island. Worth coming home, or should I stay here?",
        "Second place. Story of my life. Worth coming home, or should I stay here?",
        "Oof, guess I've been out here longer than a year. Worth coming home, or should I stay here?",
    ][b.min(2)];
    let Some(c) = s.ask(grip, text, &["Come home.", "Stay on the island—trust me."]).await else { return true };
    post(&s, &mut glass, &mut grip).await;
    let text = if c == 0 { "Alright, I'll build a raft tomorrow. Right after the crab's birthday. Here's something for the postage!" } else { "Figured as much. The crab appreciates it too. Here's something for the postage!" };
    if s.ask(grip, text, &["Take the parcel."]).await.is_none() {
        return true;
    }
    s.gift("cocoa_beans", 6);
    s.gift("nautilus_shell", 3);
    s.gift("emerald", if b == 0 { 6 } else { 4 });
    s.learn(24);
    post(&s, &mut glass, &mut grip).await;
    s.ask(grip, "P.S. How are these reaching you so fast? I'm just tossing them over the bushes.", &["..."]).await;
    s.wait(30).await;
    true
}

/// Whether something shines in the hand.
fn shines(item: &str) -> bool {
    let id = item.split(':').next_back().unwrap_or(item);
    ["torch", "lantern", "glow", "candle", "campfire", "lava_bucket", "shroomlight", "froglight", "end_rod", "magma", "beacon", "blaze", "nether_star", "lamp"].iter().any(|l| id.contains(l))
}

/// What is painted on the wall, a letter a spot of colour.
const HERD: [[&str; 7]; 3] = [
    ["o.o......", ".oo......", "..o......", "..ooooooo", "...ooooo.", "...o...o.", "...o...o."],
    [".........", "y.......y", ".yyyyyyy.", "yyyyyyyy.", "y.yyyyy..", "..y...y..", "..y...y.."],
    ["...v.....", "..vvv..v.", "...v..v..", ".vvvvv...", "v..v.....", "..v.v....", ".v...v..."],
];

pub async fn lights_out(s: Stage) -> bool {
    s.reach(40.0);
    let me = s.p().location;
    let eye = me.offset(0.0, 1.5, 0.0);
    // Three places on the walls round about, as far from each other as can be.
    let mut walls: Vec<(Location, f64)> = Vec::new();
    for k in 0..24 {
        let yaw = me.yaw as f64 + k as f64 * 15.0;
        let to = along(&Location { x: 0.0, y: 0.0, z: 0.0, ..me }, yaw, 1.0);
        let Some(hit) = server::raycast(eye, Vec3::new(to.x, 0.0, to.z), 13.0, RayStops::BLOCKS, Some(s.player())) else { continue };
        if !matches!(hit.target, RayTarget::Block(_)) || hit.distance < 2.0 {
            continue;
        }
        // Square to the wall it hangs on.
        let (dx, dz) = (hit.x - hit.x.round(), hit.z - hit.z.round());
        let face = if dx.abs() < dz.abs() { if to.x > 0.0 { 90.0 } else { -90.0 } } else if to.z > 0.0 { 180.0 } else { 0.0 };
        let l = along(&Location { x: hit.x, y: hit.y, z: hit.z, yaw: 0.0, pitch: 0.0, ..me }, face, 0.06);
        // Room for all of it, on both sides.
        let whole = [-0.95, 0.95].iter().all(|x| {
            let end = put(&Location { yaw: face as f32, ..l }, *x, 0.0, 0.0);
            let to = Vec3::new(end.x - eye.x, 0.0, end.z - eye.z);
            server::raycast(eye, to, 16.0, RayStops::BLOCKS, Some(s.player())).is_some_and(|h| (h.x - end.x).hypot(h.z - end.z) < 0.4)
        });
        if whole && walls.iter().all(|w| flat(&w.0, &l) > 3.6) {
            walls.push((l, face));
        }
        if walls.len() == 3 {
            break;
        }
    }
    if walls.is_empty() {
        return false;
    }
    let voice = walls[0].0;
    let old = s.grip("An old voice", voice, 0.4, 0.4);
    let lit = |s: &Stage| {
        // (Slot 40 is the other hand.)
        s.p().held_item.as_ref().is_some_and(|i| shines(&i.id)) || server::inventory(s.player()).get(40).and_then(|o| o.as_ref()).is_some_and(|i| shines(&i.id))
    };
    let mut scolded = 0;
    if lit(&s) {
        s.mutter(old, "Put that light away!");
    } else {
        s.mutter(old, "Shh. Keep your eyes open—they only show up in the dark.");
    }
    s.hint(if lit(&s) { "§7A voice nearby sounds annoyed. Put away your light source." } else { "§7A quiet voice whispers from the dark." });
    let mut dark = 0u32;
    let mut noticed = !lit(&s);
    let ok = s
        .until(1_000, || {
            if lit(&s) {
                if dark > 0 || s.now() % 200 == 0 {
                    scolded += 1;
                    s.mutter(old, s.one(&["The light! You'll scare them off!", "Put that torch away already!"]));
                }
                dark = 0;
            } else {
                noticed = true;
                dark += 1;
            }
            dark > 45
        })
        .await;
    if !ok {
        return noticed;
    }
    let mut shown: Vec<Who> = Vec::new();
    let mut seen = 0;
    for (n, (l, face)) in walls.iter().enumerate() {
        s.mutter(old, ["There—look on the cave wall.", "And over there! Look around.", "And there's the whole herd. That was a good year."][n]);
        let color = ["ochre_froglight", "pearlescent_froglight", "verdant_froglight"][n];
        let wall = Location { yaw: *face as f32, ..*l };
        for (y, row) in HERD[n].iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c != '.' {
                    let at = put(&wall, 0.75 - x as f64 * 0.19, 0.45 - y as f64 * 0.19, 0.0);
                    shown.push(s.block(color, Location { yaw: 0.0, pitch: 0.0, ..at }, [0.17; 3]));
                }
            }
            s.sound("block.amethyst_block.chime", l, 0.7, 0.6 + y as f32 * 0.1);
            s.wait(4).await;
        }
        // They are only there for whoever looks, and in the dark.
        let mut looked = 0u32;
        let calm = s
            .until(500, || {
                if lit(&s) {
                    return true;
                }
                looked += (s.aims_at(l) < 22.0) as u32;
                looked > 26
            })
            .await;
        if calm && looked <= 26 {
            s.sound("entity.bat.takeoff", l, 0.9, 0.8);
            shown.drain(..).for_each(|w| s.remove(w));
            s.mutter(old, "And they're gone. Four thousand years on the stone, ruined by a torch.");
            s.wait(100).await;
            if seen > 0 {
                s.gift("glow_lichen", 4);
                s.learn(8);
            }
            return true;
        }
        seen += 1;
    }
    s.wait(40).await;
    s.say(old, "Nobody's really looked at those in ages. Everyone marches through with torches and only sees bare rock.").await;
    let gift = s.p().location;
    s.sound("block.amethyst_block.resonate", &gift, 1.0, 1.0);
    s.gift("glow_ink_sac", 6);
    s.gift("glow_berries", 8);
    s.gift("diamond", if scolded == 0 { 3 } else { 2 });
    s.feel("night_vision", 600, 0);
    s.learn(34);
    s.say(old, "You'll see better in the dark now. Watch out for the bats.").await;
    for w in shown {
        s.remove(w);
    }
    s.wait(30).await;
    true
}
