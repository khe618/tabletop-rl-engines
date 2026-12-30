//! Facts about the open cells of a quilt.

use crate::patches::{QUILT, STRIDE};
use crate::state::SQUARES;

/// Counts about the open cells of a quilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub open: i32,
    /// Pairs of open cells side by side.
    pub pairs: i32,
    /// Open cells with 0, 1, 2 and 3 open neighbors.
    pub by_neighbors: [i32; 4],
    /// Open 2 x 2 and 3 x 3 squares, and lines of four.
    pub squares2: i32,
    pub squares3: i32,
    pub lines: i32,
    /// Filled cells of the fullest 7 x 7 square.
    pub best: i32,
}

impl Facts {
    #[inline]
    pub fn of(filled: u128) -> Self {
        let e = !filled & QUILT;
        let n = |x: u128| x.count_ones() as i32;
        let (a, b, c, d) = (e << 1, e >> 1, e << STRIDE, e >> STRIDE);
        let odd = a ^ b ^ c ^ d;
        let two = (a & b) | (c & d) | ((a | b) & (c | d));
        let three = (a & b & (c | d)) | (c & d & (a | b));
        let across = e & a;
        let down = e & c;
        let square = across & down & across << STRIDE;
        let across2 = across & across << 1;
        let three_sq = across2 & across2 << STRIDE & across2 << (2 * STRIDE);
        Facts {
            open: n(e),
            pairs: n(across) + n(down),
            by_neighbors: [n(e & !(a | b | c | d)), n(e & odd & !three), n(e & two & !three), n(e & odd & three)],
            squares2: n(square),
            squares3: n(three_sq),
            lines: n(across2 & across << 2) + n(down & down << STRIDE & down << (2 * STRIDE)),
            best: SQUARES.iter().map(|&m| n(m & filled)).max().unwrap(),
        }
    }

    /// How well the open cells hang together, for the scripted bots. `square`: the points for
    /// the 7 x 7 square can still be had.
    pub fn tidy(&self, square: bool) -> i32 {
        2 * self.pairs + self.squares2 + self.squares3 - 12 * self.by_neighbors[0] - 4 * self.by_neighbors[1]
            + if square { self.best / 2 + if self.best == 49 { 40 } else { 0 } } else { 0 }
    }
}
