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

const TABS: [(Page, &str, &str); 4] = [(Page::Ours, "flint_panels:list", "New Crops"), (Page::Games, "flint_panels:tag", "Vanilla Crops"), (Page::Greenhouses, "homegrown:house", "Greenhouses"), (Page::Soil, "homegrown:soil", "Soil & Water")];

const GREENHOUSES: &str = "§lGreenhouses§r\n\n\
Inside a greenhouse, every crop grows year-round in any biome, protected from frost, hail, and drought.\n\n\
1. Build an enclosed room of any shape or size. Walls can be any solid block, but at least half of the ceiling must be glass open to the sky. Doors count as sealed, and snow melts off the glass automatically.\n\
2. Place a §bWeather Glass§r anywhere inside. It turns green when the room is sealed. If it stays grey, interact with it to see what's missing — particles will highlight any leaks.\n\
3. Chilies and coffee also need a heat source during cold weather: a campfire, lit furnace, lava, or magma block inside the room. When heated, the Weather Glass turns orange.\n\n\
Weather Glass recipe: 1 glass, 2 copper ingots, 1 redstone, and 3 planks.";

const SOIL: &str = "§lSoil Health§r\n\n\
Planting the same crop repeatedly in the same spot depletes the soil, slowing growth and reducing yields.\n\n\
- Rotate to a different crop for a harvest or two to restore the soil.\n\
- Leaving soil fallow also lets it recover by one stage every two days.\n\
- §bCompost§r immediately restores depleted soil and adds +1 yield for the next three harvests. Craft it from bone meal, dirt, and any two crops or withered plants.\n\n\
§lWater§r\n\n\
Dry farmland heavily slows custom crops, and rice won't grow on it at all. Water hydrates up to 4 blocks away as usual. A §bSprinkler§r placed next to or above water hydrates farmland up to 6 blocks in every direction.\n\n\
§lHarvesting§r\n\n\
Right-click a mature crop to harvest it. Tomatoes, strawberries, cucumbers, chilies, grapes, and coffee regrow automatically; other crops replant themselves using a dropped seed.";

impl Homegrown {
    /// A card for a crop: green where it grows.
    fn card(&self, crop: &'static Crop, place: &Place) -> Card {
        let v = self.verdict(crop, place);
        let item = if crop.is_own() { crop.fruit } else { icon(crop) };
        let picture = if crop.is_own() { format!("items/homegrown/{}", crop.fruit.trim_start_matches("homegrown:")) } else { picture(crop).into() };
        let card = Card::new("homegrown:soil", crop.name).item(item).picture(&picture).about(&format!("§7Season: §f{}", crop.grows_in()));
        let card = if crop.is_own() { card.about(&format!("§7Climate (no seasons): §f{}", crop.likes())) } else { card };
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
            lines.push(format!("Climate (no seasons): {}", crop.likes()));
        }
        let mut traits = Vec::new();
        for (is, says) in [
            (crop.again, "Regrows after harvesting."),
            (crop.paddy, "Requires wet farmland or mud."),
            (crop.heat, "Needs a heat source in the greenhouse during cold weather."),
            (crop.is_own() && crop.tender, "Killed by frost and hail outdoors."),
            (crop.is_own() && !crop.tender, "Frost-resistant."),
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
        lines.push("§lThis Plant§r".into());
        lines.push(format!("{biome}, {}{}", time_and_land(place.season, place.climate), if place.house.is_some() { ", inside a greenhouse" } else { "" }));
        let block = server::get_block(plant);
        if crops::is_ripe(crop, &block) {
            lines.push("§2Mature — ready to harvest.§r".into());
        } else {
            lines.push(self.word(crop, self.verdict(crop, &place)));
        }
        if crop.field {
            lines.push(format!("Soil moisture: {}.", if place.wet { "wet" } else { "dry" }));
            if self.cfg.tired_soil {
                let soil = self.ground.at(plant.offset(0, -1, 0), server::game_time());
                let fed = soil.map_or(0, |s| s.fed);
                lines.push(match place.wear {
                    _ if fed > 0 => format!("Composted ({fed}/{FED} bonus harvests remaining)."),
                    0 => "Soil health: fresh.".into(),
                    1..=2 => format!("Soil health: slightly worn from {}.", crop.name.to_lowercase()),
                    _ => format!("Soil depleted from {}. Rotate crops or apply compost.", crop.name.to_lowercase()),
                });
            }
        }
        lines.join("\n")
    }

    fn word(&self, crop: &Crop, v: Verdict) -> String {
        match v {
            Verdict::Grows(s) if s >= 0.95 => "§2Grows well here.§r".into(),
            Verdict::Grows(s) if s >= 0.5 => "§2Grows here.§r".into(),
            Verdict::Grows(_) => "§6Grows slowly here.§r".into(),
            Verdict::Rests(why) | Verdict::Suffers(why) => format!("§6{}§r", crops::say(crop, why)),
        }
    }

    fn about_house(&self, glass: BlockPos) -> String {
        let Some(House { room: Some(found), .. }) = self.houses.get(&glass) else { return "§lWeather Glass§r\n\nArea is still loading. Try again in a moment.".into() };
        // (The page is light on Java and dark on Bedrock: no pale colours.)
        let mut lines = vec!["§lWeather Glass§r".to_string(), String::new(), tell(found).replace("§a", "§2").replace("§e", "§6") + "§r"];
        match found {
            Found::Good { cells, warm, glass } => {
                lines.push(String::new());
                lines.push(format!("Volume: {} air blocks", cells.len()));
                lines.push(format!("Ceiling: {:.0}% glass", glass * 100.0));
                lines.push(format!("Heat source: {}", if *warm { "present" } else { "none" }));
            }
            Found::Leaks(_) => lines.push("\nFollow the particles to find the leak.".into()),
            Found::TooLarge => lines.push(format!("\nMaximum greenhouse volume is {} air blocks.", self.cfg.greenhouse_size)),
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
            Page::Ours => ("Almanac", cards(self, &CROPS[..OWN])),
            Page::Games => ("Almanac", cards(self, &CROPS[OWN..])),
            Page::Greenhouses => ("Greenhouses", Body::Text(GREENHOUSES.into())),
            Page::Soil => ("Soil & Water", Body::Text(SOIL.into())),
            Page::Crop(n, plant) => ("Almanac", Body::Text(self.about_crop(&CROPS[n], plant, p))),
            Page::House(glass) => ("Greenhouse", Body::Text(self.about_house(glass))),
        };
        let mut panel = Panel::new(title, body);
        panel.right = season.map_or(String::new(), |s| capital(s.name()));
        match page {
            Page::Crop(n, _) => panel.foot = vec![Some(Card::new("flint_panels:left", "Back").about(if n < OWN { "New Crops" } else { "Vanilla Crops" }))],
            Page::House(_) => panel.foot = vec![Some(Card::new("homegrown:house", "Guide").about("How to build a greenhouse"))],
            _ => {
                panel.tabs = TABS.iter().map(|t| Card::new(t.1, t.2).tone(if t.0 == page { Tone::Gold } else { Tone::Grey })).collect();
                if let Some(s) = season {
                    let icon = ["homegrown:spring", "homegrown:summer", "homegrown:autumn", "homegrown:winter"][s as usize];
                    panel.note = format!("Current season: {}", capital(s.name()));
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
