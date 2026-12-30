//! The longest continuous path (`engine._longest` in Python), and two ways between cities.

use std::collections::{HashSet, VecDeque};

use crate::data::{Map, MAX_CITIES};
use crate::state::Owner;

struct Walk {
    /// Per city, its routes: (number among the seat's, other city, length).
    ends: Vec<Vec<(u8, u8, u8)>>,
    seen: HashSet<(u8, u64)>,
    best: u8,
    total: u8,
}

impl Walk {
    fn go(&mut self, x: u8, used: u64, len: u8) {
        self.best = self.best.max(len);
        for i in 0..self.ends[x as usize].len() {
            let (r, y, n) = self.ends[x as usize][i];
            if self.best == self.total {
                return;
            }
            let now = used | 1 << r;
            if used >> r & 1 == 0 && self.seen.insert((y, now)) {
                self.go(y, now, len + n);
            }
        }
    }
}

/// Trains in seat `p`'s longest continuous path, which uses no route twice.
pub fn longest(map: &Map, owner: &Owner, p: usize) -> u8 {
    let mut ends = vec![Vec::new(); map.cities];
    let mine = map.routes.iter().zip(owner).filter(|x| *x.1 == p as u8);
    for (i, (r, _)) in mine.enumerate() {
        // at most 45 trains, so at most 45 routes
        ends[r.a].push((i as u8, r.b as u8, r.len));
        ends[r.b].push((i as u8, r.a as u8, r.len));
    }
    let (mut done, mut best) = ([false; MAX_CITIES], 0);
    for start in 0..map.cities {
        if done[start] || ends[start].is_empty() {
            continue;
        }
        done[start] = true;
        let (mut part, mut at) = (vec![start], 0); // one connected part
        while at < part.len() {
            for &(_, y, _) in &ends[part[at]] {
                if !std::mem::replace(&mut done[y as usize], true) {
                    part.push(y as usize);
                }
            }
            at += 1;
        }
        let total = part.iter().flat_map(|&x| &ends[x]).map(|e| e.2).sum::<u8>() / 2;
        if total <= best {
            continue;
        }
        // A longest path that isn't a loop starts where an odd number of routes meet:
        // with at most two such cities it can use every route.
        let odd: Vec<usize> = part.into_iter().filter(|&x| ends[x].len() % 2 == 1).collect();
        if odd.len() <= 2 {
            best = total;
            continue;
        }
        let mut w = Walk { ends, seen: HashSet::new(), best, total };
        odd.into_iter().for_each(|x| w.go(x as u8, 0, 0));
        (best, ends) = (w.best, w.ends);
    }
    best
}

/// The cheapest two ways from `a` to `b` that share no route (they may meet in a city): their cost
/// together, and their routes as bits. `cost` is None for a route that can't be used. Of a double
/// route only the cheaper track counts, as nobody can have both.
pub fn two_ways(map: &Map, a: usize, b: usize, cost: impl Fn(usize) -> Option<u8>) -> Option<(u8, u128)> {
    // 0: unused, 1: used from its first city to its second, 2: the other way round
    let mut used = [0u8; crate::data::MAX_ROUTES];
    let costs: Vec<Option<i16>> = (0..map.routes.len()).map(|t| {
        let own = cost(t)? as i16;
        let twin = map.routes[t].twin.and_then(|x| cost(x).map(|c| (c as i16, x)));
        twin.is_none_or(|other| (own, t) < other).then_some(own)
    }).collect();
    let mut total = 0;
    for _ in 0..2 {
        // the shortest way; the second one may undo a part of the first
        let (mut far, mut from) = ([i16::MAX; MAX_CITIES], [(0, 0); MAX_CITIES]);
        let (mut waiting, mut queue) = ([false; MAX_CITIES], VecDeque::from([a]));
        far[a] = 0;
        while let Some(x) = queue.pop_front() {
            waiting[x] = false;
            for &(t, y) in &map.ends[x] {
                let Some(c) = costs[t] else { continue };
                let c = match used[t] {
                    0 => c,
                    1 if map.routes[t].b == x => -c,
                    2 if map.routes[t].a == x => -c,
                    _ => continue,
                };
                if far[x] + c < far[y] {
                    (far[y], from[y]) = (far[x] + c, (t, x));
                    if !std::mem::replace(&mut waiting[y], true) {
                        queue.push_back(y);
                    }
                }
            }
        }
        if far[b] == i16::MAX {
            return None;
        }
        total += far[b];
        let mut y = b;
        while y != a {
            let (t, x) = from[y];
            used[t] = if used[t] > 0 { 0 } else if map.routes[t].a == x { 1 } else { 2 };
            y = x;
        }
    }
    let bits = (0..map.routes.len()).filter(|&t| used[t] > 0).fold(0, |m, t| m | 1u128 << t);
    Some((total.min(u8::MAX as i16) as u8, bits))
}
