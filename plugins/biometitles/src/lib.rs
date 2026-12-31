//! Biome Titles for Flint: the name of a biome or dimension on the screen when a player
//! comes into it.
//!
//! - [`walk`]: when a player has come into a biome.
//! - [`names`]: what it is called and how that looks.
//! - [`java`]: how Java shows it high up and small. For Bedrock a file of its interface
//!   (`assets/hud_screen.json`) says that, for all titles.
//! - [`config`]: the settings.

pub mod config;
pub mod java;
pub mod names;
pub mod walk;

use config::Config;
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use std::collections::{HashMap, HashSet, VecDeque};
use walk::{Entered, Walk};

/// How often players are looked at, in ticks.
const BEAT: u32 = 10;
const ADMIN: &str = "biometitles.admin";

/// What another plugin said about a biome of its own.
struct Look {
    name: String,
    colour: char,
    about: String,
}

struct Title {
    name: String,
    line: String,
    /// With its pitch.
    sound: Option<(String, f32)>,
    chat: Option<String>,
}

struct Visitor {
    /// None until the land around them is loaded.
    walk: Option<Walk>,
    /// The biomes they have been in, by short id, in the order they found them.
    found: Vec<String>,
    /// They turned the titles off.
    off: bool,
    /// Titles that wait, and the tick the one on the screen is gone.
    titles: VecDeque<Title>,
    busy: u64,
}

struct BiomeTitles {
    config: Config,
    looks: HashMap<String, Look>,
    visitors: HashMap<i32, Visitor>,
    /// Whether the other plugins were asked about their biomes.
    asked: bool,
}

fn found_key(uuid: &str) -> String {
    format!("found/{uuid}")
}

fn off_key(uuid: &str) -> String {
    format!("off/{uuid}")
}

/// One line of `biometitles:biome`: `id|name|colour code|a line about it`.
fn read_look(line: &str) -> Option<(String, Look)> {
    let mut parts = line.splitn(4, '|').map(str::trim);
    let (id, name) = (parts.next()?, parts.next()?);
    let colour = parts.next().unwrap_or("").trim_start_matches('§').chars().next().filter(char::is_ascii_hexdigit);
    let about = parts.next().unwrap_or("").to_string();
    (id.contains(':') && !name.is_empty()).then(|| (id.to_string(), Look { name: name.to_string(), colour: colour.unwrap_or_else(|| names::colour(id)), about }))
}

/// What `biometitles:title` says: `player id|name|line below`.
fn read_title(payload: &str) -> Option<(Player, &str, &str)> {
    let mut parts = payload.splitn(3, '|');
    let player = server::get_player(parts.next()?.parse().ok()?)?;
    Some((player, parts.next()?, parts.next().unwrap_or("")))
}

fn draw(p: &Player, name: &str, line: &str, [fade_in, stay, fade_out]: [u32; 3]) {
    let send = |title: &str, below: &str| server::send_title(p.id, title, below, fade_in, stay, fade_out);
    // An empty text is a space: else the line of the title before stays.
    let below = if line.is_empty() { " " } else { line };
    if p.edition == Edition::Bedrock {
        return send(name, below);
    }
    // True for who has the pack, which holds the fonts.
    if server::can_show_pictures(p.id)
        && let Some(text) = java::text(name, line)
    {
        return send(" ", &text);
    }
    // The smaller of the game's own two.
    send(" ", name);
}

impl Visitor {
    fn load(p: &Player) -> Visitor {
        let found = storage::get(&found_key(&p.uuid)).unwrap_or_default();
        Visitor { walk: None, found: found.split(',').filter(|b| !b.is_empty()).map(str::to_string).collect(), off: storage::get(&off_key(&p.uuid)).is_some(), titles: VecDeque::new(), busy: 0 }
    }
}

impl BiomeTitles {
    /// A biome's name with its colour: the owner's, else its plugin's, else made from the id.
    fn biome(&self, id: &str) -> String {
        let look = self.looks.get(id);
        let colour = self.config.colour(id).or(look.map(|l| l.colour)).unwrap_or_else(|| names::colour(id));
        let name = self.config.name(id).map(str::to_string).or_else(|| look.map(|l| l.name.clone())).unwrap_or_else(|| names::name(id));
        format!("§{colour}{name}")
    }

