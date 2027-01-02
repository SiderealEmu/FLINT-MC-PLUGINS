//! Finding what each player looks at, and showing it.

use crate::config::{self, Choice, Config, Place};
use crate::facts::{self, Fit, State};
use crate::names;
use flint_plugin::prelude::*;
use flint_plugin::{BarColor, BlockInfo, BlockPos, BossBar, Command, CommandSender, Form, FormResponse, FormValue, RayStops, RayTarget, TagKind, storage};
use std::collections::HashMap;

const BAR: &str = "look";
/// Looks that find nothing before the line goes: the eye slips off things all the time, and
/// other bars would jump up and down.
const LINGER: u8 = 2;
/// Text above the hotbar fades after about two seconds, so it is said again.
const SAY_AGAIN: u64 = 20;
/// Whoever is so near to a wither is shown it, and its bar; the dragon's reaches further.
const WITHER: &str = "@e[type=minecraft:wither,distance=..160]";
const DRAGON: &str = "@e[type=minecraft:ender_dragon,distance=..320]";
/// How near the middle of a raid its bar is seen.
const RAID_RANGE: f64 = 96.0;
/// How often to ask where the raids are, while there are any. (It needs the whole world.)
const RAIDS: u64 = 100;
/// For how many ticks an answer about a kind of block or tool holds. Those change only when
/// data packs are loaded again.
const KNOWN: u64 = 20;
const GAP: &str = " §8| ";

/// What a player is shown.
#[derive(Clone, PartialEq, Debug)]
struct Line {
    text: String,
    progress: f32,
    color: BarColor,
}

struct Viewer {
    uuid: String,
    choice: Choice,
    shown: Option<Line>,
    place: Place,
    missed: u8,
    /// The tick the text above the hotbar was last sent at.
    said: u64,
    /// A wither, the dragon or a raid is near, and its bar needs the place.
    boss: bool,
    /// A fish is on their line, and its bars have the top of the screen.
    fishing: bool,
}

pub struct Whatsit {
    cfg: Config,
    viewers: HashMap<i32, Viewer>,
    forms: HashMap<u32, i32>,
    /// What the plugins that add blocks are called.
    sources: HashMap<String, String>,
    turns: u64,
    /// Whether anything moves in one piece anywhere, as of this turn.
    ships: bool,
    known: Known,
    /// The bars of other plugins' bosses.
    bars: bars::Up,
    /// Where raids go on. Asked for at the first turn, then only while there are any.
    raids: Vec<Location>,
    raids_due: Option<u64>,
}

/// What the server said in the last second about blocks and tools: many players look at the
/// same few, and each for a while.
#[derive(Default)]
struct Known {
    since: u64,
    blocks: HashMap<String, Option<BlockInfo>>,
    /// Whether an item (the first) has a tag (the second).
    tagged: HashMap<(String, &'static str), bool>,
    /// The lines about blocks, but for those that change with a block's data.
    lines: HashMap<Asked, Option<Line>>,
}

/// All that the line about a block goes by.
#[derive(PartialEq, Eq, Hash)]
struct Asked {
    state: String,
    details: bool,
    source: bool,
    /// Whether to name the tool it needs, and what is in the hand then.
    tool: bool,
    held: Option<String>,
}

impl Known {
    fn forget_old(&mut self, now: u64) {
        if now >= self.since + KNOWN {
            *self = Known { since: now, ..Known::default() };
        }
    }

    fn block(&mut self, id: &str) -> Option<&BlockInfo> {
        if !self.blocks.contains_key(id) {
            self.blocks.insert(id.to_string(), server::get_block_info(id));
        }
        self.blocks[id].as_ref()
    }

