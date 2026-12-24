//! How high the models of the waves are where (`assets/shapes.txt`, drawn with them by
//! `tools/groundswell/gen.py`).

use std::sync::OnceLock;

/// Blocks along each side of a piece.
pub const WIDE: i32 = 12;
/// Sizes a wave can have, from a ripple to the highest.
pub const RANKS: usize = 5;

/// A piece of a wave: the whole of a short one, or an end or a part of the middle of a long one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    One,
    Left,
    Mid,
    Right,
}

pub const PIECES: [(Piece, &str); 4] = [(Piece::One, "one"), (Piece::Left, "left"), (Piece::Mid, "mid"), (Piece::Right, "right")];

impl Piece {
    /// What stands at place `k` of a row of `n`.
    pub fn of(k: usize, n: usize) -> Piece {
        match (k, n) {
            (_, 1) => Piece::One,
            (0, _) => Piece::Left,
            (k, n) if k + 1 == n => Piece::Right,
            _ => Piece::Mid,
        }
    }

    pub fn name(self) -> &'static str {
        PIECES[self as usize].1
    }
}

/// Half blocks of each column, `[across][along]`.
type Rows = [[u8; WIDE as usize]; WIDE as usize];

fn all() -> &'static [Rows] {
    static ALL: OnceLock<Vec<Rows>> = OnceLock::new();
    ALL.get_or_init(|| {
        let digits = |row: &str| -> [u8; WIDE as usize] { std::array::from_fn(|u| row.as_bytes().get(u).map_or(0, |b| b.saturating_sub(b'0'))) };
        include_str!("../assets/shapes.txt")
            .lines()
            .map(|l| {
                let mut words = l.split(' ').skip(2);
                std::array::from_fn(|_| digits(words.next().unwrap_or("")))
            })
            .collect()
    })
}

/// Blocks a piece stands over the sea at a column of it: `along` the way it runs and `across`,
/// both from 0 to 11. Nothing outside it.
pub fn height(rank: usize, piece: Piece, along: i32, across: i32) -> f64 {
    let inside = 0..WIDE;
    if !inside.contains(&along) || !inside.contains(&across) {
        return 0.0;
    }
    all().get(rank * PIECES.len() + piece as usize).map_or(0.0, |r| r[across as usize][along as usize] as f64 / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_in_the_order_it_is_read_in() {
        let names: Vec<String> = include_str!("../assets/shapes.txt").lines().map(|l| l.split(' ').take(2).collect::<Vec<_>>().join(" ")).collect();
        let want: Vec<String> = (0..RANKS).flat_map(|r| PIECES.map(|p| format!("{r} {}", p.1))).collect();
        assert_eq!(names, want);
    }

    #[test]
    fn each_size_is_higher_than_the_last() {
        let top = |r| (0..144).map(|i| height(r, Piece::Mid, i % 12, i / 12)).fold(0.0, f64::max);
        for r in 1..RANKS {
            assert!(top(r) > top(r - 1));
        }
        assert!((4.0..=5.0).contains(&top(RANKS - 1)));
        assert_eq!(height(4, Piece::Mid, 12, 3), 0.0);
    }

    #[test]
    fn a_row_has_two_ends() {
        let row = |n| (0..n).map(|k| Piece::of(k, n)).collect::<Vec<_>>();
        assert_eq!(row(1), [Piece::One]);
        assert_eq!(row(3), [Piece::Left, Piece::Mid, Piece::Right]);
    }
}
