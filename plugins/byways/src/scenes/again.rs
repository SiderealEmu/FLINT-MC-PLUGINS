//! People one has met before. What was done then is what they come back for.

use crate::land::{along, facing, flat};
use crate::stage::{Stage, Who};
use flint_plugin::prelude::*;

pub async fn tonic(s: Stage) -> bool {
    let fenwick = s.person("fenwick", "Fenwick", s.at());
    s.shout(fenwick, "Hey! My favorite customer!");
    let near = s
        .until(700, || {
            if s.now().is_multiple_of(10) {
                s.go(fenwick, &s.p().location, 1.3);
            }
            s.away(fenwick) < 3.0
        })
        .await;
    if !near {
        return false;
    }
    s.stop(fenwick);
    s.say(fenwick, "Three very angry people are about to come over that hill. If they ask, we've never met.").await;
    // A bush, because that is all there is.
    let back = facing(&s.at(), &s.p().location) as f64;
    let hide = s.ground(&along(&s.p().location, back + 35.0, 4.0));
    for (x, z) in [(0.0, 0.0), (0.8, 0.2), (-0.7, 0.3)] {
        s.block("azalea_leaves[persistent=true]", hide.offset(x, 0.0, z), [1.0, 1.1, 0.9]);
    }
    let behind = s.ground(&along(&hide, back, 1.1));
    s.walk(fenwick, &behind, 1.3, 90).await;
    s.move_to(fenwick, Location { yaw: facing(&behind, &hide), pitch: 0.0, ..behind });
    s.pose(fenwick, NpcPose::Crouching);
    let mob: Vec<Who> = [("customer_a", "Mrs. Plum", -1.6), ("customer_b", "Osric", 0.0), ("customer_c", "The Miller", 1.6)].into_iter().map(|(skin, name, x)| s.person(skin, name, s.on(x, -4.0))).collect();
    s.holds(mob[0], "minecraft:wooden_hoe");
    s.holds(mob[2], "minecraft:wooden_shovel");
    s.shout(mob[0], "Hold on—ask them!");
    let near = s
        .until(700, || {
            if s.now().is_multiple_of(10) {
                let p = s.p().location;
                for (k, m) in mob.iter().enumerate() {
                    if s.away(*m) > 3.6 {
                        s.go(*m, &s.ground(&along(&p, facing(&p, &s.at()) as f64 + (k as f64 - 1.0) * 35.0, 2.8)), 1.1);
                    }
                }
            }
            s.away(mob[0]) < 4.4
        })
        .await;
    if !near {
        return true;
    }
    s.say(mob[1], "He swore it'd grow my hair back. Look at my head—it's moss.").await;
    s.say(mob[0], "And I gave a spoonful to my cat. Now the cat knows how to unlatch the pantry.").await;
    let n = s.ask(mob[0], "A peddler with green bottles and a slick grin—which way did he run?", &["Over that hill.", "He's hiding in that bush.", "Actually, it worked for me."]).await;
    match n {
        Some(0) => {
            s.say(mob[0], "Much obliged. Come on, Osric, before he gets a head start.").await;
            mob.iter().for_each(|m| s.leave(*m, 1.2));
            s.wait(110).await;
            s.pose(fenwick, NpcPose::Standing);
            s.say(fenwick, "Didn't even blink. You'd make a fortune in sales, you know.").await;
            s.say(fenwick, "Here's your cut. Spend it somewhere far from Mrs. Plum's cat.").await;
            s.gift("emerald", 7);
            s.give(ItemStack::new("minecraft:potion", 1).named("§rThe Good Stuff").lore("§7The batch Fenwick keeps for himself").components("{\"minecraft:potion_contents\":{potion:\"minecraft:strong_healing\"}}"));
        }
        Some(1) => {
            s.pose(fenwick, NpcPose::Standing);
            s.shout(fenwick, "Hey! After all we've been through!");
            let run = along(&behind, back + 20.0, 45.0);
            s.leave_to(fenwick, &run, 1.45);
            s.wait(12).await;
            s.shout(mob[2], "There he is—after him!");
            mob.iter().for_each(|m| s.leave_to(*m, &run, 1.35));
            s.wait(50).await;
            s.hint("§7Mrs. Plum tosses you a small coin purse as she runs past.");
            s.gift("emerald", 5);
            s.gift("bread", 3);
        }
        Some(_) => {
            s.say(mob[2], "Wait... really?").await;
            s.say(mob[1], "What did it do for you?").await;
            s.wait(16).await;
            s.say(mob[0], "Look at them, Osric. Clear skin, good posture, full set of teeth.").await;
            s.say(mob[2], "Huh. Maybe I didn't take a big enough dose.").await;
            mob.iter().for_each(|m| s.leave(*m, 0.8));
            s.wait(70).await;
            s.pose(fenwick, NpcPose::Standing);
            s.say(fenwick, "Twenty years on the road and I've never seen anyone pull that off. You earned this.").await;
            s.gift("emerald", 10);
            s.gift("honey_bottle", 3);
        }
        None => return true,
    }
    s.learn(25);
    if n != Some(1) {
        s.leave(fenwick, 1.1);
    }
    s.wait(60).await;
    true
}

