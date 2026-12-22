//! The crafting blueprint (`BlueprintEntity`, `BlueprintItem`): hung on a wall like an item
//! frame, it holds a crafting recipe (a 3x3 grid of items). Used, it crafts the recipe from
//! the player's own inventory; sneaking, it opens the grid to write the recipe.

use flint_plugin::prelude::*;

use crate::plugin::Create;

pub const ITEM: &str = "create:crafting_blueprint";
const TAG: &str = "create_blueprint";

fn say(player: &Player, s: &str) {
    server::send_action_bar(player.id, &format!("§6Crafting Blueprint§7: {s}"));
}

/// The blueprint used on a block's side: it hangs there.
pub fn hang(player: &Player, on: BlockPos, face: Direction) -> bool {
    let (dx, dy, dz, facing) = match face {
        Direction::Down => (0, -1, 0, 0),
        Direction::Up => (0, 1, 0, 1),
        Direction::North => (0, 0, -1, 2),
        Direction::South => (0, 0, 1, 3),
        Direction::West => (-1, 0, 0, 4),
        Direction::East => (1, 0, 0, 5),
    };
    let at = BlockPos::in_dimension(on.dimension, on.x + dx, on.y + dy, on.z + dz);
    if !crate::world::is_air(&server::get_block(at)) {
        return false;
    }
    let data = format!("{{Facing:{facing}b,Fixed:1b,Invulnerable:1b,Tags:[\"{TAG}\"],Item:{{id:\"minecraft:paper\",count:1,components:{{\"minecraft:custom_data\":{{{TAG}:\"\"}}}}}}}}");
    if server::spawn_entity("minecraft:item_frame", at.center(), Some(&data)).is_err() {
        return false;
    }
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, ITEM, 1);
    }
    true
}

pub fn is_blueprint(e: &Entity) -> bool {
    e.kind == "minecraft:item_frame" && server::entity_data(e.id).is_some_and(|d| d.contains(TAG))
}

/// The nine cells of a blueprint's recipe.
fn cells(id: i32) -> Vec<Option<String>> {
    let data = server::entity_data(id).unwrap_or_default();
    let body = data.split(&format!("{TAG}:")).nth(1).unwrap_or("");
    let body = body.trim_start_matches([' ', '"']);
    let body: String = body.chars().take_while(|c| *c != '"').collect();
    let mut out: Vec<Option<String>> = body.split(',').map(|s| (!s.trim().is_empty()).then(|| s.trim().to_string())).collect();
    out.resize(9, None);
    out.truncate(9);
    out
}

/// The recipe a 3x3 grid makes, trimmed to the cells in use as a crafting table does.
fn recipe(grid: &[Option<String>]) -> Option<(&'static str, u8)> {
    let used: Vec<(usize, usize)> = (0..9).filter(|i| grid[*i].is_some()).map(|i| (i % 3, i / 3)).collect();
    let (x0, x1) = (used.iter().map(|p| p.0).min()?, used.iter().map(|p| p.0).max()?);
    let (y0, y1) = (used.iter().map(|p| p.1).min()?, used.iter().map(|p| p.1).max()?);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let cells: Vec<Option<String>> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| grid[(y + y0) * 3 + x + x0].clone()).collect();
    crate::crafter::find(w, h, &cells)
}

fn full_id(s: &str) -> String {
    if s.contains(':') { s.to_string() } else { format!("minecraft:{s}") }
}

/// Writes a blueprint's recipe, and shows what it makes.
pub fn set(id: i32, items: &[String]) -> Option<(String, u8)> {
    let mut grid: Vec<Option<String>> = items.iter().map(|s| (!s.trim().is_empty() && s.trim() != "-").then(|| full_id(s.trim()))).collect();
    grid.resize(9, None);
    grid.truncate(9);
    let made = recipe(&grid).map(|(r, n)| (r.to_string(), n));
    let shown = made.as_ref().map(|m| m.0.clone()).filter(|r| r.starts_with("minecraft:")).unwrap_or_else(|| "minecraft:paper".into());
    let line: Vec<String> = grid.iter().map(|c| c.clone().unwrap_or_default()).collect();
    let _ = server::merge_entity_data(id, &format!("{{Item:{{id:\"{shown}\",count:1,components:{{\"minecraft:custom_data\":{{{TAG}:\"{}\"}}}}}}}}", line.join(",")));
    made
}

/// Sneaking: the recipe grid to write.
pub fn open(c: &mut Create, player: &Player, id: i32) {
    let now = cells(id);
    let mut f = Form::input("Crafting Blueprint");
    for (i, cell) in now.iter().enumerate() {
        f = f.text(&format!("Row {} slot {}", i / 3 + 1, i % 3 + 1), "minecraft:stick", cell.as_deref().unwrap_or(""));
    }
    if let Ok(fid) = server::show_form(player.id, &f.submit("Done")) {
        c.blueprint_forms.insert(fid, id);
    }
}

pub fn form(player: &Player, id: i32, values: Vec<FormValue>) {
    let items: Vec<String> = values.into_iter().map(|v| if let FormValue::Text(t) = v { t } else { String::new() }).collect();
    match set(id, &items) {
        Some((r, n)) => say(player, &format!("§amakes {n} {r}")),
        None => say(player, "§cthat is no recipe"),
    }
}

/// Used: crafts the recipe once from the player's inventory (`BlueprintEntity.interact`).
pub fn craft(player: &Player, id: i32) {
    let grid = cells(id);
    let Some((result, n)) = recipe(&grid) else {
        say(player, "§cno recipe written (sneak to write one)");
        return;
    };
    let mut need: Vec<(String, u32)> = Vec::new();
    for c in grid.iter().flatten() {
        match need.iter_mut().find(|(i, _)| i == c) {
            Some(e) => e.1 += 1,
            None => need.push((c.clone(), 1)),
        }
    }
    let inv = server::inventory(player.id);
    let has = |id: &str| inv.iter().flatten().filter(|s| crate::assembly::id_of(s) == id).map(|s| s.count as u32).sum::<u32>();
    if player.game_mode != GameMode::Creative {
        if let Some((m, _)) = need.iter().find(|(i, k)| has(i) < *k) {
            say(player, &format!("§cmissing {m}"));
            return;
        }
        for (i, k) in &need {
            server::take_item(player.id, i, *k);
        }
    }
    let _ = server::give_item(player.id, &crate::assembly::stack(result, n));
    server::play_sound("minecraft:entity.item_frame.rotate_item", player.location, 0.6, 1.2, None);
}