    fn dimension(&self, id: &str) -> String {
        let (name, colour) = names::dimension(id);
        format!("§{}{}", self.config.colour(id).unwrap_or(colour), self.config.name(id).unwrap_or(&name))
    }

    fn show(&mut self, p: &Player, biome: &str, dimension: Option<&str>, new: bool, now: u64) {
        let (name, line) = names::screen(&self.biome(biome), dimension.map(|d| self.dimension(d)).as_deref(), new);
        let c = &self.config;
        let sound = if new && !c.new_sound.is_empty() {
            &c.new_sound
        } else if dimension.is_some() {
            &c.dimension_sound
        } else {
            &c.sound
        };
        let sound = (sound.clone(), if new { 0.6 } else { 1.0 });
        let chat = self.looks.get(biome).filter(|l| new && !l.about.is_empty()).map(|l| format!("{}§7: {}", self.biome(biome), l.about));
        self.queue(p, Title { name, line, sound: Some(sound), chat }, dimension.is_some(), now);
    }

    /// Shows a title when the one on the screen is gone, or at once and in its place.
    fn queue(&mut self, p: &Player, title: Title, at_once: bool, now: u64) {
        let v = self.visitors.entry(p.id).or_insert_with(|| Visitor::load(p));
        if at_once {
            v.titles.clear();
            v.busy = 0;
        }
        // Nobody wants to read about where they were half a minute ago.
        if v.titles.len() < 3 {
            v.titles.push_back(title);
        }
        self.next(p, now);
    }

    /// Shows the title that waits, if it is its turn.
    fn next(&mut self, p: &Player, now: u64) {
        let Some(v) = self.visitors.get_mut(&p.id).filter(|v| now >= v.busy) else { return };
        let Some(t) = v.titles.pop_front() else { return };
        let times = self.config.times();
        v.busy = now + times.iter().map(|t| *t as u64).sum::<u64>();
        draw(p, &t.name, &t.line, times);
        if let Some((sound, pitch)) = t.sound.filter(|s| !s.0.is_empty()) {
            server::play_sound(&sound, p.location, 1.0, pitch, Some(p.id));
        }
        if let Some(chat) = t.chat {
            p.send_message(&chat);
        }
    }

    fn look_at(&mut self, p: &Player, now: u64) {
        let at = p.location.block();
        // Nobody knows the biome of land that is still being made.
        if !server::is_loaded(at) {
            return;
        }
        let (biome, dimension, pace) = (server::biome(at), p.location.dimension.id(), self.config.pace());
        let v = self.visitors.entry(p.id).or_insert_with(|| Visitor::load(p));
        let walk = v.walk.get_or_insert_with(|| Walk::new(now, &dimension, &biome, pace));
        let Some(entered) = walk.step(now, &dimension, &biome, pace) else { return };
        let skipped = self.config.skips(&biome);
        let short = names::short(&biome);
        let new = !skipped && !v.found.iter().any(|b| b == short);
        if new {
            v.found.push(short.to_string());
            if let Err(e) = storage::set(&found_key(&p.uuid), v.found.join(",")) {
                warn!("cannot save what {} has found: {e}", p.name);
            }
        }
        let dimension = (entered == Entered::Dimension && self.config.dimensions).then_some(dimension.as_str());
        let quiet = match dimension {
            Some(_) => false,
            None => skipped || entered == Entered::Again || (self.config.only_new && !new),
        };
        if v.off || quiet {
            return;
        }
        walk.told(now);
        self.show(p, &biome, dimension, new, now);
    }

