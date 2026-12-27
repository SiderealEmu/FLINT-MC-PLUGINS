//! The almanac: every crop with whether it grows where the player stands, and what to know of
//! soil and greenhouses.

use crate::climate;
use crate::crops::{self, CROPS, Crop, OWN, Place, Verdict};
use crate::plugin::{Found, Homegrown, House, tell, time_and_land};
use crate::soil::FED;
use flint_plugin::prelude::*;
use panels::{Body, Card, Panel, Press, Tone};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Ours,
    Games,
    Greenhouses,
    Soil,
    /// A crop by its number, and the plant that was asked about.
    Crop(usize, Option<BlockPos>),
    /// A greenhouse by its weather glass.
    House(BlockPos),
}

const TABS: [(Page, &str, &str); 4] = [(Page::Ours, "flint_panels:list", "New crops"), (Page::Games, "flint_panels:tag", "The game's crops"), (Page::Greenhouses, "homegrown:house", "Greenhouses"), (Page::Soil, "homegrown:soil", "Soil and water")];

const GREENHOUSES: &str = "§lA room of glass§r\n\n\
In a greenhouse every crop grows all year, in every land. Frost, hail and drought stay outside.\n\n\
1. Build a room of any size and shape. Walls may be of anything, but at least half of the ceiling must be glass, with the sky above it. Doors count as closed. Snow on the glass melts by itself.\n\
2. Put a §bWeather Glass§r anywhere inside. Green means closed. If it stays grey, click it: it says what is missing, and sparks show where the air gets out.\n\
3. Chilies and coffee also want a fire while it is cold outside: a campfire, a burning furnace, lava or a magma block in the room. The weather glass turns orange then.\n\n\
Weather Glass: glass, two copper ingots, redstone and three planks.";

const SOIL: &str = "§lThe ground remembers§r\n\n\
The same crop in the same place again and again tires the soil. It grows more slowly there, and gives less.\n\n\
- Plant something else for a harvest or two, and the soil comes back.\n\
- Left alone it comes back too, a step every two days.\n\
- §bCompost§r makes it as new at once, and gives one fruit more for three harvests. Make it from bone meal, dirt and two vegetables or withered plants.\n\n\
§lWater§r\n\n\
Dry ground slows the new crops down a lot, and rice does not grow on it at all. Water within four blocks does, as always. A §bSprinkler§r with water beside or below it reaches six blocks to each side.\n\n\
§lPicking§r\n\n\
Click a ripe plant to harvest it. Tomatoes, strawberries, cucumbers, chilies, grapes and coffee bear again. The others are planted again with one of their seeds.";

impl Homegrown {
    /// A card for a crop: green where it grows.
    fn card(&self, crop: &'static Crop, place: &Place) -> Card {
        let v = self.verdict(crop, place);
        let item = if crop.is_own() { crop.fruit } else { icon(crop) };
        let picture = if crop.is_own() { format!("items/homegrown/{}", crop.fruit.trim_start_matches("homegrown:")) } else { picture(crop).into() };
        let card = Card::new("homegrown:soil", crop.name).item(item).picture(&picture).about(&format!("§7Season: §f{}", crop.grows_in()));
        let card = if crop.is_own() { card.about(&format!("§7Without seasons: §f{}", crop.likes())) } else { card };
        match v.why() {
            None => card.tone(Tone::Green).about("§aGrows here now"),
            Some(why) => card.tone(Tone::Dark).about(&format!("§e{}", crops::say(crop, why))),
        }
    }