    fn tagged(&mut self, item: &str, tag: &'static str) -> bool {
        *self.tagged.entry((item.to_string(), tag)).or_insert_with(|| server::has_tag(TagKind::Item, item, tag))
    }
}

fn key(uuid: &str) -> String {
    format!("player/{uuid}")
}

/// The game's own mobs with a bar at the top of the screen.
fn is_boss(e: &Entity) -> bool {
    matches!(e.kind.as_str(), "minecraft:ender_dragon" | "minecraft:wither")
}

/// Entities worth a name: mobs and what one rides. Players, and
/// people made of mannequins, have theirs over their heads.
fn worth_naming(e: &Entity) -> bool {
    let kind = names::split(&e.kind).1;
    if matches!(kind, "player" | "mannequin" | "armor_stand") {
        return false;
    }
    e.max_health > 0.0 || kind.ends_with("minecart") || kind.ends_with("boat") || kind.ends_with("raft")
}

impl Viewer {
    fn load(p: &Player, first: Choice) -> Viewer {
        let choice = storage::get(&key(&p.uuid)).and_then(|s| Choice::from_text(&s)).unwrap_or(first);
        Viewer { uuid: p.uuid.clone(), choice, shown: None, place: choice.place, missed: 0, said: 0, boss: false, fishing: false }
    }

    fn hide(&mut self, id: i32) {
        if self.shown.take().is_some() {
            match self.place {
                Place::Top => server::remove_boss_bar(id, BAR),
                Place::Hotbar => server::send_action_bar(id, ""),
            }
        }
    }

    fn show(&mut self, id: i32, edition: Edition, line: Line, now: u64) {
        if self.place != self.choice.place {
            self.hide(id);
            self.place = self.choice.place;
        }
        let same = self.shown.as_ref() == Some(&line);
        match self.place {
            Place::Top if !same => {
                // Flint shows Bedrock a changed bar as if it were new, and the game keeps the
                // words of the one that is there already. So that one goes first.
                if edition == Edition::Bedrock && self.shown.is_some() {
                    server::remove_boss_bar(id, BAR);
                }
                server::set_boss_bar(id, BAR, &BossBar::new(&line.text, line.progress).color(line.color));
            }
            Place::Hotbar if !same || now >= self.said + SAY_AGAIN => {
                server::send_action_bar(id, &line.text);
                self.said = now;
            }
            _ => {}
        }
        self.shown = Some(line);
    }
}

impl Whatsit {
    fn name(&self, id: &str, known: fn(&str) -> String) -> String {
        self.cfg.names.get(id).cloned().unwrap_or_else(|| known(id))
    }

    /// What the plugin or data pack with this id is called.
    fn source(&mut self, space: &str) -> String {
        if !self.sources.contains_key(space) {
            self.sources.extend(server::plugins().into_iter().map(|p| (p.id, names::plugin(&p.name))));
        }
        self.sources.entry(space.to_string()).or_insert_with(|| names::plugin(space)).clone()
    }

    /// The line about a block. `pos` is where it is, unless it is part of a moving structure.
    fn block_line(&mut self, p: &Player, c: &Choice, state: String, pos: Option<BlockPos>) -> Option<Line> {
        let tool = c.tool && pos.is_some() && matches!(p.game_mode, GameMode::Survival | GameMode::Adventure);
        let held = p.held_item.as_ref().filter(|_| tool).map(|i| i.id.clone());
        let asked = Asked { state, details: c.details, source: c.source, tool, held };
        let id = State::new(&asked.state).id;
        if let Some(at) = pos.filter(|_| c.details && facts::has_data(id)) {
            return self.new_block_line(&asked, server::block_data(at));
        }
        if let Some(line) = self.known.lines.get(&asked) {
            return line.clone();
        }
        let line = self.new_block_line(&asked, None);
        self.known.lines.insert(asked, line.clone());
        line
    }

    fn new_block_line(&mut self, asked: &Asked, data: Option<String>) -> Option<Line> {
        let s = State::new(&asked.state);
        if facts::unseen(s.id) {
            return None;
        }
        let mut text = format!("§f{}", self.name(s.id, names::block));
        let mut progress = 0.0;
        if asked.details {
            if let Some((what, part)) = facts::detail(&s, data.as_deref()) {
                text += &format!("{GAP}§e{what}");
                progress = part.unwrap_or(0.0);
            }
        }
        if asked.tool {
            if let Some((hardness, tool, needs)) = self.known.block(s.id).map(|i| (i.hardness, i.tool, i.needs)) {
                if hardness < 0.0 {
                    text += &format!("{GAP}§cUnbreakable");
                } else if let Some(kind) = tool.filter(|_| hardness > 0.0) {
                    let held = asked.held.as_deref();
                    let tag = facts::KINDS.iter().find(|k| k.0 == kind).map_or("", |k| k.1);
                    let same = held.is_some_and(|h| self.known.tagged(h, tag));
                    let name = facts::tool_name(kind, needs);
                    text += &match facts::fit(held, same, needs) {
                        Fit::Right => format!("{GAP}§a{name} ✔"),
                        Fit::Wrong => format!("{GAP}§c{name} ✘"),
                        Fit::Neither => format!("{GAP}§7{name}"),
                    };
                }
            }
        }
        self.add_source(&mut text, asked.source, s.id);
        Some(Line { text, progress, color: BarColor::Green })
    }

