//! The plugin itself: it hands its world files to the server, and has one command that
//! tells players where they are.

use crate::climate;
use crate::config::{self, Choice};
use crate::made::{self, BIOMES};
use flint_plugin::prelude::*;

pub struct Wildlands {
    choice: Choice,
}

/// `volcanic_peaks` as people write it.
pub fn title(id: &str) -> String {
    let words = id.split(':').next_back().unwrap_or(id).split('_').map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
    });
    words.collect::<Vec<_>>().join(" ")
}

impl Wildlands {
    fn list(&self) -> String {
        let on = BIOMES.len() - self.choice.off.len();
        let names: Vec<String> = BIOMES.iter().map(|b| format!("{}{}", if self.choice.off.contains(b.id) { "§8§m" } else { "§a" }, b.id)).collect();
        format!("§e{on} of {} biomes enabled:§r {}", BIOMES.len(), names.join("§r§7, "))
    }

    fn here(sender: &CommandSender) -> String {
        let Some(p) = sender.player() else { return "§cOnly players can check their current biome. Try /wildlands list.".into() };
        let biome = server::biome(p.block_pos());
        let whose = if biome.starts_with("wildlands:") { "a Wildlands biome" } else { "not a Wildlands biome" };
        format!("§eYou are in §a{}§e ({whose}).", title(&biome))
    }
}

impl Plugin for Wildlands {
    fn content() -> Content {
        let (choice, _) = config::parse(&flint_plugin::config_text(config::DEFAULT));
        let c = made::files().fold(Content::new(), |c, f| if f.merge { c.merge_world_file(f.path, f.contents) } else { c.world_file(f.path, f.contents) });
        let c = feats::content(c, "wildlands", "minecraft:block/moss_block", &crate::advancements::all(&choice));
        // The list of biomes is this plugin's to write, so the sea biomes of Fathoms go in here.
        let fathoms = choice.fathoms && server::plugins().iter().any(|p| p.id == seas::PLUGIN);
        c.merge_world_file("minecraft/dimension/overworld.json", climate::dimension(&|b| choice.stand_in(b), fathoms))
    }

    fn enable() -> Result<Self, String> {
        let (choice, problems) = config::parse(&flint_plugin::config_text(config::DEFAULT));
        for p in problems {
            flint_plugin::warn!("config.toml, {p}");
        }
        permission::declare("wildlands.use", "Check your current biome with /wildlands", 0)?;
        Command::new("wildlands").description("Show your current biome or list Wildlands biomes").usage("/wildlands [list]").permission("wildlands.use").register()?;
        flint_plugin::info!("{} biomes", BIOMES.len() - choice.off.len());
        Ok(Wildlands { choice })
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            [] => server::reply(&Self::here(&sender)),
            ["list"] => server::reply(&self.list()),
            _ => return Outcome::Cancel,
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        Some(if args.len() == 1 && "list".starts_with(&args[0].to_lowercase()) { vec!["list".into()] } else { Vec::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::title;

    #[test]
    fn names_read_well() {
        assert_eq!(title("wildlands:volcanic_peaks"), "Volcanic Peaks");
        assert_eq!(title("minecraft:plains"), "Plains");
    }
}
