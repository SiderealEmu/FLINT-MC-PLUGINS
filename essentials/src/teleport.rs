//! Sending players places: now, after a wait, or to somewhere random.

use crate::plugin::{Ctx, Essentials, Res};
use crate::store::{Loc, dim_number, now, setting};
use crate::text::{duration, json};
use crate::world;
use flint_plugin::prelude::*;

/// A teleport that waits for the player to stand still.
pub struct Pending {
    pub uuid: String,
    pub to: Location,
    pub from: Location,
    /// Seconds since 1970 for the cooldown, and the tick it happens.
    pub due: u64,
    pub what: String,
}

/// Someone asked to teleport.
#[derive(Clone)]
pub struct Request {
    /// UUID of who asked.
    pub from: String,
    pub name: String,
    /// They want this player to come to them.
    pub here: bool,
    pub until: i64,
}

/// A random teleport looking for a place.
pub struct Random {
    uuid: String,
    dim: Dimension,
    at: (i32, i32),
    /// The chunk was kept loaded for this and must be let go.
    held: bool,
    tries: u32,
    /// Tick this place was asked for.
    since: u64,
}

/// Someone who went where nothing was loaded yet, to look at once it is.
pub struct Settle {
    uuid: String,
    to: Location,
    /// Where they came from, should there be nowhere to stand.
    from: Location,
    since: u64,
}

const TRIES: u32 = 24;
/// Ticks to wait for a chunk.
const PATIENCE: u64 = 200;

impl Essentials {
    /// Teleport a player who asked to go somewhere, after the wait and cooldown the config
    /// sets. `what` is said when they leave: `home`, `spawn`.
    pub fn go(&mut self, p: &Player, to: Location, what: &str) -> Res {
        if to.dimension != p.location.dimension && !self.cfg.teleport.between_dimensions && !p.has_permission("essentials.teleport.dimensions") {
            return Err("You may not teleport between dimensions".into());
        }
        self.teleport_ready(p)?;
        let to = self.checked(p, to)?;
        let delay = if p.has_permission("essentials.bypass.teleport-delay") { 0 } else { self.cfg.teleport.delay };
        self.pending.retain(|x| x.uuid != p.uuid);
        if delay == 0 {
            self.arrive(p, to, what);
            return Ok(());
        }
        p.send_message(&format!("§6Teleporting in §e{}§6. Don't move", duration(delay)));
        let due = server::current_tick() + delay as u64 * 20;
        self.pending.push(Pending { uuid: p.uuid.clone(), to, from: p.location, due, what: what.into() });
        Ok(())
    }

    fn teleport_ready(&self, p: &Player) -> Res {
        let left = self.online.get(&p.uuid).and_then(|s| s.cooldowns.get("#teleport")).map_or(0, |t| t - now());
        if left > 0 && !p.has_permission("essentials.bypass.teleport-cooldown") {
            return Err(format!("Wait {} before teleporting again", duration(left)).into());
        }
        Ok(())
    }

    /// The safe place next to one (config `teleport.safe`).
    fn checked(&self, p: &Player, to: Location) -> Res<Location> {
        if !self.careful(p) {
            return Ok(to);
        }
        world::safe_near(to).ok_or_else(|| "It is not safe there".into())
    }

    /// Whether a place must be safe for this player.
    pub fn careful(&self, p: &Player) -> bool {
        self.cfg.teleport.safe && !matches!(p.game_mode, GameMode::Creative | GameMode::Spectator)
    }

    /// The places that were not loaded when someone went there: move them to a safe spot
    /// beside it, or back, once there is something to look at.
    pub fn run_settling(&mut self) {
        let tick = server::current_tick();
        for x in std::mem::take(&mut self.settling) {
            let Some(p) = self.player(&x.uuid) else { continue };
            let l = p.location;
            let left = l.dimension != x.to.dimension || (l.x - x.to.x).abs().max((l.z - x.to.z).abs()) > 16.0;
            if left && tick > x.since + 5 {
                continue;
            }
            if !server::is_loaded(x.to.block()) {
                if tick - x.since < PATIENCE {
                    self.settling.push(x);
                }
                continue;
            }
            match world::safe_near(x.to).or_else(|| world::safe_column(x.to)) {
                Some(to) if (to.x, to.y, to.z) == (x.to.x, x.to.y, x.to.z) => {}
                Some(to) => p.teleport(to),
                None => {
                    p.teleport(x.from);
                    p.send_message("§cIt is not safe there");
                }
            }
        }
    }