    fn mob_line(&mut self, c: &Choice, e: &Entity) -> Line {
        let kind = self.name(&e.kind, names::entity);
        let mut text = match &e.name {
            Some(n) if *n != kind => format!("§f{n}§r §7({kind})"),
            _ => format!("§f{kind}"),
        };
        let mut progress = 0.0;
        if e.max_health > 0.0 {
            text += &format!("{GAP}§c{}/{} ❤", hearts(e.health), hearts(e.max_health));
            progress = (e.health / e.max_health).clamp(0.0, 1.0);
        }
        self.add_source(&mut text, c.source, &e.kind);
        Line { text, progress, color: BarColor::Red }
    }

    fn add_source(&mut self, text: &mut String, wanted: bool, id: &str) {
        let space = names::split(id).0;
        if wanted && space != "minecraft" {
            *text += &format!("{GAP}§b{}", self.source(space));
        }
    }

    /// What there is to say about what a player looks at.
    fn look(&mut self, p: &Player, c: &Choice) -> Option<Line> {
        let eyes = p.eyes();
        let (way, reach) = (eyes.direction(), self.cfg.reach);
        let ray = |stops| server::raycast(eyes, way, reach, stops, Some(p.id));
        let stops = if c.mobs { RayStops::BLOCKS | RayStops::ENTITIES } else { RayStops::BLOCKS };
        // Most looks end at nothing or at something solid, and with fluids asked for as well
        // one ray tells both. Only what is behind the top of a fluid takes another.
        let (mut hit, mut fluid) = match ray(stops | RayStops::FLUIDS) {
            Some(h) if matches!(&h.target, RayTarget::Block(b) if may_be_fluid(&b.block)) => (ray(stops), Some(h)),
            first => (first, None),
        };
        if let Some(RayTarget::Entity(e)) = hit.as_ref().map(|h| &h.target) {
            // (Who hides from players must not be given away here.)
            if worth_naming(e) && !is_boss(e) && !self.bars.of_mob(p.id, e.id) && !server::effects(e.id).iter().any(|f| f.id == "minecraft:invisibility") {
                return Some(self.mob_line(c, e));
            }
            hit = ray(RayStops::BLOCKS);
            if hit.is_none() && fluid.is_none() {
                fluid = ray(RayStops::FLUIDS);
            }
        }
        // Ships, trains and what else moves in one piece.
        let ship = if self.ships { server::raycast_structures(eyes, way, reach) } else { None };
        if let Some(s) = ship.filter(|s| hit.as_ref().is_none_or(|h| s.distance < h.distance)) {
            return self.block_line(p, c, s.block, None);
        }
        // Whoever is under water knows that it is water.
        let hit = hit.or_else(|| fluid.filter(|_| !wet(&server::get_block(eyes.block()))))?;
        let RayTarget::Block(b) = hit.target else { return None };
        // A line that ends at the top of water names what is in the water: a plant, a slab.
        self.block_line(p, c, b.block, Some(b.pos))
    }

    /// Whether one of the game's own bars has the top of a player's screen.
    fn game_bar(&self, at: Location) -> bool {
        let any = |who| server::select(who, at, None).is_ok_and(|found| !found.is_empty());
        self.raids.iter().any(|r| r.dimension == at.dimension && r.distance(&at) < RAID_RANGE) || any(WITHER) || at.dimension == Dimension::TheEnd && any(DRAGON)
    }

