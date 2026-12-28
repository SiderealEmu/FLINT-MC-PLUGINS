//! Events and commands.

use crate::config::Config;
use crate::fleet::{Fleet, STEP, peaceful};
use crate::folk::{self, Side};
use crate::ships::{CLASSES, class};
use crate::talk::Talk;
use crate::{content, sail};
use flint_plugin::prelude::*;
use flint_plugin::{info, warn};
use panels::Press;

pub const ADMIN: &str = "broadside.admin";
const LOOKS: [&str; 2] = [include_str!("../testbench/battle.toml"), include_str!("../testbench/ships.toml")];
const QUESTS: &str = include_str!("../data/quests.toml");

pub struct Broadside {
    fleet: Fleet,
    talk: Talk,
    /// Blows on mobs matter only while there are crews.
    hears: bool,
    /// Said once that Tidewright is missing.
    told: bool,
}

impl Broadside {
    fn listen(&mut self) {
        let want = !self.fleet.ships.is_empty();
        if want != self.hears {
            self.hears = want;
            for e in ["on_entity_damage", "on_entity_death", "on_interact_entity"] {
                if let Err(e) = server::hear(e, want) {
                    warn!("{e}");
                }
            }
        }
    }

    fn press(&mut self, p: &Player, press: Option<Press>) {
        if let Some(press) = press {
            self.talk.pressed(&mut self.fleet, p, press);
        }
    }

    /// `/broadside spawn <ship> [blocks away]`: ahead of whoever says it.
    fn spawn(&mut self, p: &Player, name: &str, far: f64) -> Result<String, String> {
        let c = class(name).ok_or_else(|| format!("There is no such ship. There are: {}.", CLASSES.iter().map(|c| c.id).collect::<Vec<_>>().join(", ")))?;
        self.fleet.ask_round();
        if !self.fleet.tide {
            return Err("Tidewright does not run, and ships need it.".into());
        }
        if peaceful() {
            return Err("There are no crews on peaceful.".into());
        }
        let (me, look) = ([p.location.x, p.location.z], p.location.yaw as f64 + 180.0);
        for turn in [0.0, 25.0, -25.0, 50.0, -50.0, 90.0, -90.0, 180.0] {
            let at = sail::along(me, look + turn, far);
            if let Some(sea) = self.fleet.sea_at(p.location.dimension, at) {
                self.fleet.launch(c, p.location.dimension, at, sea, sail::norm(look + turn + 90.0))?;
                self.listen();
                return Ok(format!("{}, to the {}.", self.fleet.ships.last().map_or("", |v| &v.name), sail::compass(look + turn)));
            }
        }
        Err("There is no open sea there, or something is in the way.".into())
    }