    fn about_crop(&mut self, crop: &'static Crop, plant: Option<BlockPos>, p: &Player) -> String {
        let at = plant.unwrap_or(p.location.block());
        let place = self.place(at, crop);
        let mut lines = vec![format!("§l{}§r", crop.name), String::new(), format!("Season: {}", crop.grows_in())];
        if crop.is_own() {
            lines.push(format!("Land without seasons: {}", crop.likes()));
        }
        let mut traits = Vec::new();
        for (is, says) in [
            (crop.again, "Bears again after a harvest."),
            (crop.paddy, "Needs wet ground, and grows on mud too."),
            (crop.heat, "Wants a fire in the greenhouse while it is cold outside."),
            (crop.is_own() && crop.tender, "Frost and hail kill it under the open sky."),
            (crop.is_own() && !crop.tender, "Frost does it no harm."),
        ] {
            if is {
                traits.push(says);
            }
        }
        if !traits.is_empty() {
            lines.push(traits.join(" "));
        }
        lines.push(String::new());
        let biome = climate::title(&server::biome(at));
        let Some(plant) = plant else {
            let mut there = place.clone();
            (there.wet, there.wear, there.open) = (true, 0, true);
            lines.push(format!("Here ({biome}, {}): {}", time_and_land(place.season, place.climate), self.word(crop, self.verdict(crop, &there))));
            return lines.join("\n");
        };
        lines.push("§lThis plant§r".into());
        lines.push(format!("{biome}, {}{}", time_and_land(place.season, place.climate), if place.house.is_some() { ", in a greenhouse" } else { "" }));
        let block = server::get_block(plant);
        if crops::is_ripe(crop, &block) {
            lines.push("§2Ripe: it can be harvested.§r".into());
        } else {
            lines.push(self.word(crop, self.verdict(crop, &place)));
        }
        if crop.field {
            lines.push(format!("The ground is {}.", if place.wet { "wet" } else { "dry" }));
            if self.cfg.tired_soil {
                let soil = self.ground.at(plant.offset(0, -1, 0), server::game_time());
                let fed = soil.map_or(0, |s| s.fed);
                lines.push(match place.wear {
                    _ if fed > 0 => format!("There is compost in the soil for {fed} of {FED} harvests."),
                    0 => "The soil is fresh.".into(),
                    1..=2 => format!("The soil has had {} before.", crop.name.to_lowercase()),
                    _ => format!("The soil is tired of {}. Plant something else, or work in compost.", crop.name.to_lowercase()),
                });
            }
        }
        lines.join("\n")
    }

    fn word(&self, crop: &Crop, v: Verdict) -> String {
        match v {
            Verdict::Grows(s) if s >= 0.95 => "§2It grows well.§r".into(),
            Verdict::Grows(s) if s >= 0.5 => "§2It grows.§r".into(),
            Verdict::Grows(_) => "§6It grows slowly.§r".into(),
            Verdict::Rests(why) | Verdict::Suffers(why) => format!("§6{}§r", crops::say(crop, why)),
        }
    }

    fn about_house(&self, glass: BlockPos) -> String {
        let Some(House { room: Some(found), .. }) = self.houses.get(&glass) else { return "§lWeather Glass§r\n\nThe land around it is not all there yet. Try again in a moment.".into() };
        // (The page is light on Java and dark on Bedrock: no pale colours.)
        let mut lines = vec!["§lWeather Glass§r".to_string(), String::new(), tell(found).replace("§a", "§2").replace("§e", "§6") + "§r"];
        match found {
            Found::Good { cells, warm, glass } => {
                lines.push(String::new());
                lines.push(format!("Room: {} blocks of air", cells.len()));
                lines.push(format!("Ceiling: {:.0}% glass", glass * 100.0));
                lines.push(format!("Fire: {}", if *warm { "yes" } else { "none" }));
            }
            Found::Leaks(_) => lines.push("\nLook for the sparks: the air gets out there.".into()),
            Found::TooLarge => lines.push(format!("\nA greenhouse has at most {} blocks of air.", self.cfg.greenhouse_size)),
            Found::Dark(_) | Found::NoSky => {}
        }
        lines.join("\n")
    }

