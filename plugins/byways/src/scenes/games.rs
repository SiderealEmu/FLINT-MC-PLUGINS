//! People who want to see what one can do.

use crate::land::{along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

/// How near a line comes to a point.
pub fn passes(from: &Location, to: &Location, point: &Location) -> f64 {
    let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let long = dx * dx + dy * dy + dz * dz;
    let t = if long < 1e-9 { 0.0 } else { (((point.x - from.x) * dx + (point.y - from.y) * dy + (point.z - from.z) * dz) / long).clamp(0.0, 1.0) };
    from.offset(dx * t, dy * t, dz * t).distance(point)
}

pub async fn pot_shots(s: Stage) -> bool {
    let sorrel = s.person("sorrel", "Sorrel", s.on(-2.4, 2.0));
    // The fence stands behind her, away from the player.
    let mut pots: Vec<(Who, Location)> = Vec::new();
    for (n, x) in [-3.0, -1.5, 0.0, 1.5, 3.0].into_iter().enumerate() {
        let l = s.on(x, -5.5);
        s.block("oak_fence", l, [1.0; 3]);
        if n % 2 == 0 {
            let top = l.offset(0.0, 1.0, 0.0);
            pots.push((s.block("decorated_pot", top, [0.6, 0.6, 0.6]), top.offset(0.0, 0.3, 0.0)));
        }
    }
    if !s.hail(sorrel, &["Hey! Got a good throwing arm?", "Three clay pots, eight snowballs! Nobody's cleared them all day!"], 6.0, 1_000).await {
        return false;
    }
    let n = s.ask(sorrel, "Eight snowballs for three pots. Break them all and I pay five emeralds. Miss even one and you owe me two.", &["Deal.", "Pass."]).await;
    if n != Some(0) {
        s.say(sorrel, "Fair enough. Better than losing two emeralds.").await;
        return n.is_some();
    }
    let had = s.count("snowball");
    s.give(ItemStack::new("minecraft:snowball", 8));
    s.mutter(sorrel, "Stand back behind the line—actually, wherever you like.");
    s.events();
    // Each ball in the air, with where it was last.
    let mut balls: Vec<(i32, Location)> = Vec::new();
    let (mut thrown, mut last) = (0, s.now());
    s.until(1_600, || {
        for e in s.events() {
            if let Event::Launch { by, shot } = e
                && by == s.p().id
                && let Some(b) = server::get_entity(shot).filter(|b| b.kind == "minecraft:snowball")
            {
                thrown += 1;
                last = s.now();
                balls.push((shot, s.p().eyes()));
                let _ = b;
            }
        }
        balls.retain_mut(|(id, was)| {
            // One that is gone flew on a little after it was last seen.
            let ball = server::get_entity(*id);
            let is = ball.as_ref().map_or(*was, |b| b.location);
            let ahead = server::velocity(*id).map_or(is, |v| is.offset(v.x * 2.0, v.y * 2.0, v.z * 2.0));
            if let Some(k) = pots.iter().position(|(_, at)| passes(was, &ahead, at) < 0.62) {
                let (pot, at) = pots.remove(k);
                s.sound("block.decorated_pot.shatter", &at, 1.4, 1.0);
                s.dust("block{block_state:\"minecraft:terracotta\"}", &at, 24, 0.25, 0.1);
                s.remove(pot);
                server::remove_entity(*id);
                s.mutter(sorrel, ["Alright, you've definitely got an arm.", "Two down. Getting nervous.", "First one's always the easy one."][pots.len()]);
                return false;
            }
            *was = is;
            ball.is_some()
        });
        pots.is_empty() || thrown >= 8 && balls.is_empty() && s.now() > last + 30 || s.away(sorrel) > 30.0
    })
    .await;
    // What she lent goes back.
    let left = s.count("snowball").saturating_sub(had);
    if left > 0 {
        server::take_item(s.p().id, "minecraft:snowball", left);
    }
    s.wait(30).await;
    match pots.len() {
        0 if thrown <= 3 => {
            s.say(sorrel, "Three throws, three pots.").await;
            s.say(sorrel, "Alright, I know when I'm beat. Take the purse—and this.").await;
            s.gift("emerald", 5);
            s.give(ItemStack::new("minecraft:bow", 1).named("§rSorrel's Spare Bow").enchant("minecraft:power", 2).enchant("minecraft:punch", 1));
            s.learn(30);
        }
        0 => {
            s.say(sorrel, "All three! Just finished setting those up, too.").await;
            s.gift("emerald", 5);
            s.learn(20);
        }
        n => {
            s.say(sorrel, if n == 1 { "Just one left—so close." } else { "Looks like the pots win this round." }).await;
            if s.take("emerald", 2) {
                s.say(sorrel, "Pleasure doing business.").await;
            } else {
                s.say(sorrel, "Wait, you don't even have two emeralds? Taking a bet with empty pockets... I almost respect it.").await;
            }
            s.learn(6);
        }
    }
    s.wait(80).await;
    true
}

pub async fn cups(s: Stage) -> bool {
    let quill = s.person("quill", "Quill", s.on(0.0, -1.0));
    let sideways = matches!(((s.at().yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    s.block("spruce_planks", s.on(0.0, 0.6), if sideways { [2.6, 0.75, 0.9] } else { [0.9, 0.75, 2.6] });
    let seat = |n: usize, high: f64| put(&s.on(0.0, 0.6), (n as f64 - 1.0) * 0.8, 0.75 + high, 0.0);
    if !s.hail(quill, &["Find the emerald! Three cups, simple as can be!", "Step right up! Easy coin if your eyes are sharp!"], 5.0, 1_000).await {
        return false;
    }
    let cups: Vec<Who> = (0..3).map(|n| s.block("flower_pot", seat(n, 0.0), [1.3, 1.1, 1.3])).collect();
    let grips: Vec<Who> = (0..3).map(|n| s.grip("cup", seat(n, 0.0), 0.7, 0.6)).collect();
    let mut stake = 2u32;
    let mut won = 0u32;
    // Which cup stands at which place.
    let mut order = [0usize, 1, 2];
    for round in 0..3 {
        let text = ["Two emeralds to play. Watch the cups, not my hands.", "Double or nothing? You're already on a roll.", "Last round, all in. I'll even slow it down for you."][round];
        let n = s.ask(quill, text, &[&format!("Play ({stake} emeralds)"), "I'm out."]).await;
        if n != Some(0) {
            break;
        }
        if round == 0 && !s.take("emerald", stake) {
            s.say(quill, "Come back when you've got emeralds to wager.").await;
            break;
        }
        // The emerald under its cup, for everybody to see.
        let mut spot = s.below(3);
        let gem = s.item("minecraft:emerald", seat(spot, 0.1), 0.45, false);
        s.move_to(cups[order[spot]], seat(spot, 0.7));
        s.sound("block.amethyst_block.chime", &seat(spot, 0.0), 1.0, 1.2);
        s.wait(34).await;
        s.move_to(cups[order[spot]], seat(spot, 0.0));
        s.wait(8).await;
        s.remove(gem);
        let step = [11u64, 8, 6][round];
        for _ in 0..[4, 7, 10][round] {
            let a = s.below(3);
            let b = (a + 1 + s.below(2)) % 3;
            order.swap(a, b);
            spot = if spot == a { b } else if spot == b { a } else { spot };
            s.sound("block.wood.step", &seat(1, 0.0), 0.8, 1.6);
            // Round each other, not through each other.
            for part in 1..=2u32 {
                let f = part as f64 / 2.0;
                for (place, from, side) in [(a, b, 0.35), (b, a, -0.35)] {
                    let x = (from as f64 - 1.0) * 0.8 * (1.0 - f) + (place as f64 - 1.0) * 0.8 * f;
                    let z = if part == 1 { side } else { 0.0 };
                    s.move_to(cups[order[place]], put(&s.on(0.0, 0.6), x, 0.75, z));
                }
                s.wait(step / 2).await;
            }
        }
        // The last time there is nothing under any of them.
        let cheats = round == 2;
        s.mutter(quill, if cheats { "There we go. Take your time—which cup?" } else { "Which cup? Click to pick." });
        if cheats {
            s.hint("§7You catch a flash of green slipping up his sleeve.");
        }
        s.events();
        let mut pick = None;
        s.until(600, || {
            for e in s.events() {
                if let Event::Click { on, .. } | Event::Blow { on, .. } = e {
                    if let Some(n) = grips.iter().position(|g| *g == on) {
                        pick = Some(n);
                    } else if on == quill {
                        pick = Some(9);
                    }
                }
            }
            pick.is_some() || s.away(quill) > 14.0
        })
        .await;
        let Some(pick) = pick else { break };
        if pick == 9 {
            // Not a cup: his sleeve.
            if cheats {
                s.sound("entity.item.pickup", &s.place(quill), 1.0, 1.4);
                s.say(quill, "Oh, that? Just my lucky emerald. I keep it up my sleeve.").await;
                s.say(quill, "Alright, alright, keep it down! Take the whole pot and forget you saw me.").await;
                won = stake * 2;
                s.gift("emerald", won as u8);
                s.give(ItemStack::new("minecraft:flower_pot", 3).named("§rQuill's Rigged Cups"));
                s.learn(35);
                s.leave(quill, 1.4);
                cups.iter().for_each(|c| s.remove(*c));
                s.wait(60).await;
                return true;
            }
            s.say(quill, "Hey, pick a cup, not me!").await;
            s.gift("emerald", stake.max(won) as u8);
            won = 0;
            break;
        }
        s.move_to(cups[order[pick]], seat(pick, 0.7));
        if !cheats && pick == spot {
            let gem = s.item("minecraft:emerald", seat(pick, 0.1), 0.45, false);
            s.sound("entity.player.levelup", &seat(pick, 0.0), 0.6, 1.5);
            won = stake * 2;
            s.wait(20).await;
            s.say(quill, ["Nice eye. Ready for another?", "Two for two. You're cleaning me out here."][round.min(1)]).await;
            stake *= 2;
            s.move_to(cups[order[pick]], seat(pick, 0.0));
            s.wait(8).await;
            s.remove(gem);
        } else {
            s.wait(16).await;
            won = 0;
            s.say(quill, if cheats { "Tough luck. Almost had it." } else { "Ooh, wrong cup. So close." }).await;
            s.sound("block.note_block.bass", &seat(pick, 0.0), 1.0, 0.6);
            break;
        }
    }
    if won > 0 {
        s.gift("emerald", won as u8);
        s.learn(12);
        s.say(quill, "Stop by again when my luck turns around.").await;
    }
    s.wait(80).await;
    true
}

pub async fn race(s: Stage) -> bool {
    let tam = s.person("tam", "Tam", s.at());
    if !s.hail(tam, &["Hey! Think you can outrun me?", "Up for a footrace?"], 6.0, 900).await {
        return false;
    }
    let p = s.p().location;
    let ahead = facing(&p, &s.at()) as f64;
    // A flag that both can get to on foot.
    let mut goal = None;
    for (turn, far) in [0.0, 20.0, -20.0, 40.0, -40.0, 65.0, -65.0, 90.0, -90.0].into_iter().flat_map(|t| [(t, 84.0), (t, 62.0)]) {
        let l = along(&s.at(), ahead + turn, far);
        let steps = (1..=(far / 6.0) as i32).map(|k| along(&s.at(), ahead + turn, k as f64 * 6.0));
        let heights: Vec<Option<i32>> = steps.map(|l| crate::land::ground(l.dimension, l.x as i32, l.z as i32).filter(|g| !g.wet && !g.built).map(|g| g.y)).collect();
        if heights.iter().all(Option::is_some) && heights.windows(2).all(|w| (w[0].unwrap_or(0) - w[1].unwrap_or(0)).abs() < 6) {
            goal = Some(Location { y: heights.last().copied().flatten().unwrap_or(64) as f64 + 1.0, ..l });
            break;
        }
    }
    let Some(goal) = goal else {
        s.say(tam, "Actually, forget it—look at this terrain. One of us is going to twist an ankle.").await;
        return true;
    };
    s.reach(170.0);
    s.block("red_banner", goal, [1.6, 1.6, 1.6]);
    s.block("red_wool", goal.offset(0.0, 3.2, 0.0), [0.9, 0.9, 0.9]);
    let n = s.ask(tam, "See that red flag up ahead? First one there takes three emeralds. Fair warning, I haven't lost a race yet.", &["You're on.", "Not interested."]).await;
    if n != Some(0) {
        s.say(tam, "Smart move. Save your coin.").await;
        return n.is_some();
    }
    if server::vehicle(s.p().id).is_some() {
        s.say(tam, "On foot—dismount first.").await;
        if !s.until(400, || server::vehicle(s.p().id).is_none()).await {
            return true;
        }
    }
    let line = s.place(tam);
    s.look(tam, &goal);
    for (n, high) in [("Three...", 0.8), ("Two...", 0.8), ("One...", 0.8)] {
        s.shout(tam, n);
        s.sound("block.note_block.hat", &line, 1.5, high);
        s.wait(20).await;
        if flat(&s.p().location, &line) > 9.0 {
            s.say(tam, "Hey! Wait for 'go'! Get back to the line!").await;
            s.until(400, || flat(&s.p().location, &s.place(tam)) < 5.0).await;
        }
    }
    s.shout(tam, "Go!");
    s.sound("block.note_block.bell", &line, 2.0, 1.4);
    let whole = flat(&line, &goal);
    let mut winner = None;
    let mut taunts = 0;
    s.until(1_400, || {
        let p = s.p();
        if server::vehicle(p.id).is_some() {
            server::dismount(p.id);
        }
        let (mine, his) = (flat(&p.location, &goal), flat(&s.place(tam), &goal));
        if s.now().is_multiple_of(16) {
            // He looks back, and runs as hard as he has to.
            let speed = if his < mine - 9.0 { 1.12 } else if his > mine + 6.0 { 1.48 } else { 1.3 };
            s.go(tam, &goal, speed);
            s.dust("minecraft:happy_villager", &goal.offset(0.0, 3.6, 0.0), 3, 0.4, 0.0);
        }
        if s.now().is_multiple_of(110) && taunts < 3 {
            taunts += 1;
            s.shout(tam, if his < mine { s.one(&["Pick up the pace!", "Want me to slow down a bit?", "I'm barely jogging here!"]) } else { s.one(&["Hold on, my bootlace!", "Hey, you jumped the start!", "Watch out, pothole!"]) });
        }
        if mine < 3.0 {
            winner = Some(true);
        } else if his < 3.0 {
            winner = Some(false);
        }
        winner.is_some() || mine > whole + 50.0
    })
    .await;
    match winner {
        Some(true) => {
            s.sound("ui.toast.challenge_complete", &goal, 0.7, 1.0);
            s.dust("firework", &goal.offset(0.0, 2.0, 0.0), 40, 0.6, 0.15);
            s.walk(tam, &s.p().location, 1.2, 200).await;
            s.say(tam, "Hold on... need to catch my breath...").await;
            s.say(tam, "Alright, no excuses. You beat me clean. Here.").await;
            s.gift("emerald", 3);
            s.give(ItemStack::new("minecraft:leather_boots", 1).named("§rTam's Running Boots").lore("§7Undefeated until today").enchant("minecraft:feather_falling", 3).enchant("minecraft:unbreaking", 2));
            s.learn(25);
        }
        Some(false) => {
            s.until(300, || s.away(tam) < 7.0).await;
            s.say(tam, "Told you I was fast.").await;
            if s.take("emerald", 3) {
                s.say(tam, "Thanks. Rematch anytime.").await;
            } else {
                s.say(tam, "No emeralds? Guess you owe me next time.").await;
            }
            s.learn(8);
        }
        None => {}
    }
    s.leave(tam, 1.3);
    s.wait(40).await;
    true
}

pub async fn duel(s: Stage) -> bool {
    let ysolde = s.person("ysolde", "Ysolde", s.at());
    s.holds(ysolde, "minecraft:iron_sword");
    s.block("bell[attachment=floor]", s.on(2.6, -0.6), [1.0; 3]);
    let bell = s.on(2.6, -0.6);
    if !s.hail(ysolde, &["You move like someone who knows their way around a blade.", "Hold on. Care to spar?"], 6.0, 1_000).await {
        return false;
    }
    let n = s.ask(ysolde, "First to two touches. Wait for the bell—swing early and it's a foul. Friendly match, no blood.", &["I'm ready.", "Not today."]).await;
    if n != Some(0) {
        s.say(ysolde, "Fair enough. Back to drills.").await;
        return n.is_some();
    }
    let (mut mine, mut hers, mut fouls) = (0, 0, 0);
    while mine < 2 && hers < 2 && fouls < 2 {
        s.mutter(ysolde, if mine + hers + fouls == 0 { "Step closer. Right there. Wait for the bell." } else { "Again." });
        if !s.until(400, || s.away(ysolde) < 3.4).await {
            s.say(ysolde, "Leaving already?").await;
            return true;
        }
        s.wait(20).await;
        s.events();
        let struck = |s: &Stage| s.events().iter().any(|e| matches!(e, Event::Blow { on, .. } if *on == ysolde));
        // She waits as long as she likes, and sometimes something else makes a noise.
        let bells = 50 + s.below(90) as u64;
        let feint = s.chance(0.5).then(|| 20 + s.below(24) as u64);
        let from = s.now();
        let early = s
            .until(bells, || {
                if feint.is_some_and(|f| s.now() - from == f / 2 * 2) {
                    s.sound("entity.parrot.ambient", &bell, 1.2, 0.6);
                    s.sound("block.wood.break", &bell, 1.2, 1.3);
                    s.swing(ysolde);
                }
                struck(&s)
            })
            .await;
        if early {
            fouls += 1;
            s.say(ysolde, if fouls == 1 { "That wasn't the bell. Watch your nerves." } else { "Twice early. We're done here." }).await;
            continue;
        }
        s.sound("block.bell.use", &bell, 3.0, 1.2);
        s.dust("crit", &bell.offset(0.0, 1.0, 0.0), 12, 0.3, 0.2);
        // She is quicker the second time.
        let time = [15, 12, 10][(mine + hers).min(2)] + if s.p().edition == Edition::Bedrock { 3 } else { 0 };
        if s.until(time, || struck(&s)).await {
            mine += 1;
            s.sound("entity.player.attack.crit", &s.place(ysolde), 1.0, 1.0);
            s.say(ysolde, if mine == 1 { "Clean hit. Good." } else { "Nice!" }).await;
        } else {
            hers += 1;
            s.swing(ysolde);
            let p = s.p();
            s.sound("entity.player.attack.sweep", &p.location, 1.0, 1.2);
            s.dust("sweep_attack", &p.location.offset(0.0, 1.0, 0.0), 1, 0.0, 0.0);
            let d = along(&Location::new(0.0, 0.0, 0.0), facing(&s.place(ysolde), &p.location) as f64, 0.45);
            server::add_velocity(p.id, Vec3::new(d.x, 0.2, d.z));
            s.say(ysolde, if hers == 1 { "My point. Too slow." } else { "That's two." }).await;
        }
    }
    if mine >= 2 {
        s.say(ysolde, "Three years on the road looking for a proper match, and I finally get one. Take this.").await;
        s.give(ItemStack::new("minecraft:iron_sword", 1).named("§rYsolde's Practice Blade").lore("§7Well-balanced, despite the wear").enchant("minecraft:sharpness", 3).enchant("minecraft:sweeping_edge", 1).enchant("minecraft:unbreaking", 2));
        s.holds(ysolde, "minecraft:stick");
        s.learn(35);
    } else if hers >= 2 {
        s.say(ysolde, "You're thinking too much. Next time, just react to the bell.").await;
        s.gift("cooked_beef", 4);
        s.learn(12);
    }
    s.leave(ysolde, 0.8);
    s.wait(60).await;
    true
}

pub async fn stone_sword(s: Stage) -> bool {
    let stone = s.at();
    s.block("mossy_cobblestone", stone, [1.3, 0.9, 1.3]);
    s.block("andesite", stone, [1.6, 0.4, 1.6]);
    // It hangs point down.
    let sword = s.mob(
        "minecraft:item_display",
        "The sword",
        stone.offset(0.0, 1.35, 0.0),
        "{item:{id:\"minecraft:golden_sword\",count:1},item_display:\"fixed\",teleport_duration:4,transformation:{translation:[0f,0f,0f],left_rotation:[0f,0f,0.9239f,-0.3827f],scale:[1.1f,1.1f,1.1f],right_rotation:[0f,0f,0f,1f]}}",
    );
    let hold = s.grip("The sword in the stone", stone, 1.5, 2.2);
    let ambrose = s.person("ambrose", "Ambrose", s.on(-2.6, 0.4));
    let fan = s.person("farmhand", "Big Joan", s.on(1.2, 1.7));
    let mut n = 0;
    s.every(70, move |s| {
        if n < 6 && s.away(fan) > 9.0 {
            s.swing(fan);
            s.sound("entity.player.attack.weak", &s.place(fan), 1.4, 0.7);
        }
        n += 1;
    });
    if !s.hail(ambrose, &["Step right up! Pull the sword from the stone—one emerald a try!", "Test your strength! Claim the blade of kings!"], 6.0, 1_000).await {
        return false;
    }
    s.say(fan, "Wait, it budged! I swear it moved a little!").await;
    s.leave(fan, 0.7);
    for go in 0..3 {
        let n = s.ask(ambrose, ["The Sword of Kings—stuck fast for four hundred years. One emerald, bare hands, no tools.", "Almost had it! Want another try?", "Third time's the charm. Care to go again?"][go], &["Pull the sword (1 emerald)", "Is it glued in there?", "No thanks."]).await;
        match n {
            Some(0) if s.take("emerald", 1) => {}
            Some(0) => {
                s.say(ambrose, "No emerald, no pull.").await;
                break;
            }
            Some(1) => {
                s.say(ambrose, "Glued? Please. Don't insult an ancient relic.").await;
                continue;
            }
            _ => break,
        }
        s.hint("§7Click the sword rapidly to pull it free");
        s.wait(20).await;
        s.events();
        let (mut pull, mut best, end) = (0.0f64, 0.0f64, s.now() + 150);
        s.until(150, || {
            for e in s.events() {
                if matches!(&e, Event::Click { on, .. } | Event::Blow { on, .. } if *on == hold || *on == sword) {
                    pull += 1.0;
                    s.sound("block.grindstone.use", &stone, 0.3, 0.6 + pull as f32 / 40.0);
                }
            }
            pull = (pull - 0.12).max(0.0);
            best = best.max(pull);
            s.gauge(&format!("Pull! {}", (end - s.now()).div_ceil(20)), pull / 24.0);
            s.move_to(sword, stone.offset(0.0, 1.35 + pull / 60.0, 0.0));
            pull >= 24.0
        })
        .await;
        if pull < 24.0 {
            s.move_to(sword, stone.offset(0.0, 1.35, 0.0));
            s.sound("block.stone.hit", &stone, 1.0, 0.6);
            continue;
        }
        s.move_to(sword, stone.offset(0.0, 2.6, 0.0));
        s.sound("block.slime_block.break", &stone, 1.5, 0.7);
        s.sound("ui.toast.challenge_complete", &stone, 1.0, 1.0);
        s.dust("firework", &stone.offset(0.0, 2.0, 0.0), 40, 0.4, 0.2);
        s.wait(40).await;
        s.say(ambrose, "Wait. It's not supposed to come out.").await;
        s.say(ambrose, "I used a whole pot of resin on that thing...").await;
        s.remove(sword);
        s.give(ItemStack::new("minecraft:golden_sword", 1).named("§6The Sword of Kings").lore("§7Still sticky with resin").enchant("minecraft:looting", 3).enchant("minecraft:unbreaking", 3).enchant("minecraft:smite", 2));
        s.say(ambrose, "Well... congratulations, Your Majesty. You wouldn't happen to know a good blacksmith, would you?").await;
        s.learn(35);
        s.wait(60).await;
        return true;
    }
    s.say(ambrose, "Guess the kingdom will have to wait.").await;
    s.learn(5);
    s.wait(80).await;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_that_flies_past_is_near() {
        let l = |x: f64, y: f64| Location::new(x, y, 0.0);
        assert!((passes(&l(0.0, 0.0), &l(10.0, 0.0), &l(5.0, 0.5)) - 0.5).abs() < 1e-9);
        assert!((passes(&l(0.0, 0.0), &l(10.0, 0.0), &l(12.0, 0.0)) - 2.0).abs() < 1e-9);
        assert!((passes(&l(1.0, 0.0), &l(1.0, 0.0), &l(1.0, 3.0)) - 3.0).abs() < 1e-9);
    }
}
