//! What can be told from the table: missing cards, ways to a corner, and the others' hands.

use crate::board::*;
use crate::state::*;

/// How many of `cost` are missing.
pub fn missing(have: &Cards, cost: &Cards) -> u8 {
    have.iter().zip(cost).map(|(h, c)| c.saturating_sub(*h)).sum()
}

/// Roads that `p` still needs to reach each corner; `FAR` at most.
pub const FAR: u8 = 6;
pub fn reach(s: &State, p: usize) -> [u8; NODES] {
    let mut at = [FAR; NODES];
    let mut todo: Vec<usize> = (0..NODES).filter(|&i| s.house[i] == p as u8 || s.has_road_at(p, i)).collect();
    todo.iter().for_each(|&i| at[i] = 0);
    let mut k = 0;
    while k < todo.len() {
        let i = todo[k];
        k += 1;
        if at[i] + 1 >= FAR || (s.house[i] != NONE && s.house[i] != p as u8) {
            continue;
        }
        for &(e, j) in &geo().node_edges[i] {
            if s.road[e] == NONE && at[j] == FAR {
                at[j] = at[i] + 1;
                todo.push(j);
            }
        }
    }
    at
}

/// The hands as `p` can best tell: what is sure, and the unknown cards spread evenly.
pub fn guess(s: &State, p: usize) -> [[f32; RES]; N] {
    let mut pool: Cards = std::array::from_fn(|r| EACH - s.bank[r] - s.hand[p][r]);
    for q in (0..s.n).filter(|&q| q != p) {
        (0..RES).for_each(|r| pool[r] -= s.sure[p][q][r]);
    }
    let all = f32::from(count(&pool)).max(1.0);
    std::array::from_fn(|q| {
        if q == p {
            return s.hand[p].map(f32::from);
        }
        let left = f32::from(count(&s.hand[q]) - count(&s.sure[p][q]));
        std::array::from_fn(|r| f32::from(s.sure[p][q][r]) + left * f32::from(pool[r]) / all)
    })
}