pub async fn brothers(s: Stage) -> bool {
    let calf = s.mob("minecraft:cow", "The calf", s.at(), "{Age:-24000,NoAI:1b}");
    let harl = s.person("harl", "Harl", s.on(-2.4, 0.4));
    let garl = s.person("garl", "Garl", s.on(2.4, 0.4));
    if !s.hail(harl, &["It's the judge! Garl, look who it is!", "Your Honor! Over here!"], 7.0, 1_100).await {
        return false;
    }
    s.say(garl, "Our cow had a calf! Didn't even know she was expecting.").await;
    if s.has_done("cow_shared") {
        s.say(harl, "Sharing her worked out great, except now we have a whole second cow to argue about.").await;
    } else {
        let (won, lost) = if s.has_done("cow_harl") { (harl, garl) } else { (garl, harl) };
        s.say(won, "My cow, so it's my calf. Simple as that.").await;
        s.say(lost, "You barely remember which end to feed.").await;
    }
    let n = s.ask(harl, "We actually settled custody, we just can't agree on a name. You decide—what should we call her?", &["Harlgarl", "Justice", "Soup"]).await;
    let name = match n {
        Some(0) => "Harlgarl",
        Some(1) => "Justice",
        Some(_) => "Soup",
        None => return true,
    };
    let _ = server::merge_entity_data(calf.0, &format!("{{CustomName:{{text:\"{name}\"}},CustomNameVisible:1b}}"));
    s.sound("entity.cow.ambient", &s.at(), 1.0, 1.6);
    s.dust("heart", &s.at().offset(0.0, 1.2, 0.0), 5, 0.4, 0.1);
    match n {
        Some(0) => {
            s.say(garl, "Wait, why does your name go first?").await;
            s.say(harl, "Because Garlharl sounds like someone choking.").await;
            s.say(garl, "Fine, then I get to name the next one.").await;
        }
        Some(1) => {
            s.say(harl, "Justice. Actually, that's a pretty good name.").await;
            s.say(garl, "Here, Justice! Hey—she's chewing on my sleeve.").await;
            s.say(harl, "Well, they say justice is blind.").await;
        }
        _ => {
            s.say(garl, "You can't name a calf Soup!").await;
            s.say(harl, "Look, she turned right around when you said it. She likes it.").await;
            s.wait(12).await;
            s.say(garl, "Alright, fine. She does kind of look like a Soup.").await;
        }
    }
    s.say(harl, "Here's your court fee. We made a wheel of cheese too, though it came out a little hard.").await;
    s.gift("emerald", 6);
    s.give(ItemStack::new("minecraft:pumpkin_pie", 4).named("§rCourt Cheese").lore("§7Dense enough to build with"));
    s.gift("milk_bucket", 1);
    s.learn(20);
    let _ = server::merge_entity_data(calf.0, "{NoAI:0b}");
    [calf, harl, garl].iter().for_each(|w| s.leave(*w, 0.8));
    s.wait(60).await;
    true
}

