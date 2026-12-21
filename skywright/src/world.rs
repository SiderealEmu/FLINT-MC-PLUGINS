//! Small helpers between ship cells, world blocks and what the server says of them.

use crate::hull::Cell;
use flint_plugin::prelude::*;

pub fn dim_id(d: Dimension) -> i64 {
    match d {
        Dimension::Overworld => 0,
        Dimension::Nether => 1,
        Dimension::TheEnd => 2,
    }
}

pub fn dimension(id: i64) -> Dimension {
    match id {
        1 => Dimension::Nether,
        2 => Dimension::TheEnd,
        _ => Dimension::Overworld,
    }
}

/// The world block a cell of a docked ship is in, its helm at `helm`.
pub fn block_at(helm: BlockPos, c: Cell) -> BlockPos {
    helm.offset(c[0], c[1], c[2])
}

pub fn cell_of(p: [f64; 3]) -> Cell {
    [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32]
}

/// `{id:"...",properties:{...}}`: a block state as entity data holds it.
pub fn state_snbt(state: &str) -> String {
    let props: Vec<String> = crate::blocks::props(state).iter().map(|(k, v)| format!("{k}:\"{v}\"")).collect();
    if props.is_empty() {
        format!("{{id:\"{}\"}}", crate::blocks::id(state))
    } else {
        format!("{{id:\"{}\",properties:{{{}}}}}", crate::blocks::id(state), props.join(","))
    }
}
