//! What the plugin adds to the game: the pieces, their models and their recipes.

use crate::pieces::{COLOURS, Kind, WOODS};
use flint_plugin::prelude::*;

/// How many stacks a display shelf shows.
pub const ON_SHELF: u8 = 4;
/// A lit lamp is as bright as a torch.
const LIGHT: u8 = 14;
/// Java's game has room for 168 ways that blocks with a model can look, all plugins together. Flint gives it to the
/// blocks with the fewest looks first and shows the rest with entities. A house has a few dozen pieces of furniture,
/// a factory thousands of Create's cogwheels: so each piece has at least as many looks as the largest of those that
/// fit beside all our other plugins, and leaves the room to them. (`/plugins room` tells who is past it.)
const LOOKS: usize = 24;
pub const SOFAS: &str = "#joinery:sofas";

macro_rules! shape {
    ($name:literal) => {
        include_str!(concat!("../assets/", $name, ".json"))
    };
}

const PAPER: &[u8] = include_bytes!("../assets/paper.png");
const PAPER_LIT: &[u8] = include_bytes!("../assets/paper_lit.png");
const BRASS: &[u8] = include_bytes!("../assets/brass.png");

const TABLES: [(&str, &str); 6] = [
    ("4", shape!("table_4")),
    ("2", shape!("table_2")),
    ("2_side", shape!("table_2_side")),
    ("1", shape!("table_1")),
    ("1_side", shape!("table_1_side")),
    ("0", shape!("table_0")),
];
const ARMS: [(&str, &str); 4] = [("both", shape!("sofa_both")), ("east", shape!("sofa_east")), ("west", shape!("sofa_west")), ("none", shape!("sofa_none"))];

fn leaves_room(block: CustomBlock, looks: usize) -> CustomBlock {
    block.property("spare", (0..LOOKS.div_ceil(looks)).map(|n| BlockValue::new(&n.to_string())))
}

fn game(picture: &str) -> Vec<u8> {
    format!("minecraft:block/{picture}").into_bytes()
}

fn of_wood(c: Content, (wood, shown, trunk): (&str, &str, &str)) -> Content {
    let (planks, log) = (game(&format!("{wood}_planks")), game(trunk));
    let model = |name: &str, shape: &str| CustomModel::new(name, shape).texture("planks", &planks).texture("log", &log);
    let block = |kind: Kind, called: &str, hardness: f32| {
        CustomBlock::new(&format!("{wood}_{}", kind.name()), &format!("{shown} {called}"), &planks).material(BlockMaterial::Wood).hardness(hardness)
    };
    let recipe = |kind: Kind, rows: &[&str], makes: u8| {
        let name = format!("{wood}_{}", kind.name());
        CustomRecipe::shaped(&name, rows).makes(&format!("joinery:{name}"), makes)
    };
    let (p, slab, stick) = (format!("minecraft:{wood}_planks"), format!("minecraft:{wood}_slab"), "minecraft:stick");
    let named = |shape: &str| format!("{wood}_{shape}");

    let table = block(Kind::Table, "Table", 2.0).turns(BlockTurn::Horizontal).holds(BlockHolds::new(1));
    let mut c = c
        .model(model(&named("chair"), shape!("chair")))
        .model(model(&named("stool"), shape!("stool")))
        .model(model(&named("shelf"), shape!("shelf")))
        // (Short: on Bedrock its name and the block's are in one path, and consoles take 80 letters.)
        .model(model(&named("c"), shape!("cabinet")).texture("brass", BRASS))
        .block(leaves_room(block(Kind::Chair, "Chair", 1.0).model(&named("chair")).turns(BlockTurn::Horizontal).seat(0.5, 0.625, 0.45), 4))
        .block(leaves_room(block(Kind::Stool, "Stool", 1.0).model(&named("stool")).turns(BlockTurn::Horizontal).seat(0.5, 0.625, 0.5), 4))
        .block(table.property("legs", TABLES.iter().map(|(legs, _)| BlockValue::new(legs).model(&format!("{wood}_table_{legs}")))))
        .block(leaves_room(block(Kind::Shelf, "Display Shelf", 1.5).model(&named("shelf")).turns(BlockTurn::Horizontal).holds(BlockHolds::new(ON_SHELF)), 4))
        .block(leaves_room(block(Kind::Cabinet, "Cabinet", 2.5).model(&named("c")).turns(BlockTurn::Horizontal).takes(&[(0, 1, 0)]).holds(BlockHolds::chest(6)), 4));
    for (legs, shape) in TABLES {
        c = c.model(model(&format!("{wood}_table_{legs}"), shape));
    }
    c.recipe(recipe(Kind::Chair, &["P  ", "PPP", "S S"], 2).key('P', &p).key('S', stick))
        .recipe(recipe(Kind::Stool, &["PPP", "S S"], 2).key('P', &p).key('S', stick))
        .recipe(recipe(Kind::Table, &["PPP", "S S", "S S"], 2).key('P', &p).key('S', stick))
        .recipe(recipe(Kind::Shelf, &["LLL", "S S", "LLL"], 2).key('L', &slab).key('S', stick))
        .recipe(recipe(Kind::Cabinet, &["PNP", "PCP", "PCP"], 1).key('P', &p).key('N', "minecraft:iron_nugget").key('C', "minecraft:chest"))
}

