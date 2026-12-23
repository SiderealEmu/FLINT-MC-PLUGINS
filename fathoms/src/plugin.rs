use flint_plugin::prelude::*;
use crate::{files, waters};
pub struct Fathoms;
impl Plugin for Fathoms {
    fn info(info: PluginInfo) -> PluginInfo { info.named("Fathoms").can_use("wildlands", "*") }
    fn content() -> Content {
        let mut c = Content::new();
        for (path, bytes) in files::FILES {
            c = c.world_file(path, *bytes);
        }
        let wildlands = server::plugins().iter().any(|p| p.id == "wildlands");
        for (path, text) in waters::ground(wildlands) {
            c = if path.starts_with("minecraft/") { c.merge_world_file(&path, text) } else { c.world_file(&path, text) };
        }
        if !wildlands { c = c.merge_world_file("minecraft/dimension/overworld.json", waters::dimension()); }
        c
    }
    fn enable() -> Result<Self, String> { Ok(Fathoms) }
}