    pub fn show(&mut self, p: &Player, page: Page) {
        let at = p.location.block();
        let biome = server::biome(at);
        let season = self.sky.season_in(&biome).filter(|_| self.cfg.seasons);
        let cards = |me: &mut Self, list: &'static [Crop]| {
            // What counts is the land, not the spot they stand on, and that is the same for all of them.
            let place = Place { wet: true, wear: 0, open: true, ..me.place(at, &list[0]) };
            Body::Cards(list.iter().map(|c| Some(me.card(c, &place))).collect())
        };
        let (title, body) = match page {
            Page::Ours => ("ALMANAC", cards(self, &CROPS[..OWN])),
            Page::Games => ("ALMANAC", cards(self, &CROPS[OWN..])),
            Page::Greenhouses => ("GREENHOUSES", Body::Text(GREENHOUSES.into())),
            Page::Soil => ("SOIL AND WATER", Body::Text(SOIL.into())),
            Page::Crop(n, plant) => ("ALMANAC", Body::Text(self.about_crop(&CROPS[n], plant, p))),
            Page::House(glass) => ("GREENHOUSE", Body::Text(self.about_house(glass))),
        };
        let mut panel = Panel::new(title, body);
        panel.right = season.map_or(String::new(), |s| capital(s.name()));
        match page {
            Page::Crop(n, _) => panel.foot = vec![Some(Card::new("flint_panels:left", "Back").about(if n < OWN { "New crops" } else { "The game's crops" }))],
            Page::House(_) => panel.foot = vec![Some(Card::new("homegrown:house", "How to").about("How a greenhouse is built"))],
            _ => {
                panel.tabs = TABS.iter().map(|t| Card::new(t.1, t.2).tone(if t.0 == page { Tone::Gold } else { Tone::Grey })).collect();
                if let Some(s) = season {
                    let icon = ["homegrown:spring", "homegrown:summer", "homegrown:autumn", "homegrown:winter"][s as usize];
                    panel.note = format!("It is {}", s.name());
                    panel.foot = vec![Some(Card::new(icon, &capital(s.name())).tone(Tone::Blue).about(&climate::title(&biome)))];
                }
            }
        }
        match self.panels.show(p, panel) {
            Ok(()) => _ = self.open.insert(p.id, page),
            Err(e) => flint_plugin::warn!("the almanac can't be shown: {e}"),
        }
    }

    pub fn pressed(&mut self, p: &Player, press: Press) {
        let Some(page) = self.open.remove(&p.id) else { return };
        let next = match (press, page) {
            (Press::Closed, _) => return self.panels.close(p),
            (Press::Tab(n), _) => TABS.get(n).map_or(page, |t| t.0),
            (Press::Card(n), Page::Ours) if n < OWN => Page::Crop(n, None),
            (Press::Card(n), Page::Games) if n + OWN < CROPS.len() => Page::Crop(n + OWN, None),
            (Press::Foot(0), Page::Crop(n, _)) => if n < OWN { Page::Ours } else { Page::Games },
            (Press::Foot(0), Page::House(_)) => Page::Greenhouses,
            _ => page,
        };
        self.show(p, next);
    }
}

fn capital(word: &str) -> String {
    let mut c = word.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// An item to stand for one of the game's crops.
fn icon(crop: &Crop) -> &'static str {
    crop.fruit
}

/// The same as a picture of the Bedrock game.
fn picture(crop: &Crop) -> &'static str {
    match crop.fruit {
        "minecraft:wheat" => "items/wheat",
        "minecraft:carrot" => "items/carrot",
        "minecraft:potato" => "items/potato",
        "minecraft:beetroot" => "items/beetroot",
        "minecraft:melon_slice" => "items/melon",
        "minecraft:pumpkin" => "blocks/pumpkin_face_off",
        "minecraft:sweet_berries" => "items/sweet_berries",
        "minecraft:cocoa_beans" => "items/dye_powder_brown",
        "minecraft:torchflower" => "blocks/torchflower",
        _ => "items/pitcher_pod",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pages_are_short_enough() {
        assert!(super::GREENHOUSES.len() < 4000 && super::SOIL.len() < 4000);
    }
}