fn sofa(c: Content, (colour, shown): (&str, &str)) -> Content {
    let wool = game(&format!("{colour}_wool"));
    let name = format!("{colour}_sofa");
    let id = format!("joinery:{name}");
    let block = CustomBlock::new(&name, &format!("{shown} Sofa"), &wool)
        .material(BlockMaterial::Wool)
        .hardness(1.0)
        .turns(BlockTurn::Horizontal)
        .seat(0.5, 0.6, 0.38)
        .property("arms", ARMS.iter().map(|(arms, _)| BlockValue::new(arms).model(&format!("{name}_{arms}"))));
    let c = ARMS.iter().fold(c.block(leaves_room(block, 4 * ARMS.len())), |c, (arms, shape)| {
        c.model(CustomModel::new(&format!("{name}_{arms}"), shape).texture("wool", &wool).texture("wood", &game("dark_oak_planks")))
    });
    c.recipe(CustomRecipe::shaped(&name, &["W W", "WWW", "P P"]).key('W', &format!("minecraft:{colour}_wool")).key('P', "#minecraft:planks").makes(&id, 2))
        .recipe(CustomRecipe::shapeless(&format!("dye_{name}"), &[SOFAS, &format!("minecraft:{colour}_dye")]).makes(&id, 1))
}

fn lamp(c: Content, kind: Kind, shown: &str, off: &str, lit: &str) -> Content {
    let name = kind.name();
    let model = |name: &str, shape: &str| CustomModel::new(name, shape).texture("brass", BRASS).texture("paper", PAPER).texture("lit", PAPER_LIT);
    let on = format!("{name}_lit");
    let block = CustomBlock::new(name, shown, PAPER)
        .material(BlockMaterial::Metal)
        .hardness(0.6)
        .model(&on)
        .property("lit", [BlockValue::new("true").model(&on).light(LIGHT), BlockValue::new("false").model(name).light(0)]);
    let block = match kind {
        Kind::FloorLamp => leaves_room(block.takes(&[(0, 1, 0)]), 2),
        // (No `panel`: Java does not draw the wall behind one, and a lamp is smaller than that. `plugin` hangs it up.)
        Kind::WallLamp => leaves_room(block.turns(BlockTurn::Horizontal), 8),
        _ => leaves_room(block, 2),
    };
    c.model(model(name, off)).model(model(&on, lit)).block(block)
}

pub fn content() -> Content {
    let mut c = WOODS.into_iter().fold(Content::new(), of_wood);
    c = COLOURS.into_iter().fold(c, sofa);
    c = lamp(c, Kind::TableLamp, "Table Lamp", shape!("table_lamp"), shape!("table_lamp_lit"));
    c = lamp(c, Kind::FloorLamp, "Floor Lamp", shape!("floor_lamp"), shape!("floor_lamp_lit"));
    c = lamp(c, Kind::HangingLamp, "Hanging Lamp", shape!("hanging_lamp"), shape!("hanging_lamp_lit"));
    c = lamp(c, Kind::WallLamp, "Wall Lamp", shape!("wall_lamp"), shape!("wall_lamp_lit"));
    let recipe = |kind: Kind, rows: &[&str]| {
        CustomRecipe::shaped(kind.name(), rows).key('P', "minecraft:paper").key('T', "minecraft:torch").key('C', "minecraft:copper_ingot").makes(&format!("joinery:{}", kind.name()), 1)
    };
    let sofas: Vec<String> = COLOURS.iter().map(|(c, _)| format!("joinery:{c}_sofa")).collect();
    c = c
        .recipe(recipe(Kind::TableLamp, &[" P ", "PTP", " C "]))
        .recipe(recipe(Kind::FloorLamp, &["PTP", " C ", " C "]))
        .recipe(recipe(Kind::HangingLamp, &[" C ", "PTP", " P "]))
        .recipe(recipe(Kind::WallLamp, &[" P ", "CTP"]))
        .tag(TagKind::Item, "joinery:sofas", &sofas.iter().map(String::as_str).collect::<Vec<_>>());
    feats::content(c, crate::ID, "minecraft:block/spruce_planks", &crate::advancements::feats())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn content_has_what_it_names() {
        let c = content();
        let blocks: HashSet<&str> = c.blocks.iter().map(|b| b.name.as_str()).collect();
        let models: HashSet<&str> = c.models.iter().map(|m| m.name.as_str()).collect();
        assert_eq!((blocks.len(), models.len()), (c.blocks.len(), c.models.len()), "a name is used twice");
        // A server holds 512 models, all plugins together: think twice before this grows.
        assert_eq!((blocks.len(), models.len()), (80, 192));
        for b in &c.blocks {
            assert!(b.model.as_ref().is_none_or(|m| models.contains(m.as_str())), "{}", b.name);
            assert!(b.properties.iter().filter(|p| p.name != "spare").flat_map(|p| &p.values).all(|v| v.model.as_ref().is_some_and(|m| models.contains(m.as_str()))), "{}", b.name);
            assert!(Kind::of(&format!("joinery:{}", b.name)).is_some(), "{}", b.name);
            assert!(c.recipes.iter().any(|r| r.output == format!("joinery:{}", b.name)), "{} can't be made", b.name);
        }
    }
}
