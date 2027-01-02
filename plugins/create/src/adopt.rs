//! Machines that another plugin builds (`create:adopt`): one that puts whole buildings into
//! the world can set Create's blocks in them, and then ask Create to run them.
//!
//! Flint does not tell a plugin of blocks that another plugin sets, so whoever sets them says
//! where they are. The message is made of lines, the first of them the dimension:
//!
//! ```text
//! in 0
//! part 12 70 -4          a block of Create's that was just set there
//! glue 9 60 3 15 80 3    super glue over a box of blocks
//! start 12 80 3          a windmill bearing sets its sails going
//! ```
//!
//! Until 0.1.25 what a bearing turned lost its glue when the server was restarted, and clock
//! hands stood still from then on. Nobody but the plugin that built the machine knows where the
//! glue was. So Create asks (`create:glue_lost`) about each bearing from that time, once the land
//! around it is there, and whoever built it answers (`create:mend`); without `glue` lines if it
//! is not theirs, or not as they built it:
//!
//! ```text
//! in 0
//! bearing 12 80 3
//! glue 9 60 4 15 80 4
//! ```

use crate::bearing;
use crate::contraption;
use crate::kinetics::Pos;
use crate::plugin::Create;
use crate::state;

pub const LOST: &str = "create:glue_lost";
pub const MEND: &str = "create:mend";
/// Who knows where the glue was.
const BUILDER: &str = "landmarks";

/// Most lines of one message.
const MOST: usize = 4096;

#[derive(Debug, PartialEq)]
pub enum Line {
    Part(Pos),
    Glue(Pos, Pos),
    Start(Pos),
    Bearing(Pos),
}

/// What a message says, or none if any of it makes no sense.
pub fn read(text: &str) -> Option<(u8, Vec<Line>)> {
    let mut lines = text.lines();
    let dim = lines.next()?.strip_prefix("in ")?.trim().parse().ok()?;
    let mut out = Vec::new();
    for l in lines {
        let (what, rest) = l.split_once(' ')?;
        let n: Vec<i32> = rest.split_whitespace().map(|w| w.parse().ok()).collect::<Option<_>>()?;
        out.push(match (what, &n[..]) {
            ("part", &[x, y, z]) => Line::Part(Pos::new(x, y, z)),
            ("start", &[x, y, z]) => Line::Start(Pos::new(x, y, z)),
            ("bearing", &[x, y, z]) => Line::Bearing(Pos::new(x, y, z)),
            ("glue", &[a, b, c, x, y, z]) => Line::Glue(Pos::new(a.min(x), b.min(y), c.min(z)), Pos::new(a.max(x), b.max(y), c.max(z))),
            _ => return None,
        });
    }
    (out.len() <= MOST).then_some((dim, out))
}

/// Takes the machines over. How many blocks were Create's.
pub fn adopt(c: &mut Create, dim: u8, lines: &[Line]) -> usize {
    let mut n = 0;
    for l in lines {
        match *l {
            Line::Part(p) => {
                let k = (dim, p);
                let block = crate::world::block_at(&k, p);
                if block.starts_with("create:") {
                    c.changed(state::block_pos(&k), "minecraft:air", &block);
                    n += 1;
                }
            }
            Line::Glue(a, b) => contraption::add_glue(c, dim, a, b),
            Line::Start(p) => bearing::set_going(c, (dim, p)),
            Line::Bearing(_) => {}
        }
    }
    n
}

/// Asks about the bearings that may have lost their glue.
pub fn ask(c: &Create) {
    let lost = bearing::without_glue(c);
    if lost.is_empty() || !flint_plugin::prelude::server::plugins().iter().any(|p| p.id == BUILDER) {
        return;
    }
    for (dim, p) in lost {
        flint_plugin::prelude::server::publish(LOST, &format!("in {dim}\nbearing {} {} {}", p.x, p.y, p.z));
    }
}

/// The answer.
pub fn mend(c: &mut Create, dim: u8, lines: &[Line]) {
    let glue: Vec<(Pos, Pos)> = lines.iter().filter_map(|l| if let Line::Glue(a, b) = l { Some((*a, *b)) } else { None }).collect();
    for l in lines {
        if let Line::Bearing(p) = l {
            bearing::mend(c, (dim, *p), &glue);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_read_whole_or_not_at_all() {
        let (dim, l) = read("in 0\npart 1 -2 3\nglue 5 9 1 2 3 1\nstart 4 5 6\nbearing 7 8 9").unwrap();
        assert_eq!(dim, 0);
        assert_eq!(l, [Line::Part(Pos::new(1, -2, 3)), Line::Glue(Pos::new(2, 3, 1), Pos::new(5, 9, 1)), Line::Start(Pos::new(4, 5, 6)), Line::Bearing(Pos::new(7, 8, 9))]);
        for bad in ["", "part 1 2 3", "in 0\npart 1 2", "in 0\nblow 1 2 3", "in x\npart 1 2 3"] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
