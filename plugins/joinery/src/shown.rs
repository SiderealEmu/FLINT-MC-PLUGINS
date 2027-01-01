//! What lies on tables and stands on shelves: where each thing goes, and the displays that show it.
//! None of them is ever saved: they are made anew when the block comes into play.

use crate::pieces::Kind;
use crate::{item, shape};
use flint_plugin::prelude::*;
use flint_plugin::{BlockPos, LogLevel};

/// The tag on every display of ours.
const TAG: &str = "joinery";

/// Where a thing is on a piece that has its front to the north, in sixteenths: its middle, and its foot.
struct Place {
    at: [f32; 3],
    size: f32,
    lies: bool,
}

fn place(kind: Kind, slot: usize) -> Option<Place> {
    match (kind, slot) {
        (Kind::Table, 0) => Some(Place { at: [8.0, 16.05, 8.0], size: 8.5, lies: true }),
        // From the upper left, as one sees it from before: the left is the east then.
        (Kind::Shelf, 0..4) => Some(Place { at: [if slot.is_multiple_of(2) { 11.25 } else { 4.75 }, if slot < 2 { 8.5 } else { 1.0 }, 9.5], size: 5.5, lies: false }),
        _ => None,
    }
}

/// Which of a shelf's places is meant by a click at `at` (0 to 1 from the west, the bottom and the north of its
/// block) by somebody who looks along `along`. `quarter` is how far the shelf is turned.
pub fn slot(at: Vec3, along: Vec3, quarter: usize) -> usize {
    // As it is made, with its front to the north.
    let back = |x: f64, z: f64| (0..quarter % 4).fold((x, z), |(x, z), _| (z, -x));
    let (mut x, z) = back(at.x - 0.5, at.z - 0.5);
    let (dx, dz) = back(along.x, along.z);
    let mut y = at.y;
    // The things stand further in than the side that was clicked: on to them the way one looks.
    let deep = (9.5 / 16.0 - 0.5) - z;
    if dz > 0.2 && deep > 0.0 {
        x += dx / dz * deep;
        y += along.y / dz * deep;
    }
    (if x >= 0.0 { 0 } else { 1 }) + (if y >= 8.0 / 16.0 { 0 } else { 2 })
}

/// One thing that is shown: what it is, which way it is turned, and its display.
pub struct Piece {
    key: String,
    entity: i32,
}

impl Piece {
    fn remove(self) {
        server::remove_entity(self.entity);
    }
}

pub fn clear(pieces: Vec<Piece>) {
    pieces.into_iter().for_each(Piece::remove);
}

/// Show what is in the slots of a piece, and leave alone what is shown already.
pub fn lay_out(pos: BlockPos, kind: Kind, quarter: usize, slots: &[Option<ItemStack>], was: Vec<Piece>) -> Vec<Piece> {
    let mut old = was;
    let mut now = Vec::new();
    for (i, stack) in slots.iter().enumerate() {
        let (Some(stack), Some(place)) = (stack, place(kind, i)) else { continue };
        let key = format!("{i} {quarter} {}", item::snbt(stack));
        if let Some(k) = old.iter().position(|p| p.key == key).filter(|k| server::velocity(old[*k].entity).is_some()) {
            now.push(old.swap_remove(k));
        } else if let Some(entity) = put(pos, stack, &place, quarter) {
            now.push(Piece { key, entity });
        }
    }
    clear(old);
    now
}

fn put(pos: BlockPos, stack: &ItemStack, place: &Place, quarter: usize) -> Option<i32> {
    let shape = shape::of(&stack.id, || server::get_block_info(&stack.id).is_some());
    let (turn, shift, up) = if place.lies {
        let l = shape.lying();
        (l.turn, l.shift, l.up)
    } else {
        ([0.0, 0.0, 0.0, 1.0], shape.middle.map(|v| -v), shape.size[1] / 2.0)
    };
    // Solid things fill more than a picture does.
    let [x, y, z] = shape.size;
    let solid = x.min(z) > y * 0.45;
    let size = place.size / 16.0 / x.max(y).max(z) * if solid { 0.85 } else { 1.0 };
    let (x, z) = (0..quarter % 4).fold((place.at[0] - 8.0, place.at[2] - 8.0), |(x, z), _| (-z, x));
    let at = Location {
        dimension: pos.dimension,
        x: pos.x as f64 + 0.5 + x as f64 / 16.0,
        y: pos.y as f64 + place.at[1] as f64 / 16.0 + (up * size) as f64,
        z: pos.z as f64 + 0.5 + z as f64 / 16.0,
        yaw: quarter as f32 * 90.0,
        pitch: 0.0,
    };
    let floats = |v: &[f32]| v.iter().map(|v| format!("{v:.4}f")).collect::<Vec<_>>().join(",");
    let nbt = format!(
        "{{item:{},item_display:\"ground\",Tags:[\"{TAG}\"],transformation:{{translation:[{}],left_rotation:[{}],scale:[{size:.4}f,{size:.4}f,{size:.4}f],right_rotation:[0f,0f,0f,1f]}}}}",
        item::snbt(stack),
        floats(&shift.map(|v| v * size)),
        floats(&turn),
    );
    match server::spawn_entity("minecraft:item_display", at, Some(&nbt)) {
        Ok(id) => {
            let _ = server::set_saved(id, false);
            // Entities made from data turn as the data says, not as the place does.
            server::teleport(id, at);
            Some(id)
        }
        Err(e) => {
            server::log(LogLevel::Debug, &format!("no display for {}: {e}", stack.id));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_means_the_place_behind_it() {
        let v = |x, y, z| Vec3 { x, y, z };
        // From the north, straight on: the left is the east.
        let on = v(0.0, 0.0, 1.0);
        assert_eq!(slot(v(0.8, 0.8, 0.0), on, 0), 0);
        assert_eq!(slot(v(0.2, 0.8, 0.0), on, 0), 1);
        assert_eq!(slot(v(0.8, 0.2, 0.0), on, 0), 2);
        assert_eq!(slot(v(0.2, 0.2, 0.0), on, 0), 3);
        // Looked at from above, the upper edge of the front is before the lower board.
        assert_eq!(slot(v(0.8, 0.7, 0.0), v(0.0, -0.7, 0.7), 0), 2);
        // Turned to the east: one stands in the east and looks west, and the south is on the left.
        let west = v(-1.0, 0.0, 0.0);
        assert_eq!(slot(v(1.0, 0.8, 0.8), west, 1), 0);
        assert_eq!(slot(v(1.0, 0.8, 0.2), west, 1), 1);
        // Turned to the south: one looks north, and the west is on the left.
        assert_eq!(slot(v(0.2, 0.2, 1.0), v(0.0, 0.0, -1.0), 2), 2);
    }
}
