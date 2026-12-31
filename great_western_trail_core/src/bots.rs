//! Scripted bots, for the first opponents and to measure against.
//!
//! - `random`: any legal move.
//! - `drover`: hurries to Kansas City with as many different cattle as it can, and delivers as far as they reach.
//! - `rancher`: weighs every move by what it is worth in dollars: hires, builds, buys, clears hazards, upgrades stations.

use crate::data::*;
use crate::rng::Rng;
use crate::state::*;

pub const BOT_NAMES: [&str; 3] = ["random", "drover", "rancher"];

/// What a victory point is worth, in dollars: little at first, a lot at the end.
fn point(s: &State) -> f32 {
    let gone = (s.job_row as usize * s.n + s.job_at as usize) as f32 / (JOB_ROWS * s.n) as f32;
    1.0 + 3.0 * gone
}

/// What an action is worth where it can be used.
fn worth(s: &State, p: usize, fx: Fx) -> f32 {
    let (q, vp) = (&s.seats[p], point(s));
    let money = f32::from(q.money);
    let certs = f32::from(s.cert_limit(p) - q.certs);
    // a card that is worth nothing in Kansas City is one that is there twice
    let spare = |c: usize| { let (a, b) = of_color(c); let n: u8 = q.hand[a..b].iter().sum(); if n > 1 { 1.5 } else { -f32::from(CATTLE[c].value) } };
    match fx {
        Fx::Money(n) => n.into(),
        Fx::Sell(c, n) => f32::from(n) + spare(c.into()),
        Fx::Certify(c, n, m) => certs.min(n.into()) * 1.5 + f32::from(m) + spare(c.into()),
        Fx::Pair(n) => f32::from(n) + 1.0,
        Fx::Three => 5.0,
        Fx::Exchange => 7.0,
        Fx::AnyCert => if certs > 0.0 { 1.0 } else { -1.0 },
        Fx::Scrap => 1.0,
        Fx::Haul => 2.0,
        Fx::Cert(n) => certs.min(n.into()) * 1.5,
        Fx::CertMax => certs * 1.5,
        Fx::Objective => 1.0,
        Fx::Hire(_) => if s.last.is_some() { 0.0 } else { 6.0 },
        Fx::Build(_) => 4.0 + vp,
        Fx::Buy => 5.0 + vp,
        Fx::Hazard(n) => 3.0 * vp - f32::from(n),
        Fx::Bounty => 5.0,
        Fx::Engine(n) => f32::from(n) * 1.2,
        Fx::EnginePerEngineer => f32::from(q.workers[ENGINEER]) * 1.2,
        Fx::EnginePerWoods => s.woods(p) as f32 * 1.2,
        Fx::EnginePerHazard => q.hazards.iter().sum::<u8>() as f32 * 1.2,
        Fx::Ticket => if money > 8.0 { 0.5 } else { -1.0 },
        Fx::Reverse => 1.0,
        Fx::Aux => 1.5,
        Fx::Herder(n) => 1.0 + f32::from(n),
        Fx::Stroll => -1.0,
        Fx::MoneyPerWoods => 2.0 * s.woods(p) as f32,
        Fx::MoneyPerBuilder => q.workers[BUILDER].into(),
        Fx::MoneyPerEngineer => q.workers[ENGINEER].into(),
        Fx::MoneyPerStation => 2.0 * q.stations.count_ones() as f32,
        Fx::OutlawPairs => 4.0 * f32::from(q.outlaws[0].min(q.outlaws[1])),
        Fx::DrawPerCowboy | Fx::Draw3 => 2.0,
        Fx::Extra => -1.0,
        Fx::Copy | Fx::Upgrade => 5.0,
        Fx::Token | Fx::Permanent(_) => 2.0,
    }
}

