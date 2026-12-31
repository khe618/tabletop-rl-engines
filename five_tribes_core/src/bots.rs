//! Scripted players, to measure a trained bot against. The planner weighs what a move collects,
//! claims and brings; the grabber takes whatever raises its points most at once.

use crate::data::*;
use crate::rng::Rng;
use crate::state::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bot {
    Random,
    Grabber,
    Planner,
}

pub const BOT_NAMES: [&str; 3] = ["planner", "grabber", "random"];

impl Bot {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "planner" => Some(Bot::Planner),
            "grabber" => Some(Bot::Grabber),
            "random" => Some(Bot::Random),
            _ => None,
        }
    }
}

/// Points of the seat ahead of the average of the others.
fn lead(s: &State, p: usize) -> f32 {
    let all: i32 = (0..s.n).map(|q| s.points(q).total()).sum();
    let own = s.points(p).total();
    own as f32 - (all - own) as f32 / (s.n - 1) as f32
}

/// Roughly what a move is worth in points.
pub fn goal_worth(s: &State, start: usize, end: usize, c: usize) -> f32 {
    let (p, t) = (s.turn, &s.tiles[end]);
    let me = &s.seats[p];
    let n = f32::from(t.meeples[c]) + 1.0;
    let emptied = t.count() == t.meeples[c] as usize;
    let mine = emptied && t.camel == NONE && me.camels > 0 || t.camel as usize == p;
    let mut x = if mine && t.camel == NONE { f32::from(t.points) + 3.0 * f32::from(t.palms) + 5.0 * f32::from(t.palaces) } else { 0.0 };
    x += match c {
        VIZIER => {
            let most = |k: u8| s.seats[..s.n].iter().filter(|q| q.viziers < k).count() as f32;
            n * 1.5 + 6.0 * (most(me.viziers + n as u8) - most(me.viziers))
        }
        ELDER => 2.6 * n,
        MERCHANT => 3.0 * n,
        BUILDER => (n + f32::from(me.cards[FAKIR]) * 0.6) * s.blue_around(end) as f32,
        _ => 4.0,
    };
    let owner = if mine { 1.0 } else if t.camel == NONE { 0.1 } else { -0.7 };
    x += match t.kind {
        Kind::Oasis => 3.0 * owner,
        Kind::Village => 5.0 * owner,
        Kind::SmallMarket => 1.0,
        Kind::LargeMarket => 2.0,
        Kind::SacredPlace => if me.elders + if c == ELDER { n as u8 } else { 0 } >= 1 { 3.0 } else { 0.0 },
    };
    x - 0.05 * s.tiles[start].count() as f32
}

pub fn act(bot: Bot, s: &State, rng: &mut Rng) -> usize {
    let legal = s.legal();
    if bot == Bot::Random || legal.len() == 1 {
        return legal[rng.below(legal.len())];
    }
    let p = s.turn;
    let planner = bot == Bot::Planner;
    let mut top = (f32::NEG_INFINITY, legal[0]);
    let now = lead(s, p);
    let best_goal = |s: &State| {
        let mut x = [0.0f32; 2];
        s.each_goal(|a, b, c| {
            let v = goal_worth(s, a, b, c);
            if v > x[0] { x = [v, x[0]] } else if v > x[1] { x[1] = v }
        });
        x
    };
    let goals = if s.phase == Phase::Bid && planner { best_goal(s) } else { [0.0; 2] };
    for a in legal {
        let mut x = 0.001 * rng.unit();
        if a < DROP {
            x += if planner { goal_worth(s, a / (TILES * COLOURS), a / COLOURS % TILES, a % COLOURS) } else {
                let t = &s.tiles[a / COLOURS % TILES];
                f32::from(t.meeples[a % COLOURS])
            };
        } else if s.phase == Phase::Bid && a < DONE && a >= BID {
            // going first is worth what the best move beats the second best by, and then some
            let spot = a - BID;
            x += if planner && spot > 0 { 0.6 * (goals[0] - goals[1]) - f32::from(s.price(spot, s.cut as usize)) + 0.3 * spot as f32 } else { 0.0 };
        } else if (SELL..BID).contains(&a) {
            x -= if s.phase == Phase::End { 1.0 } else { -1.0 };
        } else {
            let mut t = *s;
            t.reseed(rng.next());
            t.step(a, &mut quiet);
            x += if t.is_over() || t.round == s.round { lead(&t, p) - now } else { 0.0 };
            if (POWER..SELL).contains(&a) {
                x += if t.phase == Phase::Pick { 1.0 } else { -0.5 };
            } else if a >= DROP && a < TARGET && planner {
                // leave little to the next player
                x -= 0.2 * best_after(&t);
            }
        }
        if x > top.0 {
            top = (x, a);
        }
    }
    top.1
}

/// The best tile that lies ready: one color only, and nobody's.
fn best_after(s: &State) -> f32 {
    s.tiles.iter().filter(|t| t.camel == NONE && t.meeples.iter().filter(|&&n| n > 0).count() == 1).map(|t| f32::from(t.points)).fold(0.0, f32::max)
}