    fn command(&mut self, sender: &CommandSender, args: &[&str]) -> Result<String, String> {
        let far = |w: Option<&&str>, or: f64| w.map_or(Ok(or), |w| w.parse::<f64>().ok().filter(|f| (15.0..=150.0).contains(f)).ok_or("How far: 15 to 150 blocks.".to_string()));
        let me = || sender.player().cloned().ok_or("Only players are somewhere.".to_string());
        match args {
            [] => {
                let all: Vec<String> = self.fleet.ships.iter().map(|v| format!("§e{}§7 ({} {}): {} aboard, {:.0}% water, at {:.0} {:.0}", v.name, v.class.id, v.id, v.crew.len(), v.water * 100.0, v.frame.at[0], v.frame.at[2])).collect();
                Ok(if all.is_empty() { "§7No ship is at sea.".into() } else { all.join("\n") })
            }
            ["spawn", name, rest @ ..] => self.spawn(&me()?, name, far(rest.first(), 40.0)?),
            ["battle", rest @ ..] => {
                let (p, far) = (me()?, far(rest.first(), 45.0)?);
                self.spawn(&p, "brig", far)?;
                self.spawn(&p, "reaver", (far + 45.0).min(150.0))
            }
            // (For whoever looks after the plugin: where each of a crew stands, and where they should.)
            ["crew"] => Ok(self
                .fleet
                .ships
                .iter()
                .flat_map(|v| {
                    v.crew.iter().map(|s| {
                        let now = server::get_entity(s.id).map_or(s.at, |e| [e.location.x, e.location.y, e.location.z]);
                        let at = crate::vessel::Frame::of(v.id).unwrap_or(v.frame).aboard(now);
                        format!("{} {} {:?} {}: at {:.1} {:.1} {:.1}, place {:.1} {:.1} {:.1}, {:?}", v.id, s.kind.id, s.role, s.id, at[0], at[1], at[2], s.post[0], s.post[1], s.post[2], s.doing)
                    })
                })
                .collect::<Vec<_>>()
                .join("\n")),
            ["where", id] => {
                let f = id.parse().ok().and_then(crate::vessel::Frame::of).ok_or("There is no such ship.")?;
                Ok(format!("She is at {:.2} {:.2} {:.2}, heads {:.1}", f.at[0], f.at[1], f.at[2], f.yaw))
            }
            // (These go by the numbers that "crew" and the list of ships tell.)
            [what @ ("remove" | "flood"), id] => {
                let i = id.parse().ok().and_then(|id: i32| self.fleet.ships.iter().position(|v| v.id == id)).ok_or("There is no such ship.")?;
                if *what == "remove" {
                    self.fleet.remove(i);
                } else {
                    // As if cannonballs had gone through her all along the waterline.
                    let p = self.fleet.ships[i].plan.clone();
                    for z in (p.lo[2]..=p.hi[2]).step_by(2) {
                        for x in [p.lo[0], p.hi[0]] {
                            server::publish("powderkeg:hull", &format!("{id} {x} 0 {z} 4 -"));
                        }
                    }
                }
                Ok("Done.".into())
            }
            ["kill", id] => {
                let e = id.parse().ok().filter(|id| self.fleet.whose(*id).is_some()).and_then(server::get_entity).ok_or("There is no such sailor.")?;
                e.damage(1000.0);
                Ok("Done.".into())
            }
            ["clear"] => {
                let n = self.fleet.ships.len();
                self.fleet.clear();
                Ok(format!("{n} ships are gone."))
            }
            ["forgive"] => {
                self.fleet.angry.clear();
                Ok("The navy forgets.".into())
            }
            ["reload"] => {
                self.fleet.cfg = Config::load()?;
                Ok("Read again.".into())
            }
            _ => Err("/broadside [spawn <ship> [blocks] | battle [blocks] | clear | forgive | reload]".into()),
        }
    }
}