    fn command(&mut self, sender: &CommandSender, args: &[&str]) -> Result<(), String> {
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let player = || sender.player().ok_or("Only players can use this command".to_string());
        match args {
            ["on" | "off"] => {
                let p = player()?;
                let off = args[0] == "off";
                if off {
                    storage::set(&off_key(&p.uuid), 1)?;
                } else {
                    storage::delete(&off_key(&p.uuid));
                }
                self.visitors.entry(p.id).or_insert_with(|| Visitor::load(p)).off = off;
                server::reply(if off { "§7Biome titles disabled." } else { "§aBiome titles enabled." });
            }
            [] | ["found"] => {
                let p = player()?;
                let found = self.visitors.entry(p.id).or_insert_with(|| Visitor::load(p)).found.clone();
                let mut list: Vec<String> = found.iter().map(|b| self.biome(&names::full(b))).collect();
                list.sort_by(|a, b| a[3..].cmp(&b[3..]));
                if list.is_empty() {
                    server::reply("§7You haven't discovered any biomes yet.");
                } else {
                    server::reply(&format!("§7Discovered {} biome{}: {}", list.len(), if list.len() == 1 { "" } else { "s" }, list.join("§7, ")));
                }
            }
            ["show", biome] if admin => {
                let p = player()?;
                self.show(p, &names::full(biome), None, true, server::current_tick());
            }
            ["reload"] if admin => {
                self.config = Config::parse(&config::text()).map_err(|e| format!("config.toml: {e}"))?;
                server::reply("§aBiome Titles config reloaded.");
            }
            ["show" | "reload", ..] if !admin => return Err("You don't have permission to do that".into()),
            _ => return Err("Usage: /biometitles [found | on | off | show <biome> | reload]".into()),
        }
        Ok(())
    }
}

impl Plugin for BiomeTitles {
    fn content() -> Content {
        java::files(Content::new()).bedrock_file("ui/hud_screen.json", include_str!("../assets/hud_screen.json"))
    }

    fn enable() -> Result<Self, String> {
        flint_plugin::permission::declare(ADMIN, "Preview biome titles and reload config", 2)?;
        Command::new("biometitles")
            .description("View discovered biomes or toggle biome titles")
            .usage("/biometitles [found | on | off | show <biome> | reload]")
            .register()?;
        let config = Config::parse(&config::text()).unwrap_or_else(|e| {
            warn!("config.toml is not used: {e}");
            Config::default()
        });
        server::schedule(BEAT, BEAT);
        Ok(BiomeTitles { config, looks: HashMap::new(), visitors: HashMap::new(), asked: false })
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        if !self.asked {
            // Every plugin runs by now.
            self.asked = true;
            server::publish("biometitles:ready", "");
        }
        let now = server::current_tick();
        let online = server::online_players();
        let ids: HashSet<i32> = online.iter().map(|p| p.id).collect();
        self.visitors.retain(|id, _| ids.contains(id));
        for p in &online {
            self.look_at(p, now);
            self.next(p, now);
        }
        Outcome::Unhandled
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.visitors.remove(&player.id);
        Outcome::Unhandled
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        if topic == "biometitles:biome" {
            self.looks.extend(payload.lines().filter_map(read_look));
        }
        if let "biometitles:title" | "biometitles:title_now" = topic.as_str()
            && let Some((p, name, line)) = read_title(&payload)
        {
            let title = Title { name: name.into(), line: line.into(), sound: None, chat: None };
            self.queue(&p, title, topic.ends_with("now"), server::current_tick());
        }
        Outcome::Allow // Who answers `Unhandled` is not asked again.
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Err(e) = self.command(&sender, &args) {
            server::reply(&format!("§c{e}."));
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let [word] = &args[..] else { return Some(Vec::new()) };
        let admin = sender.player().is_none_or(|p| p.has_permission(ADMIN));
        let all = if admin { &["found", "on", "off", "show", "reload"][..] } else { &["found", "on", "off"] };
        Some(all.iter().filter(|w| w.starts_with(&word.to_lowercase())).map(|w| w.to_string()).collect())
    }
}

flint_plugin::export!(BiomeTitles);
impact::stated!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_plugin_can_say_what_its_biomes_are_called() {
        let (id, l) = read_look("emberdeep:ashfall|The Ashfall|§7|Grey dunes | and ash.").unwrap();
        assert_eq!((id.as_str(), l.name.as_str(), l.colour, l.about.as_str()), ("emberdeep:ashfall", "The Ashfall", '7', "Grey dunes | and ash."));
        assert_eq!(read_look("mypack:icy_ridge|Icy Ridge").unwrap().1.colour, 'a');
        assert!(read_look("ashfall|Ashfall").is_none());
        assert!(read_look("").is_none());
    }
}