pub async fn magpie(s: Stage) -> bool {
    let table = s.on(0.0, 1.0);
    let sideways = matches!(((s.at().yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    let size = |long: f64, high: f64, deep: f64| if sideways { [long, high, deep] } else { [deep, high, long] };
    s.block("oak_planks", table, size(3.0, 0.85, 0.8));
    s.block("green_wool", s.on(0.0, 0.4).offset(0.0, 2.5, 0.0), size(3.4, 0.12, 2.2));
    for x in [-1.5, 1.5] {
        s.block("oak_fence", s.on(x, 1.0), [1.0, 2.5, 1.0]);
    }
    for (n, item) in ["beetroot", "carrot", "potato", "pumpkin_pie"].into_iter().enumerate() {
        let l = s.on(-1.05 + n as f64 * 0.7, 1.0);
        s.item(&format!("minecraft:{item}"), Location { y: table.y + 0.88, ..l }, 0.5, true);
    }
    let magpie = s.person("magpie_farm", "Magpie", s.on(0.0, -0.3));
    let hob = s.person("robber_b", "Little Hob", s.on(-1.6, 2.6));
    if !s.hail(magpie, &["Fresh vegetables! Get your stupid vegetables!", "Beetroot! Freshly dug, come take a look!"], 6.5, 1_100).await {
        return false;
    }
    s.say(magpie, "Oh great, it's you.").await;
    s.say(magpie, "\"Go find honest work,\" you said. Do you have any idea how early farmers wake up?").await;
    s.say(hob, "I don't mind it. I got my own watering bucket.").await;
    s.say(magpie, "Nobody's chasing us with swords, at least. Some old lady even gave me a cookie yesterday. Weirdest feeling of my life.").await;
    s.hint("§7Interact with Magpie to browse her stall");
    let item = |id: &str, n: u8| ItemStack::new(&format!("minecraft:{id}"), n);
    let wares = [
        TradeOffer::new(item("emerald", 1), item("beetroot_soup", 1)).times(4),
        TradeOffer::new(item("emerald", 1), item("golden_carrot", 8)).times(3),
        TradeOffer::new(item("emerald", 2), item("pumpkin_pie", 9)).times(3),
        TradeOffer::new(item("emerald", 5), item("golden_apple", 1)).times(2),
        TradeOffer::new(item("emerald", 9), item("iron_axe", 1).named("§rMagpie's Old Axe").lore("§7Retired from highway work").enchant("minecraft:sharpness", 4).enchant("minecraft:unbreaking", 3)).times(1),
    ];
    let mut opened = false;
    s.events();
    s.until(1_300, || {
        for e in s.events() {
            if let crate::stage::Event::Click { by, on } = e
                && on == magpie
                && let Some(p) = server::get_player(by)
            {
                opened |= p.open_trades("Magpie's Produce Stand", &wares).is_ok();
            }
        }
        s.away(magpie) > 11.0
    })
    .await;
    s.shout(magpie, "Tell your friends! About the beets, not the old job!");
    s.gift("beetroot", 5);
    s.give(ItemStack::new("minecraft:cookie", 1).named("§rHalf a Cookie").lore("§7Magpie saved it for you"));
    s.learn(if opened { 25 } else { 15 });
    s.wait(80).await;
    true
}

pub async fn wick(s: Stage) -> bool {
    let wick = s.person("wick", "Wick", s.at());
    let _ = server::set_attribute(wick.0, "minecraft:scale", 0.78);
    s.shout(wick, "Hey! Wait up!");
    let mut n = 0;
    let near = s
        .until(900, || {
            if s.now().is_multiple_of(10) {
                s.go(wick, &s.p().location, 1.25);
            }
            if s.now().is_multiple_of(170) {
                n += 1;
                s.shout(wick, ["Slow down, I'm trying to give you something!", "I'm not picking your pocket this time, honest!"][n % 2]);
            }
            s.away(wick) < 2.4
        })
        .await;
    if !near {
        return false;
    }
    s.stop(wick);
    s.say(wick, "Hold out your hand. Eight, nine, ten, eleven.").await;
    s.gift("emerald", 11);
    s.say(wick, "Double what I took off you, plus one extra for the trouble.").await;
    let n = s.ask(wick, "There—we're even. I don't owe anyone a thing now. Feels strange, honestly.", &["Where'd you get the emeralds?", "Going straight?", "Good on you, kid."]).await;
    match n {
        Some(0) => s.say(wick, "Sweeping floors for the glassblowers. Two weeks and I've barely broken anything.").await,
        Some(1) => s.say(wick, "Trying to. Turns out not stealing takes a lot more effort than stealing.").await,
        Some(_) => {
            s.dust("heart", &s.place(wick).offset(0.0, 1.6, 0.0), 3, 0.3, 0.1);
            s.say(wick, "Hey, watch the hair! ...Thanks, though.").await;
        }
        None => return true,
    }
    s.learn(20);
    s.leave(wick, 1.2);
    s.wait(90).await;
    s.shout(wick, "Oh—check your pockets!");
    s.wait(26).await;
    s.give(ItemStack::new("minecraft:golden_carrot", 5).named("§rDefinitely Not Stolen").lore("§7He tucked a receipt in with them"));
    s.wait(60).await;
    true
}

pub async fn freed(s: Stage) -> bool {
    // Whether he did it was settled when he was let go.
    if s.has_done("freed_guilty") && s.fights() {
        return guilty(&s).await;
    }
    let table = s.on(0.0, 1.0);
    s.block("bricks", s.on(0.0, -1.8), [1.7, 1.5, 1.4]);
    s.block("campfire[lit=true]", s.on(0.0, -1.8).offset(0.0, 1.5, 0.0), [0.6; 3]);
    s.block("spruce_planks", table, [1.7, 0.85, 1.7]);
    for (x, z) in [(-0.4, 0.3), (0.35, 0.0), (0.0, -0.4)] {
        s.item("minecraft:bread", table.offset(x, 0.88, z), 0.6, true);
    }
    let chimney = s.on(0.0, -1.8);
    s.every(12, move |s| s.dust("campfire_cosy_smoke", &chimney.offset(0.0, 2.2, 0.0), 1, 0.1, 0.03));
    let joss = s.person("joss_baker", "Joss", s.on(-1.6, 0.2));
    if !s.hail(joss, &["Hey! I'd know you anywhere—come over here!", "It's you! Don't walk past without taking a loaf!"], 5.5, 1_100).await {
        return false;
    }
    s.say(joss, "They finally found the real thief—turns out the mayor's goat ate his whole coin purse.").await;
    s.say(joss, "Took three days to get the evidence back, too.").await;
    s.wait(10).await;
    s.say(joss, "You didn't even know me and you still cut me loose. I haven't forgotten that.").await;
    s.give(ItemStack::new("minecraft:bread", 16).named("§rFresh Baker's Loaf").lore("§7Still warm from the oven"));
    s.gift("cake", 1);
    s.gift("emerald", 5);
    s.learn(30);
    s.feel("saturation", 3, 0);
    s.until(400, || s.away(joss) > 12.0).await;
    true
}

async fn guilty(s: &Stage) -> bool {
    let joss = s.person("joss", "Joss", s.at());
    if !s.hail(joss, &["Well look who it is—my rescuer!", "Come on over, I never properly thanked you."], 6.0, 1_100).await {
        return false;
    }
    s.say(joss, "Been feeling a little guilty, honestly. You looked me in the eye and I swore I was innocent.").await;
    let n = s.ask(joss, "Truth is, I did it. Knocked over two more wagons on the way home, too. And now here you are, all alone.", &["I trusted you.", "Go ahead and try.", "Take five emeralds and get lost."]).await;
    match n {
        None => return true,
        Some(2) if s.take("emerald", 5) => {
            s.say(joss, "You're just handing it over? You really are my lucky charm. See you around.").await;
            s.leave(joss, 1.2);
            s.wait(60).await;
            return true;
        }
        Some(0) => {
            s.say(joss, "Yeah, that part actually stings a little.").await;
            s.wait(16).await;
            s.say(joss, "Better draw your weapon before I lose my nerve.").await;
        }
        Some(_) => s.say(joss, "Good. I hate robbing polite people.").await,
    }
    let l = s.place(joss);
    s.remove(joss);
    let foe = s.foe("byways:robber", "Joss", l);
    let won = s.beaten(&[foe], 2_400).await;
    if !won || flat(&s.p().location, &l) > 60.0 {
        return true;
    }
    let bag = server::get_entity(foe.0).map_or(l, |e| e.location);
    s.sound("item.armor.equip_chain", &bag, 1.0, 0.8);
    s.hint("§7Joss flees over the ridge, leaving his pack behind with three stolen purses inside.");
    s.gift("emerald", 12);
    s.gift("gold_ingot", 4);
    s.learn(30);
    s.forget("freed_guilty");
    s.wait(60).await;
    true
}