impl Plugin for Broadside {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Broadside".into(), ..info }
    }

    fn content() -> Content {
        content::content()
    }

    fn enable() -> Result<Broadside, String> {
        let cfg = Config::load()?;
        permission::declare(ADMIN, "Put ships to sea with /broadside and change the plugin's settings", 2)?;
        Command::new("broadside").description("Ships with crews: which are at sea").usage("/broadside [spawn <ship> [blocks] | battle | clear | forgive | reload]").permission(ADMIN).register()?;
        for e in ["on_entity_damage", "on_entity_death", "on_interact_entity"] {
            server::hear(e, false)?;
        }
        server::hear_with("on_interact", &["broadside:flare"])?;
        server::schedule(STEP as u32, STEP as u32);
        LOOKS.iter().for_each(|t| server::publish("testbench:test", t));
        server::publish("saga:quests", QUESTS);
        server::publish(peril::ASK, "");
        let seed = server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick();
        Ok(Broadside { fleet: Fleet::new(cfg, seed), talk: Talk::default(), hears: false, told: false })
    }

    fn disable(&mut self) {
        self.fleet.clear();
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.fleet.step();
        if self.fleet.now % 100 == 0 && !self.fleet.tide && !self.told {
            self.told = true;
            info!("Tidewright does not run: no ships will turn up without it.");
        }
        self.listen();
        Outcome::Allow
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        match topic.as_str() {
            peril::TOPIC => self.fleet.peril.hear(&payload),
            "powderkeg:hull" => self.fleet.hull_hit(&payload),
            "testbench:tests?" => LOOKS.iter().for_each(|t| server::publish("testbench:test", t)),
            "saga:quests?" => server::publish("saga:quests", QUESTS),
            _ => {}
        }
        Outcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, _amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        if folk::of(&entity.kind).is_some() && self.fleet.struck(&entity, &cause, attacker) { DamageOutcome::Cancel } else { DamageOutcome::Allow }
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        if folk::of(&entity.kind).is_some() {
            self.fleet.died(&entity, killer);
        }
        Outcome::Allow
    }

    fn on_interact_entity(&mut self, player: Player, entity: Entity, hand: Hand) -> Outcome {
        if hand != Hand::MainHand || folk::of(&entity.kind).is_none_or(|k| k.side == Side::Bad) {
            return Outcome::Allow;
        }
        let Some((i, k)) = self.fleet.whose(entity.id) else { return Outcome::Allow };
        if self.fleet.is_angry(&player.uuid) {
            return Outcome::Cancel;
        }
        let eyes = player.eyes();
        let _ = server::look_at(entity.id, eyes.point());
        let (ship, fights) = (self.fleet.ships[i].id, self.fleet.ships[i].foe.is_some());
        if self.fleet.ships[i].crew[k].kind.is_captain() && !fights {
            self.talk.begin(&mut self.fleet, &player, ship);
        } else {
            player.send_action_bar(&format!("§f{}", self.fleet.says(i)));
        }
        Outcome::Cancel
    }

    fn on_interact(&mut self, player: Player, _hand: Hand, item: Option<ItemStack>, _block: Option<BlockPos>) -> Outcome {
        if item.is_none_or(|i| i.id != "broadside:flare") || server::item_cooldown(player.id, "broadside:flare") > 0 {
            return Outcome::Allow;
        }
        let _ = server::set_item_cooldown(player.id, "broadside:flare", 60);
        self.fleet.ask_round();
        if !self.fleet.tide || peaceful() || player.location.dimension != Dimension::Overworld || !self.fleet.rescue(&player) {
            player.send_action_bar("§7Nobody could come here: there is not enough open sea around you.");
            return Outcome::Cancel;
        }
        self.listen();
        server::take_item(player.id, "broadside:flare", 1);
        let data = r#"{FireworksItem:{id:"minecraft:firework_rocket",count:1,components:{"minecraft:fireworks":{flight_duration:2b,explosions:[{shape:"large_ball",colors:[I;4619466,15259600]}]}}},LifeTime:30}"#;
        if let Err(e) = server::spawn_entity("minecraft:firework_rocket", player.eyes(), Some(data)) {
            warn!("the rocket does not fly: {e}");
        }
        player.send_action_bar("§eSomebody has seen it. The navy is on its way.");
        Outcome::Cancel
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        let press = self.talk.clicked(&player, menu, slot);
        self.press(&player, press);
        Outcome::Allow
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        let press = self.talk.closed(&player, menu);
        self.press(&player, press);
        Outcome::Allow
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        let press = self.talk.answered(&player, form, &response);
        self.press(&player, press);
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.talk.forget(player.id);
        self.fleet.forget(&player);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match self.command(&sender, &args) {
            Ok(text) => text.lines().for_each(server::reply),
            Err(text) => server::reply(&format!("§c{text}")),
        }
        self.listen();
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        if sender.player().is_some_and(|p| !p.has_permission(ADMIN)) {
            return Some(Vec::new());
        }
        let all: Vec<&str> = match args.len() {
            0 | 1 => vec!["spawn", "battle", "clear", "forgive", "reload"],
            2 if args[0] == "spawn" => CLASSES.iter().map(|c| c.id).collect(),
            _ => Vec::new(),
        };
        let last = args.last().map_or("", String::as_str);
        Some(all.into_iter().filter(|w| w.starts_with(last)).map(String::from).collect())
    }
}
