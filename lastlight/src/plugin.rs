use flint_plugin::prelude::*;
pub struct Lastlight;
impl Plugin for Lastlight {
    fn content() -> Content {
        let mut c = Content::new();
        for b in crate::blocks::blocks() { c = c.block(b); }
        for (path, bytes) in crate::files::FILES {
            c = if path.starts_with("minecraft/dimension/") { c.merge_world_file(path, *bytes) } else { c.world_file(path, *bytes) };
        }
        c
    }
    fn enable() -> Result<Lastlight, String> { Ok(Lastlight) }
}
