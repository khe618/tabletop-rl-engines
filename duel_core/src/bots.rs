//! Scripted players, to measure a trained bot against. The planner takes a win when it sees one,
//! prevents the opponent's, and otherwise weighs points, coins, shields and symbols; the builder
//! builds whatever it can, at random.

use crate::data::*;
use crate::rng::Rng;
use crate::state::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bot {
    Random,
    Builder,
    Planner,
}

pub const BOT_NAMES: [&str; 3] = ["planner", "builder", "random"];

impl Bot {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "planner" => Some(Bot::Planner),
            "builder" => Some(Bot::Builder),
            "random" => Some(Bot::Random),
            _ => None,
        }
    }
}

fn best(xs: impl Iterator<Item = (usize, f32)>, rng: &mut Rng) -> usize {
    let (mut top, mut n) = ((0, f32::NEG_INFINITY), 0);
    for x in xs {
        if x.1 > top.1 {
            (top, n) = (x, 1);
        } else if x.1 == top.1 {
            n += 1;
            if rng.below(n) == 0 {
                top = x;
            }
        }
    }
    top.0
}

/// Roughly how many points a card in its city is worth to a seat.
fn worth(s: &State, p: usize, id: u8) -> f32 {
    let (c, me, other) = (&CARDS[id as usize], &s.cities[p], &s.cities[1 - p]);
    let early = f32::from(4 - s.age.clamp(1, 3));
    let mut x = f32::from(c.points) + f32::from(s.income(p, id)) / 3.0;
    let far = if p == 0 { s.pawn } else { -s.pawn };
    x += f32::from(c.shields) * if far >= 3 { 2.0 } else { 1.2 };
    if c.shields > 0 && far + c.shields as i8 >= CAPITAL {
        x += 1000.0;
    }
    if let Some(y) = c.symbol {
        x += match me.symbols[y as usize] {
            0 => [0.5, 1.0, 2.0, 3.0, 5.0, 1000.0, 0.0][me.different().min(6)],
            _ => 5.0,
        };
    }
    for r in 0..5 {
        if c.makes[r] > 0 {
            let lacks = f32::from(3u8.saturating_sub(me.makes[r])) / 3.0;
            x += early * f32::from(c.makes[r]) * lacks * (1.0 + 0.3 * f32::from(other.makes[r]));
        }
        if c.fixed[r] && !me.fixed[r] {
            x += 0.4 * early * f32::from(other.makes[r]);
        }
    }
    x += 1.2 * early * f32::from(u8::from(c.any_raw) + u8::from(c.any_goods));
    x += if LEADS_TO[id as usize] == NONE { 0.0 } else { 0.8 };
    x + c.guild.map_or(0.0, |g| s.guild_points(g) as f32)
}

fn wonder_worth(s: &State, p: usize, id: u8) -> f32 {
    let w = &WONDERS[id as usize];
    let far = if p == 0 { s.pawn } else { -s.pawn };
    f32::from(w.points) + f32::from(w.gain + w.fine) / 3.0 + f32::from(w.shields) * 1.5 + 3.0 * f32::from(u8::from(w.again))
        + 2.0 * f32::from(u8::from(w.any_raw) + u8::from(w.any_goods))
        + if w.power == Power::Nothing { 0.0 } else { 3.0 }
        + if w.shields > 0 && far + w.shields as i8 >= CAPITAL { 1000.0 } else { 0.0 }
}

pub fn act(bot: Bot, s: &State, rng: &mut Rng) -> usize {
    let legal = s.legal();
    if bot == Bot::Random {
        return legal[rng.below(legal.len())];
    }
    if bot == Bot::Builder {
        let builds: Vec<usize> = legal.iter().copied().filter(|&a| s.phase != Phase::Turn || !(DISCARD..WONDER).contains(&a)).collect();
        let from = if builds.is_empty() { &legal } else { &builds };
        return from[rng.below(from.len())];
    }
    let p = s.seat();
    let score = |a: usize| match s.phase {
        Phase::Draft => wonder_worth(s, p, (a - DRAFT) as u8),
        Phase::Turn => {
            let slot = if a < WONDER { a % SLOTS } else { (a - WONDER) / 4 };
            let id = s.slots[slot];
            let denied = 0.35 * worth(s, 1 - p, id).min(1100.0);
            denied + if a < DISCARD {
                worth(s, p, id) - f32::from(s.card_cost(p, id).total) / 2.5
            } else if a < WONDER {
                f32::from(s.discard_income(p)) / 3.0
            } else {
                let w = s.cities[p].wonders[(a - WONDER) % 4];
                wonder_worth(s, p, w) - f32::from(s.wonder_cost(p, w).total) / 2.5
            }
        }
        Phase::Token | Phase::Library => match a - TOKEN {
            LAW if s.cities[p].different() + 1 >= SUPREMACY => 1000.0,
            PHILOSOPHY => 7.0,
            AGRICULTURE => 6.0,
            LAW => 1.5 * s.cities[p].different() as f32,
            _ => 5.0,
        },
        Phase::DestroyBrown | Phase::DestroyGrey => worth(s, 1 - p, (a - CARD) as u8),
        Phase::Mausoleum => worth(s, p, (a - CARD) as u8),
        _ => f32::from(u8::from(a == START)),
    };
    best(legal.iter().map(|&a| (a, score(a))), rng)
}