    fn look_for_raids(&mut self, now: u64, players: &[Player]) {
        if self.raids_due.is_none_or(|due| now < due) {
            return;
        }
        let mut worlds = vec![Dimension::Overworld];
        for p in players {
            if !worlds.contains(&p.location.dimension) {
                worlds.push(p.location.dimension);
            }
        }
        self.raids = worlds.into_iter().flat_map(server::raids).map(|r| r.center.center()).collect();
        self.raids_due = (!self.raids.is_empty() || players.is_empty()).then_some(now + RAIDS);
    }

    fn turn(&mut self) {
        self.turns += 1;
        let now = server::current_tick();
        self.known.forget_old(now);
        let players = server::online_players();
        self.bars.forget_old(now);
        self.look_for_raids(now, &players);
        self.ships = !players.is_empty() && !server::structures().is_empty();
        for p in players {
            let first = self.cfg.at_first;
            let v = self.viewers.entry(p.id).or_insert_with(|| Viewer::load(&p, first));
            let (c, mut boss) = (v.choice, v.boss);
            // Bedrock's screen has room for one bar.
            if p.edition == Edition::Bedrock && c.on && c.place == Place::Top && (self.turns + p.id as u64).is_multiple_of(5) {
                boss = self.game_bar(p.location);
            }
            let Some(v) = self.viewers.get_mut(&p.id) else { continue };
            v.boss = boss;
            let boss = (boss || v.fishing || p.edition == Edition::Bedrock && self.bars.any(p.id)) && c.place == Place::Top;
            let line = if c.on && p.health > 0.0 && !boss { self.look(&p, &c) } else { None };
            let Some(v) = self.viewers.get_mut(&p.id) else { continue };
            match line {
                Some(line) => {
                    v.missed = 0;
                    v.show(p.id, p.edition, line, now);
                }
                None => {
                    v.missed = v.missed.saturating_add(1);
                    if v.missed >= LINGER || !c.on || boss {
                        v.hide(p.id);
                    }
                }
            }
        }
    }

    fn change(&mut self, p: &Player, f: impl FnOnce(&mut Choice)) {
        let first = self.cfg.at_first;
        let v = self.viewers.entry(p.id).or_insert_with(|| Viewer::load(p, first));
        f(&mut v.choice);
        if let Err(e) = storage::set(&key(&v.uuid), v.choice.to_text()) {
            flint_plugin::warn!("cannot keep a player's settings: {e}");
        }
    }

    fn settings(&mut self, p: &Player) {
        let c = self.viewers.get(&p.id).map_or(self.cfg.at_first, |v| v.choice);
        let form = Form::input("HUD Settings")
            .toggle("Show HUD", c.on)
            .dropdown("Position", &["Top of screen", "Above hotbar"], (c.place == Place::Hotbar) as u32)
            .toggle("Show mobs and health", c.mobs)
            .toggle("Show required tool", c.tool)
            .toggle("Show block details", c.details)
            .toggle("Show plugin source", c.source)
            .submit("Save");
        match panels::show_form(p, &form) {
            Ok(n) => {
                self.forms.insert(n, p.id);
            }
            Err(e) => p.send_message(&format!("§c{e}")),
        }
    }
}

/// Health in half hearts, without needless decimals.
fn hearts(h: f32) -> String {
    let h = (h * 10.0).ceil() / 10.0;
    if h.fract() == 0.0 { format!("{h:.0}") } else { format!("{h:.1}") }
}

impl Plugin for Whatsit {
    fn content() -> Content {
        panels::content(Content::new(), "whatsit", &[], &panels::looks::LENS)
    }