    /// Teleport now, remembering where they were.
    pub fn arrive(&mut self, p: &Player, to: Location, what: &str) {
        let wait = self.cfg.teleport.cooldown;
        if let Some(s) = self.online.get_mut(&p.uuid) {
            s.user.back = Some(Loc::from(p.location));
            s.last = to;
            if wait > 0 {
                s.cooldowns.insert("#teleport".into(), now() + wait);
            }
        }
        self.settling.retain(|x| x.uuid != p.uuid);
        if self.careful(p) && !server::is_loaded(to.block()) {
            self.settling.push(Settle { uuid: p.uuid.clone(), to, from: p.location, since: server::current_tick() });
        }
        p.teleport(to);
        server::play_sound("minecraft:entity.enderman.teleport", to, 0.4, 1.2, Some(p.id));
        if !what.is_empty() {
            p.send_action_bar(&format!("§6Teleported to §e{what}"));
        }
    }

    /// A player was hurt: teleports that wait for them stop.
    pub fn hurt(&mut self, p: &Player) {
        if self.pending.iter().any(|x| x.uuid == p.uuid) {
            self.pending.retain(|x| x.uuid != p.uuid);
            p.send_message("§cTeleport cancelled: you were hurt");
        }
    }

    pub fn run_pending(&mut self) {
        let tick = server::current_tick();
        for x in std::mem::take(&mut self.pending) {
            let Some(p) = self.player(&x.uuid) else { continue };
            let l = p.location;
            let moved = (l.x - x.from.x).abs().max((l.z - x.from.z).abs()) > 0.3 || (l.y - x.from.y).abs() > 1.0 || l.dimension != x.from.dimension;
            if moved && !p.has_permission("essentials.bypass.teleport-move") {
                p.send_message("§cTeleport cancelled: you moved");
            } else if x.due <= tick {
                self.arrive(&p, x.to, &x.what);
            } else {
                self.pending.push(x);
            }
        }
    }

    // ----- requests -----

    /// Ask a player for a teleport (`here`: that they come).
    pub fn ask(&mut self, ctx: &Ctx, to: &Player, here: bool) -> Res {
        let p = ctx.me()?.clone();
        if p.uuid == to.uuid {
            return Err("That is you".into());
        }
        let Some(s) = self.online.get(&to.uuid) else { return Err("They are not online".into()) };
        let name = self.display(to);
        if s.user.tp_off && !ctx.may("tptoggle.exempt") {
            return Err(format!("{name}§c does not take teleport requests").into());
        }
        if s.user.ignores.contains(&p.uuid) {
            // They are not told why.
            ctx.say(format!("§6Request sent to §e{name}"));
            return Ok(());
        }
        if s.user.tp_auto && !here && s.user.jail.is_none() {
            ctx.say(format!("§e{name}§6 takes every request"));
            return self.go(&p, to.location, &name);
        }
        let until = now() + self.cfg.teleport.request_timeout;
        let asker = self.display(&p);
        let s = self.online.get_mut(&to.uuid).unwrap();
        s.requests.retain(|r| r.from != p.uuid);
        s.requests.push(Request { from: p.uuid.clone(), name: p.name.clone(), here, until });
        to.send_message(&if here { format!("§e{asker}§6 asks you to teleport to them") } else { format!("§e{asker}§6 asks to teleport to you") });
        self.answer_buttons(to, &p.name);
        to.play_sound("minecraft:block.note_block.pling");
        ctx.say(format!("§6Request sent to §e{name}§6. §e/tpacancel§6 takes it back"));
        Ok(())
    }