pub fn act(bot: usize, s: &State, rng: &mut Rng) -> usize {
    let all = s.legal();
    if bot == 0 {
        return all[rng.below(all.len())];
    }
    let (p, vp, hurry) = (s.turn, point(s), bot == 1);
    let q = &s.seats[p];
    let held = |f: usize| if f < COLORS { let (a, b) = of_color(f); q.hand[a..b].iter().sum::<u8>() } else { 1 };
    let engine = along(q.engine.into()) as f32;
    let noise = |rng: &mut Rng| rng.below(1000) as f32 / 4000.0;
    let score = |a: usize| -> f32 {
        if a == DONE {
            return 0.0;
        }
        if a == TOKEN {
            return if matches!(s.job(), Job::Income) && s.herd_value(p) < 9 { 1.0 } else { -1.0 };
        }
        if (PLAY..GAIN).contains(&a) {
            let k = a - PLAY;
            let have = s.haves(p);
            let short: i32 = (0..TASKS).map(|t| i32::from(OBJECTIVE[k].needs[t].saturating_sub(have[t]))).sum();
            return if short <= 1 { 3.0 } else { -2.0 };
        }
        match s.job() {
            Job::Walk { .. } | Job::Settle => {
                let at = a - NODE;
                if at == KANSAS_CITY {
                    return if hurry { 100.0 } else { 6.0 + f32::from(s.herd_value(p)) * 0.4 };
                }
                if hurry {
                    return at as f32;
                }
                let own = match s.on(at) {
                    On::Neutral(i) => i,
                    On::Private(i, b) if i as usize == p => 7 + b,
                    _ => return -(s.fee(s.hands(at, p).0) as f32),
                };
                let slots = s.slots(own, at as u8);
                slots.iter().filter_map(|x| x.iter().filter(|&&f| s.can(f)).map(|&f| worth(s, p, f)).reduce(f32::max)).map(|x| x.max(0.0)).sum::<f32>()
            }
            Job::Fork { .. } => -(s.fee(s.hands(a - NODE, p).0) as f32),
            Job::Local { .. } | Job::Offer(..) | Job::Aux { .. } => {
                if a >= AUX {
                    [1.0, 1.5, 0.5, 0.5, 1.2][(a - AUX) % AUXES] * if a - AUX >= AUXES { 1.9 } else { 1.0 }
                } else if a >= NODE {
                    3.0
                } else {
                    let fx = Fx::of(a);
                    // what ends the stay here comes last
                    let v = worth(s, p, fx);
                    if matches!(fx, Fx::Herder(_)) && v > 0.0 { 0.01 } else { v }
                }
            }
            // give up what is there twice, then what is worth least
            Job::Give(_) | Job::Drop { .. } => {
                let f = a - CARD;
                if f >= COLORS { return if s.haves(p)[T_BUILDING] > 1 { 0.5 } else { 2.0 }; }
                (if held(f) > 1 { 10.0 } else { 0.0 }) - f32::from(CATTLE[f].value)
            }
            Job::Draw { .. } => (a - NUMBER) as f32,
            Job::Hire { .. } => {
                let w = a - HIRE_A;
                // one line of work rather than a bit of everything
                4.0 + f32::from(q.workers[w]) + [0.3, 0.1, 0.0][(w + p) % 3]
            }
            Job::Build { .. } => f32::from(s.private(a - BUILD).points) * vp,
            Job::Site { .. } => {
                let at = a - NODE;
                f32::from(u8::from(in_woods(at))) + f32::from(u8::from(risk(at).is_some())) + if s.board[at] == 0 { 2.0 } else { 0.0 }
            }
            Job::Buy { .. } => {
                if a == DRAW_TWO {
                    return 0.1;
                }
                let (x, y, _, price) = OFFER[a - BUY];
                let one = |c: u8| if c == 255 { 0.0 } else {
                    let (from, to) = of_color(c.into());
                    let k = (from..to).rev().find(|&k| s.market[k] > 0).unwrap_or(from);
                    f32::from(CATTLE[c as usize].value) * 2.0 + f32::from(COW[k].1) * vp
                };
                one(x) + one(y) - f32::from(price) - if q.money - price < 2 { 2.0 } else { 0.0 }
            }
            Job::Hazard { .. } => match s.on(a - NODE) {
                On::Tile(t) => f32::from(VARIANT[(t as usize - T_HAZARDS) % VARIANTS].1),
                _ => 0.0,
            },
            Job::Bounty { .. } => {
                let On::Tile(t) = s.on(a - NODE) else { return 0.0 };
                let k = t as usize - T_GREEN_OUTLAW;
                1.0 + f32::from(BOUNTY[OUTLAW.iter().position(|&x| x == a - NODE).unwrap()]) + if q.outlaws[k] < q.outlaws[1 - k] { 3.0 } else { 0.0 }
            }
            Job::Objective { .. } => if a == OBJECTIVE_STACK { 0.0 } else {
                let have = s.haves(p);
                let c = &OBJECTIVE[a - GAIN];
                5.0 - (0..TASKS).map(|t| f32::from(c.needs[t].saturating_sub(have[t]))).sum::<f32>()
            },
            Job::Engine { .. } => {
                let t = a - ENGINE;
                let stop = station_at(t).filter(|&i| q.stations >> i & 1 == 0 && STATION[i].0 <= q.money);
                along(t) as f32 - engine + stop.map_or(0.0, |i| 3.0 + f32::from(STATION[i].1) * vp - f32::from(STATION[i].0) * 0.5)
            }
            Job::Back { .. } | Job::Extra | Job::Return => {
                let t = a - ENGINE;
                along(t) as f32 - engine + station_at(t).filter(|&i| q.stations >> i & 1 == 0 && STATION[i].0 <= q.money).map_or(0.0, |i| 3.0 + f32::from(STATION[i].1) * vp)
            }
            Job::Upgrade { .. } | Job::Disc { .. } => {
                if a >= STATION_A { return 0.1 }
                [2.0, 4.0, 1.5, 1.5, 3.5, 3.0, 2.0, 5.0, 4.0, 4.5][a - DISC_A]
            }
            Job::AnyStation => STATION[a - STATION_A].1.into(),
            Job::Master { .. } => if q.workers[a - WORKER] < 5 { 1.0 } else { -1.0 },
            Job::Foresee(_) => match a - TILE {
                t if t < 3 => 1.0,
                t if t < T_HAZARDS => 0.8,
                _ => 0.5,
            },
            Job::Income => {
                // use certificates only if they reach a better city
                let used = (a - NUMBER) as u8;
                let have = s.herd_value(p) + s.permanent(p);
                best_city(s, p, have + used) * vp + f32::from(have + used) - 1.5 * f32::from(used)
            }
            Job::Deliver { .. } => city(s, p, a - CITY_A) * vp - f32::from(s.transport(p, a - CITY_A)),
            Job::Landed | Job::Home | Job::EndTurn => 0.0,
        }
    };
    let (mut best, mut top) = (all[0], f32::MIN);
    for a in all {
        let v = score(a) + noise(rng);
        if v > top {
            (best, top) = (a, v);
        }
    }
    best
}

/// Points of a disc in a city, a little more the further it is.
fn city(s: &State, p: usize, c: usize) -> f32 {
    let have = &s.seats[p].cities;
    let mut v = CITY_POINTS[c] as f32 + 0.3 * c as f32;
    if have[c] == 0 {
        if c > 0 { v += BETWEEN[c - 1].0 as f32 * if have[c - 1] > 0 { 1.0 } else { 0.4 } }
        if c < CITIES - 1 { v += BETWEEN[c].0 as f32 * if have[c + 1] > 0 { 1.0 } else { 0.4 } }
    }
    v
}
fn best_city(s: &State, p: usize, budget: u8) -> f32 {
    let open = |c: &usize| CITY[*c].value <= budget && (s.seats[p].cities[*c] == 0 || *c == 0 || *c == NEW_YORK);
    (0..CITIES).filter(open).map(|c| city(s, p, c)).fold(f32::MIN, f32::max)
}