    fn enable() -> Result<Self, String> {
        let cfg = config::parse(&flint_plugin::config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        Command::new("whatsit").description("Configure the block and mob info HUD").usage("/whatsit [on | off | top | hotbar]").register()?;
        server::schedule(cfg.every_ticks, cfg.every_ticks);
        Ok(Whatsit { cfg, viewers: HashMap::new(), forms: HashMap::new(), sources: HashMap::new(), turns: 0, ships: false, known: Known::default(), bars: bars::Up::default(), raids: Vec::new(), raids_due: Some(0) })
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.turn();
        Outcome::Allow
    }

    /// A raid begins, or comes to an end: where it is, is asked at the next turn.
    fn on_raid(&mut self, _raid: Raid, _step: RaidStep, _player: Option<Player>) -> Outcome {
        self.raids_due = Some(0);
        Outcome::Allow
    }

    fn on_plugin_stop(&mut self, id: String, _why: PluginEnd) -> Outcome {
        self.bars.stopped(&id);
        if id == "creel" {
            self.viewers.values_mut().for_each(|v| v.fishing = false);
        }
        Outcome::Allow
    }

    /// `bars:up`: whose screens have a boss's bar of another plugin. `creel:fight`
    /// (`<player's entity id> on|off`): somebody fights a fish.
    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if topic == bars::TOPIC {
            self.bars.hear(server::current_tick(), &from, &payload);
        }
        if topic == "creel:fight" {
            let mut words = payload.split(' ');
            let id: Option<i32> = words.next().and_then(|w| w.parse().ok());
            if let Some(v) = id.and_then(|id| self.viewers.get_mut(&id)) {
                v.fishing = words.next() == Some("on");
            }
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.viewers.remove(&player.id);
        self.forms.retain(|_, p| *p != player.id);
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let CommandSender::Player(p) = sender else {
            server::reply("Only players can use this command.");
            return Outcome::Allow;
        };
        match args.first().map(String::as_str) {
            None => self.settings(&p),
            Some("on") => {
                self.change(&p, |c| c.on = true);
                server::reply("§aWhatsit HUD enabled.");
            }
            Some("off") => {
                self.change(&p, |c| c.on = false);
                server::reply("§7Whatsit HUD disabled.");
            }
            Some("top") => {
                self.change(&p, |c| (c.on, c.place) = (true, Place::Top));
                server::reply("§aWhatsit HUD moved to the top of the screen.");
            }
            Some("hotbar") => {
                self.change(&p, |c| (c.on, c.place) = (true, Place::Hotbar));
                server::reply("§aWhatsit HUD moved above the hotbar.");
            }
            Some(_) => server::reply("§cUsage: /whatsit [on | off | top | hotbar]"),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let typed = args.last().map_or("", String::as_str);
        (args.len() <= 1).then(|| ["on", "off", "top", "hotbar"].into_iter().filter(|o| o.starts_with(typed)).map(String::from).collect())
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        let Some((form, response)) = panels::filled(&player, form, response) else { return Outcome::Allow };
        if self.forms.remove(&form).is_none() {
            return Outcome::Allow;
        }
        let FormResponse::Values(v) = response else { return Outcome::Allow };
        if let [FormValue::Toggle(on), FormValue::Choice(place), FormValue::Toggle(mobs), FormValue::Toggle(tool), FormValue::Toggle(details), FormValue::Toggle(source)] = v[..] {
            let place = if place == 1 { Place::Hotbar } else { Place::Top };
            self.change(&player, |c| *c = Choice { on, place, mobs, tool, details, source });
            player.send_message("§aHUD settings saved.");
        }
        Outcome::Allow
    }
}

/// Whether a block is full of water.
fn wet(block: &str) -> bool {
    let name = block.split('[').next().unwrap_or(block);
    matches!(name, "minecraft:water" | "minecraft:bubble_column" | "minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:seagrass" | "minecraft:tall_seagrass") || block.contains("waterlogged=true")
}

/// Whether a ray that stops at fluids too may have stopped at one here. (Of a plugin's
/// block nobody can tell: it may be a liquid.)
fn may_be_fluid(block: &str) -> bool {
    !block.starts_with("minecraft:") || block.starts_with("minecraft:lava[") || block == "minecraft:lava" || wet(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_holds_a_fluid_is_looked_behind() {
        for block in ["minecraft:water[level=0]", "minecraft:lava[level=3]", "minecraft:lava", "minecraft:kelp[age=1]", "minecraft:tall_seagrass[half=upper]", "minecraft:oak_slab[type=bottom,waterlogged=true]", "gems:acid"] {
            assert!(may_be_fluid(block), "{block}");
        }
        for block in ["minecraft:stone", "minecraft:lava_cauldron", "minecraft:water_cauldron[level=1]", "minecraft:oak_slab[type=bottom,waterlogged=false]"] {
            assert!(!may_be_fluid(block), "{block}");
        }
    }
}