    /// "Accept" and "Deny" to click on Java, the commands to type on Bedrock.
    fn answer_buttons(&self, to: &Player, asker: &str) {
        if to.edition == Edition::Bedrock {
            to.send_message(&format!("§6Type §a/tpaccept {asker}§6 or §c/tpdeny {asker}"));
            return;
        }
        let button = |label: &str, col: &str, cmd: &str| {
            let run = json(&format!("/{cmd} {asker}"));
            format!(r#"{{"text":{},"color":"{col}","click_event":{{"action":"run_command","command":{run}}},"hover_event":{{"action":"show_text","value":{run}}}}}"#, json(label))
        };
        server::run_command(&format!("tellraw {} [\"\",{},\"  \",{}]", to.name, button("[Accept]", "green", "tpaccept"), button("[Deny]", "red", "tpdeny")));
    }

    // ----- random -----

    /// How far /tpr goes in a dimension, and from where: min, max, centre x and z.
    pub fn random_range(&self, d: Dimension) -> (i32, i32, i32, i32) {
        let saved = setting(&format!("tpr.{}", dim_number(d))).and_then(|v| {
            let n: Vec<i32> = v.split(' ').filter_map(|w| w.parse().ok()).collect();
            (n.len() == 4).then(|| (n[0], n[1], n[2], n[3]))
        });
        saved.unwrap_or((self.cfg.random_teleport.min_range, self.cfg.random_teleport.max_range, 0, 0))
    }

    pub fn go_random(&mut self, p: &Player) -> Res {
        if self.random.iter().any(|r| r.uuid == p.uuid) {
            return Err("Already looking for a place".into());
        }
        let d = p.location.dimension;
        p.send_action_bar("§6Looking for a safe place...");
        let r = self.pick(Random { uuid: p.uuid.clone(), dim: d, at: (0, 0), held: false, tries: 0, since: 0 });
        self.random.push(r);
        Ok(())
    }

    fn pick(&self, mut r: Random) -> Random {
        let (min, max, cx, cz) = self.random_range(r.dim);
        // Even over the ring between the two distances.
        let (a, b) = (min as f64 * min as f64, max as f64 * max as f64);
        let far = (a + fastrand::f64() * (b - a)).sqrt();
        let angle = fastrand::f64() * std::f64::consts::TAU;
        r.at = (cx + (far * angle.cos()) as i32, cz + (far * angle.sin()) as i32);
        r.tries += 1;
        r.since = server::current_tick();
        let here = BlockPos { dimension: r.dim, x: r.at.0, y: 64, z: r.at.1 };
        r.held = !server::is_loaded(here) && {
            let out = server::run_command(&format!("execute in {} run forceload add {} {}", world::dim_id(r.dim), r.at.0, r.at.1));
            !out.iter().any(|l| l.contains("No chunks"))
        };
        r
    }

    fn let_go(r: &Random) {
        if r.held {
            server::run_command(&format!("execute in {} run forceload remove {} {}", world::dim_id(r.dim), r.at.0, r.at.1));
        }
    }

    pub fn run_random(&mut self) {
        let tick = server::current_tick();
        for r in std::mem::take(&mut self.random) {
            let Some(p) = self.player(&r.uuid) else {
                Self::let_go(&r);
                continue;
            };
            let here = BlockPos { dimension: r.dim, x: r.at.0, y: 64, z: r.at.1 };
            let loaded = server::is_loaded(here);
            if !loaded && tick - r.since < PATIENCE {
                self.random.push(r);
                continue;
            }
            let y = if loaded { world::surface(r.dim, r.at.0, r.at.1) } else { None };
            let place = y.map(|y| Location { dimension: r.dim, x: r.at.0 as f64 + 0.5, y: y as f64, z: r.at.1 as f64 + 0.5, yaw: p.location.yaw, pitch: 0.0 });
            match place {
                Some(to) if p.location.dimension == r.dim => {
                    if let Err(f) = self.go(&p, to, "somewhere new") {
                        Self::fail(&Ctx::player(&p), f, "");
                    } else if self.cfg.random_teleport.cooldown > 0 {
                        let until = now() + self.cfg.random_teleport.cooldown;
                        if let Some(s) = self.online.get_mut(&p.uuid) {
                            s.cooldowns.insert("#random".into(), until);
                        }
                    }
                    Self::let_go(&r);
                }
                None if r.tries < TRIES => {
                    Self::let_go(&r);
                    let next = self.pick(r);
                    self.random.push(next);
                }
                _ => {
                    Self::let_go(&r);
                    p.send_message("§cFound no safe place. Try again");
                }
            }
        }
    }

    pub fn drop_random(&mut self, uuid: &str) {
        self.random.retain(|r| {
            if r.uuid == uuid {
                Self::let_go(r);
            }
            r.uuid != uuid
        });
    }

    pub fn stop_random(&mut self) {
        for r in std::mem::take(&mut self.random) {
            Self::let_go(&r);
        }
    }
}
