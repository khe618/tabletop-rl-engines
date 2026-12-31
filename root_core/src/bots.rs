//! Scripted bots, for the first opponents and to measure against.
//!
//! - `random`: any legal action.
//! - `planner`: tries every action, with the choices that go with it, on a copy of the game in which
//!   everything it can't know is dealt anew, and takes the one that leaves it best off by a simple count.

use crate::data::*;
use crate::rng::Rng;
use crate::state::{A, E, M, *};

pub const BOT_NAMES: [&str; 2] = ["random", "planner"];

fn standing(g: &State, f: usize) -> f32 {
    let warriors = g.warriors.iter().map(|x| x[f]).sum::<u8>() as f32;
    let cards = g.hand(f) as f32;
    let ruled = g.ruled(f) as f32;
    let kept = (0..DECK).filter(|&c| g.loc[c] == PLAY + f as u8).count() as f32;
    let own = match f {
        M => {
            let built = (0..3).map(|b| g.count_built(b)).sum::<usize>() as f32;
            0.12 * warriors + 0.35 * ruled + 0.6 * built + 0.4 * g.wood.iter().sum::<u8>() as f32 + (g.keep != NONE) as u8 as f32
        }
        E => {
            // orders that could not be carried out as things stand
            let mut bad = 0.0;
            for col in 0..4 {
                let n = g.cards(DECREE + col as u8).count() as f32;
                bad += match col {
                    0 | 1 => (n - 1.5).max(0.0) * 0.5,
                    2 => n * 1.2,
                    _ => n * 1.6,
                };
            }
            0.18 * warriors + 0.35 * ruled + 1.6 * g.roosts() as f32 - bad
        }
        A => 0.1 * warriors + 1.0 * g.sympathies() as f32 + 3.0 * g.bases() as f32 + 1.2 * g.officers as f32 + 0.45 * g.held(SUPPORT) as f32,
        _ => {
            let items: f32 = g.items.iter().map(|x| 0.75 * x[0] as f32 + 0.6 * x[1] as f32 + 0.25 * (x[2] + x[3]) as f32).sum();
            items + (0..3).map(|x| match g.relation[x] { 4 => -1.0, r => r as f32 * 0.8 }).sum::<f32>()
        }
    };
    let stuck = g.dominance[f] != NONE;
    g.vp[f] as f32 + own + 0.35 * cards.min(5.0) + 1.2 * kept - if stuck { 12.0 } else { 0.0 }
}

fn value(g: &State, p: usize) -> f32 {
    if g.over {
        return if g.winners >> p & 1 == 1 { 1000.0 } else { -1000.0 };
    }
    standing(g, p) - 0.3 * (0..4).filter(|&f| f != p && g.plays(f)).map(|f| standing(g, f)).sum::<f32>()
}

/// The best that this action can lead to, with up to `depth` more choices that belong to it.
fn best(g: &State, p: usize, a: usize, depth: usize) -> f32 {
    let mut x = g.clone();
    if x.step(a).is_err() {
        return -1e6;
    }
    if depth == 0 || x.over || x.who as usize != p || x.frames.is_empty() {
        return value(&x, p);
    }
    x.legal.iter().map(|&b| best(&x, p, b as usize, depth - 1)).fold(-1e6, f32::max)
}

pub fn act(bot: usize, g: &State, rng: &mut Rng) -> usize {
    if bot == 0 {
        return g.legal[rng.below(g.legal.len())] as usize;
    }
    let mut x = g.clone();
    let p = g.who as usize;
    x.quiet = true;
    x.redeal(p, Rng(rng.next()));
    let mut top = (f32::MIN, 0);
    for &a in &g.legal {
        // a little at random, so that equals take turns
        let v = best(&x, p, a as usize, 2) + rng.below(1000) as f32 * 1e-4 - if a as usize == DONE { 0.15 } else { 0.0 };
        if v > top.0 {
            top = (v, a as usize);
        }
    }
    top.1
}
