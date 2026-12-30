//! Rules of Ticket to Ride. On the USA map, for 2 to 5 players:
//!
//! - Cards: 12 of each of eight colours and 14 locomotives (wild). Five lie face up; whenever
//!   three of them are locomotives all five are discarded and replaced.
//! - Start: 45 trains and 4 cards each, and 3 destination tickets of which at least 2 are
//!   kept (all choose at once). Tickets given back go under the pile.
//! - A turn is one of: take 2 cards (from the deck or face up; a face-up locomotive is the
//!   whole turn, and can't be the second card), claim a route, or draw 3 tickets and keep at
//!   least 1. The discards are shuffled into a new deck as soon as it runs out.
//! - Claiming a route of length n takes n trains and n cards of its colour (any one colour on
//!   a grey route). Locomotives may stand in for any number of them, or for all.
//! - Of a double route only one can be claimed with 2 or 3 players; with 4 or 5 nobody may
//!   claim both.
//! - When a turn ends with 2 trains or fewer left, everyone has one more turn, that player last.
//! - Score: routes (`ROUTE_POINTS`), tickets (their points, or minus them if the cities
//!   aren't joined by your own routes), and a bonus for the longest continuous path,
//!   which uses no route twice (all who tie get it). Ties go to more finished tickets, then
//!   to the longest path.
//!
//! The rulebook leaves one case open: a player who can do none of the three (every card is in
//! someone's hand and there are no tickets) passes, and the game ends if all pass in a row.
//!
//! What the Nordic Countries and India change is in `Rules` (`data.rs`). The state is plain numbers, so a copy
//! is cheap.

use crate::data::{Map, Route, DRAW_DECK, DRAW_OPEN, DRAW_TICKETS, KEEP, LOCO, MAX_CITIES, MAX_OFFER, MAX_ROUTES, MAX_TICKETS,
                  N_CARDS, N_COLORS, PASS, TUNNEL_CARDS};
use crate::paths::{longest, two_ways};
use crate::rng::{PyRandom, Rng, Shuffler};

/// The most that can play.
pub const MAX: usize = 5;
pub const COPIES: [u8; N_CARDS] = [12, 12, 12, 12, 12, 12, 12, 12, 14];
pub const ALL_CARDS: usize = 110;
/// By length; no board has a route of 7.
pub const ROUTE_POINTS: [u8; 10] = [0, 1, 2, 4, 7, 10, 15, 0, 21, 27];
/// By how many finished tickets are joined by two ways that share no route.
pub const TOUR_POINTS: [i32; 6] = [0, 5, 10, 20, 30, 40];
const LAST_CALL: u8 = 2;
const START_CARDS: usize = 4;
const MARKET: usize = 5;
/// Tickets drawn on a turn.
const OFFER: usize = 3;
const MARKET_LOCOS: usize = 3;
/// The distance between cities that can't be joined any more.
pub const FAR: u8 = 99;
/// The owner of a free route.
pub const NOBODY: u8 = u8::MAX;

/// A short list without a heap allocation.
#[derive(Clone, Copy)]
pub struct List<const K: usize> {
    a: [u8; K],
    n: u8,
}

impl<const K: usize> List<K> {
    pub const fn new() -> Self {
        List { a: [0; K], n: 0 }
    }

    pub fn push(&mut self, x: u8) {
        self.a[self.n as usize] = x;
        self.n += 1;
    }

    pub fn pop(&mut self) -> Option<u8> {
        self.n = self.n.checked_sub(1)?;
        Some(self.a[self.n as usize])
    }

    pub fn remove(&mut self, i: usize) -> u8 {
        let x = self[i];
        self.a.copy_within(i + 1..self.n as usize, i);
        self.n -= 1;
        x
    }

    fn insert(&mut self, i: usize, x: u8) {
        self.a.copy_within(i..self.n as usize, i + 1);
        self.a[i] = x;
        self.n += 1;
    }
}

impl<const K: usize> std::ops::Deref for List<K> {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.a[..self.n as usize]
    }
}

impl<const K: usize> std::ops::DerefMut for List<K> {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.a[..self.n as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Setup,
    Turn,
    Second,
    Choose,
    /// Which cards stand in for others (`Pending::owed` of them).
    Pay,
    /// Whether to pay a tunnel's extra cards, and with what.
    Tunnel,
    Over,
}

pub type Cards = [u8; N_CARDS];
pub type Owner = [u8; MAX_ROUTES];
pub type Dist = [[u8; MAX_CITIES]; MAX_CITIES];

/// A route being claimed, while there is something left to choose.
#[derive(Clone, Copy)]
pub struct Pending {
    pub route: usize,
    pub color: usize,
    /// The cards on the table for it.
    pub laid: Cards,
    /// Cards of any kind still to lay, in the order of their numbers from `floor` on.
    pub owed: u8,
    pub floor: usize,
    /// What the deck showed for a tunnel, and how many more cards that costs.
    pub shown: List<TUNNEL_CARDS>,
    pub extra: u8,
}

/// What happened, for the site: only games that are watched keep it.
#[derive(Clone)]
pub enum Event {
    Draw { p: u8, open: bool, card: u8 },
    Tickets { p: u8, n: u8 },
    Keep { p: u8, kept: Vec<u8> },
    /// `paid`: every card, `extra` of them for a tunnel; `done`: the tickets this finishes.
    Build { p: u8, route: u8, color: u8, paid: Cards, extra: u8, shown: Vec<u8>, done: Vec<u8> },
    /// Cards laid for a tunnel that costs `extra` more, which `p` may pay or not.
    Dig { p: u8, route: u8, laid: Cards, extra: u8, shown: Vec<u8> },
    /// A tunnel not claimed after all.
    Failed { p: u8, route: u8, extra: u8, shown: Vec<u8> },
    /// Three locomotives face up.
    Replaced { p: u8 },
    LastCall { p: u8 },
    Pass { p: u8 },
}

#[derive(Clone)]
pub struct Seat {
    pub hand: Cards,
    /// Cards everyone knows it holds: taken face up and not spent since.
    pub seen: Cards,
    pub trains: u8,
    pub tickets: List<MAX_TICKETS>,
    pub offer: List<MAX_OFFER>,
    /// Tickets it refused, where they leave the game.
    pub gone: List<MAX_TICKETS>,
    /// Trains it still needs between any two cities.
    pub dist: Dist,
    pub path: u8,
    pub route_points: u8,
}

impl Seat {
    /// Trains it still needs to finish a ticket.
    pub fn left(&self, map: &Map, c: u8) -> u8 {
        let t = &map.tickets[c as usize];
        self.dist[t.a][t.b]
    }
}

#[derive(Clone)]
pub struct State {
    pub map: &'static Map,
    /// How many play; the seats after them are never used.
    pub n: usize,
    rng: Shuffler,
    pub deck: List<ALL_CARDS>,
    pub discard: Cards,
    pub market: List<MARKET>,
    all_seats: [Seat; MAX],
    pub owner: Owner,
    pub ticket_deck: List<MAX_TICKETS>,
    pub phase: Phase,
    pub turn: usize,
    /// Turns left once the last call has gone out.
    pub final_turns: Option<u8>,
    pub passes: u8,
    pub pending: Option<Pending>,
    /// Those of the last step, if anybody wants them.
    pub events: Option<Vec<Event>>,
}

/// May seat `p` still claim the route (cards and trains aside)? One track of a double route closes
/// the other at small tables; at larger ones, only for the seat that has it.
pub fn is_open(map: &Map, owner: &Owner, t: usize, p: usize, n: usize) -> bool {
    let both = n >= map.rules.both_from;
    owner[t] == NOBODY && map.routes[t].twin.is_none_or(|x| if both { owner[x] != p as u8 } else { owner[x] == NOBODY })
}

/// Trains seat `p` still needs between any two cities: its own routes are free, those
/// it can't claim any more are closed.
pub fn distances(map: &Map, owner: &Owner, p: usize, n: usize) -> Dist {
    let mut d = [[FAR; MAX_CITIES]; MAX_CITIES];
    for (t, r) in map.routes.iter().enumerate() {
        let cost = if owner[t] == p as u8 { 0 } else if is_open(map, owner, t, p, n) { r.len } else { FAR };
        let best = d[r.a][r.b].min(cost);
        d[r.a][r.b] = best;
        d[r.b][r.a] = best;
    }
    for (i, row) in d.iter_mut().enumerate() {
        row[i] = 0;
    }
    for k in 0..map.cities {
        let via = d[k];
        for row in &mut d {
            let to = row[k];
            if to < FAR {
                row.iter_mut().zip(&via).for_each(|(x, y)| *x = (*x).min(to + y)); // at most 98 + 99
            }
        }
    }
    d
}

pub struct Score {
    pub routes: i32,
    pub tickets: i32,
    pub missed: i32,
    pub path: i32,
    /// For the most finished tickets, or for those joined twice.
    pub bonus: i32,
    pub finished: i32,
    /// Finished tickets that are joined twice.
    pub tours: i32,
}

impl Score {
    pub fn total(&self) -> i32 {
        self.routes + self.tickets + self.missed + self.path + self.bonus
    }
}

impl State {
    pub fn deal(map: &'static Map, seed: u64, n: usize) -> Self {
        let mut rng = Shuffler::Python(Box::new(PyRandom::new(&format!("{}:{seed}", map.rules.game))));
        let mut deck = List::new();
        for (c, &n) in COPIES.iter().enumerate() {
            (0..n).for_each(|_| deck.push(c as u8));
        }
        rng.shuffle(&mut deck);
        let mut ticket_deck = List::new();
        (0..map.tickets.len() as u8).for_each(|c| ticket_deck.push(c));
        rng.shuffle(&mut ticket_deck);
        let owner = [NOBODY; MAX_ROUTES];
        let seat = Seat { hand: [0; N_CARDS], seen: [0; N_CARDS], trains: map.rules.trains, tickets: List::new(), offer: List::new(),
                          gone: List::new(), dist: distances(map, &owner, 0, n), path: 0, route_points: 0 };
        let mut s = State { map, n, rng, deck, discard: [0; N_CARDS], market: List::new(), all_seats: std::array::from_fn(|_| seat.clone()),
                            owner, ticket_deck, phase: Phase::Setup, turn: 0, final_turns: None, passes: 0, pending: None, events: None };
        for i in 0..START_CARDS * n {
            let c = s.deck.pop().expect("a card");
            s.all_seats[i % n].hand[c as usize] += 1;
        }
        s.refill();
        for p in 0..n {
            s.offer(p, map.rules.deal);
        }
        s
    }

    /// Those who play.
    pub fn seats(&self) -> &[Seat] {
        &self.all_seats[..self.n]
    }

    fn offer(&mut self, p: usize, n: usize) {
        for _ in 0..n {
            if let Some(c) = self.ticket_deck.pop() {
                self.all_seats[p].offer.push(c);
            }
        }
    }

    pub fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    pub fn acts(&self, p: usize) -> bool {
        match self.phase {
            Phase::Over => false,
            Phase::Setup => true,
            _ => p == self.turn,
        }
    }

    fn cards_to_draw(&self) -> bool {
        !self.deck.is_empty() || self.discard.iter().any(|&n| n > 0)
    }

    fn tell(&mut self, e: impl FnOnce() -> Event) {
        if let Some(list) = &mut self.events {
            list.push(e());
        }
    }

    /// Whether seat `p` can do each action; `m` is all false before.
    pub fn legal(&self, p: usize, m: &mut [bool]) {
        if !self.acts(p) {
            return;
        }
        let me = &self.all_seats[p];
        if matches!(self.phase, Phase::Setup | Phase::Choose) {
            let least = if self.phase == Phase::Setup { 2 } else { 1 };
            for k in 1..1u32 << me.offer.len() {
                m[KEEP + k as usize - 1] = k.count_ones() >= least;
            }
            return;
        }
        if let Some(x) = &self.pending {
            if self.phase == Phase::Pay {
                let mut above = 0; // the cards from this one on
                for c in (x.floor..N_CARDS).rev() {
                    above += me.hand[c];
                    m[self.map.pay() + c] = me.hand[c] > 0 && above >= x.owed;
                }
            } else {
                m[self.map.decline()] = true;
                for locos in 0..=x.extra {
                    let real = if x.color == LOCO { 0 } else { me.hand[x.color] };
                    m[self.map.extra() + locos as usize] = me.hand[LOCO] >= locos && real >= x.extra - locos;
                }
            }
            return;
        }
        let nordic = self.map.rules.nordic;
        m[DRAW_DECK] = self.cards_to_draw();
        for &c in self.market.iter() {
            m[DRAW_OPEN + c as usize] = c as usize != LOCO || nordic || self.phase == Phase::Turn;
        }
        if self.phase == Phase::Turn {
            m[DRAW_TICKETS] = !self.ticket_deck.is_empty();
            self.affordable(p, &mut m[self.map.build..]);
            if !m.contains(&true) {
                m[PASS] = true;
            }
        }
    }

    pub fn is_open(&self, t: usize, p: usize) -> bool {
        is_open(self.map, &self.owner, t, p, self.n)
    }

    /// Per way to build, whether seat `p` has the cards and trains for it and the route is open.
    pub fn affordable(&self, p: usize, out: &mut [bool]) {
        let (me, map) = (&self.all_seats[p], self.map);
        let mut open = [false; MAX_ROUTES];
        for (t, r) in map.routes.iter().enumerate() {
            open[t] = r.len <= me.trains && self.is_open(t, p);
        }
        let all = me.hand.iter().sum::<u8>();
        for (x, b) in out.iter_mut().zip(&map.builds) {
            *x = open[b.route] && me.hand[LOCO] >= b.locos && (b.real == 0 || me.hand[b.color] >= b.real)
                && (b.swaps == 0 || all - b.locos - b.real >= b.swaps * map.routes[b.route].swap);
        }
    }

    /// Everyone's choice at the start: legal actions, one for each seat.
    pub fn setup(&mut self, acts: &[usize]) {
        for (p, &a) in acts.iter().enumerate() {
            self.keep(p, a);
        }
        self.phase = Phase::Turn;
    }

    /// The turn's seat plays a legal action.
    pub fn play(&mut self, a: usize) {
        let (p, build) = (self.turn, self.map.build);
        if a != PASS {
            self.passes = 0;
        }
        if self.phase == Phase::Choose {
            self.keep(p, a);
            self.end_turn();
        } else if self.phase == Phase::Pay {
            self.lay(p, a - self.map.pay());
        } else if self.phase == Phase::Tunnel {
            match a.checked_sub(self.map.extra()) {
                Some(locos) => self.pay_extra(p, locos as u8),
                None => self.fail(p),
            }
        } else if a == DRAW_TICKETS {
            self.offer(p, OFFER);
            let n = self.all_seats[p].offer.len() as u8;
            self.tell(|| Event::Tickets { p: p as u8, n });
            self.phase = Phase::Choose;
        } else if a == PASS {
            self.passes += 1;
            self.tell(|| Event::Pass { p: p as u8 });
            self.end_turn();
        } else if a >= build {
            self.build(p, a - build);
        } else {
            self.draw(p, a);
        }
    }

    fn keep(&mut self, p: usize, a: usize) {
        let offer = std::mem::replace(&mut self.all_seats[p].offer, List::new());
        let (mut back, had) = (0, self.all_seats[p].tickets.len());
        for (i, &c) in offer.iter().enumerate() {
            if (a - KEEP + 1) >> i & 1 == 1 {
                self.all_seats[p].tickets.push(c);
            } else if self.map.rules.nordic {
                self.all_seats[p].gone.push(c);
            } else {
                self.ticket_deck.insert(back, c); // to the bottom
                back += 1;
            }
        }
        if self.events.is_some() {
            let kept = self.all_seats[p].tickets[had..].to_vec();
            self.tell(|| Event::Keep { p: p as u8, kept });
        }
    }

    fn draw(&mut self, p: usize, a: usize) {
        let first = self.phase == Phase::Turn;
        let c = if a == DRAW_DECK {
            self.pop()
        } else {
            let c = (a - DRAW_OPEN) as u8;
            let i = self.market.iter().position(|&x| x == c).expect("face up");
            self.market.remove(i);
            self.all_seats[p].seen[c as usize] += 1;
            c
        } as usize;
        self.all_seats[p].hand[c] += 1;
        self.tell(|| Event::Draw { p: p as u8, open: a != DRAW_DECK, card: c as u8 });
        self.refill();
        let nordic = self.map.rules.nordic;
        if first && (a == DRAW_DECK || c != LOCO || nordic)
            && (self.cards_to_draw() || self.market.iter().any(|&x| x as usize != LOCO || nordic))
        {
            self.phase = Phase::Second;
            return;
        }
        self.end_turn();
    }

    /// Lay the cards for a route. Often that claims it; if not, `pending` says what is left to do.
    fn build(&mut self, p: usize, i: usize) {
        let b = &self.map.builds[i];
        let mut x = Pending { route: b.route, color: b.color, laid: [0; N_CARDS], owed: b.swaps * self.map.routes[b.route].swap,
                              floor: 0, shown: List::new(), extra: 0 };
        self.spend(p, b.color, b.real, &mut x);
        self.spend(p, LOCO, b.locos, &mut x);
        self.pending = Some(x);
        self.go_on(p);
    }

    /// Cards from the hand to the table.
    fn spend(&mut self, p: usize, c: usize, n: u8, x: &mut Pending) {
        let me = &mut self.all_seats[p];
        me.hand[c] -= n;
        me.seen[c] = me.seen[c].saturating_sub(n);
        x.laid[c] += n;
    }

    /// One more card that stands in for another.
    fn lay(&mut self, p: usize, c: usize) {
        let mut x = self.pending.take().expect("a route");
        self.spend(p, c, 1, &mut x);
        x.owed -= 1;
        x.floor = c;
        self.pending = Some(x);
        self.go_on(p);
    }

    /// After cards were laid: choose more, turn over cards for a tunnel, or claim the route.
    fn go_on(&mut self, p: usize) {
        let mut x = self.pending.take().expect("a route");
        if x.owed > 0 {
            let rest = &self.all_seats[p].hand[x.floor..];
            if rest.iter().sum::<u8>() > x.owed && rest.iter().filter(|&&n| n > 0).count() > 1 {
                (self.phase, self.pending) = (Phase::Pay, Some(x));
                return;
            }
            for c in x.floor..N_CARDS {        // no choice
                let n = self.all_seats[p].hand[c].min(x.owed);
                self.spend(p, c, n, &mut x);
                x.owed -= n;
            }
        }
        if self.map.routes[x.route].tunnel {
            // with fewer than three cards left in the game, as many as there are
            while x.shown.len() < TUNNEL_CARDS && self.cards_to_draw() {
                let c = self.pop();
                x.shown.push(c);
            }
            x.extra = x.shown.iter().filter(|&&c| c as usize == x.color || c as usize == LOCO).count() as u8;
            self.pending = Some(x);
            let hand = &self.all_seats[p].hand;
            let real = if x.color == LOCO { 0 } else { hand[x.color] };
            if x.extra > real + hand[LOCO] {
                self.fail(p);
            } else if x.extra > 0 {
                self.phase = Phase::Tunnel;
                self.tell(|| Event::Dig { p: p as u8, route: x.route as u8, laid: x.laid, extra: x.extra, shown: x.shown.to_vec() });
            } else {
                self.claim(p);
            }
            return;
        }
        self.pending = Some(x);
        self.claim(p);
    }

    fn pay_extra(&mut self, p: usize, locos: u8) {
        let mut x = self.pending.take().expect("a tunnel");
        self.spend(p, LOCO, locos, &mut x);
        if x.color != LOCO {
            self.spend(p, x.color, x.extra - locos, &mut x);
        }
        self.pending = Some(x);
        self.claim(p);
    }

    /// The tunnel costs too much: the cards go back to the hand, where everyone has now seen them.
    fn fail(&mut self, p: usize) {
        let x = self.pending.take().expect("a tunnel");
        let me = &mut self.all_seats[p];
        for c in 0..N_CARDS {
            me.hand[c] += x.laid[c];
            me.seen[c] += x.laid[c];
        }
        x.shown.iter().for_each(|&c| self.discard[c as usize] += 1);
        self.tell(|| Event::Failed { p: p as u8, route: x.route as u8, extra: x.extra, shown: x.shown.to_vec() });
        self.refill();
        self.end_turn();
    }

    fn claim(&mut self, p: usize) {
        let x = self.pending.take().expect("a route");
        self.discard.iter_mut().zip(x.laid).for_each(|(d, n)| *d += n);
        x.shown.iter().for_each(|&c| self.discard[c as usize] += 1);
        let map = self.map;
        let open = |s: &Seat| s.tickets.iter().copied().filter(|&c| s.left(map, c) > 0).collect::<Vec<u8>>();
        let before = if self.events.is_some() { open(&self.all_seats[p]) } else { Vec::new() };
        let r: &Route = &map.routes[x.route];
        self.owner[x.route] = p as u8;
        let me = &mut self.all_seats[p];
        me.trains -= r.len;
        me.route_points += ROUTE_POINTS[r.len as usize];
        me.path = longest(map, &self.owner, p);
        for (q, s) in self.all_seats[..self.n].iter_mut().enumerate() {
            s.dist = distances(map, &self.owner, q, self.n);
        }
        if self.events.is_some() {
            let done = before.into_iter().filter(|&c| self.all_seats[p].left(map, c) == 0).collect();
            self.tell(|| Event::Build { p: p as u8, route: x.route as u8, color: x.color as u8, paid: x.laid, extra: x.extra,
                                        shown: x.shown.to_vec(), done });
        }
        self.refill();
        self.end_turn();
    }

    fn end_turn(&mut self) {
        let p = self.turn;
        if let Some(n) = &mut self.final_turns {
            *n -= 1;
        } else if self.all_seats[p].trains <= LAST_CALL {
            self.final_turns = Some(self.n as u8);
            self.tell(|| Event::LastCall { p: p as u8 });
        }
        if self.final_turns == Some(0) || self.passes as usize >= self.n {
            self.phase = Phase::Over;
            return;
        }
        self.phase = Phase::Turn;
        self.turn = (p + 1) % self.n;
    }

    fn pop(&mut self) -> u8 {
        self.restock();
        self.deck.pop().expect("a card")
    }

    /// An empty deck: the discards are shuffled into a new one.
    fn restock(&mut self) {
        if self.deck.is_empty() && self.discard.iter().any(|&n| n > 0) {
            for (c, n) in std::mem::take(&mut self.discard).into_iter().enumerate() {
                (0..n).for_each(|_| self.deck.push(c as u8));
            }
            self.rng.shuffle(&mut self.deck);
        }
    }

    /// Five cards face up, and a new deck at once if that (or a draw) took the last card.
    fn refill(&mut self) {
        self.fill_market();
        self.restock();
    }

    fn fill_market(&mut self) {
        loop {
            while self.market.len() < MARKET && self.cards_to_draw() {
                let c = self.pop();
                self.market.push(c);
            }
            let locos = |v: &[u8]| v.iter().filter(|&&c| c as usize == LOCO).count();
            if self.map.rules.nordic || locos(&self.market) < MARKET_LOCOS {
                return;
            }
            let rest = self.deck.len() - locos(&self.deck) + self.market.len() - locos(&self.market)
                + self.discard[..N_COLORS].iter().map(|&n| n as usize).sum::<usize>();
            if rest < MARKET - MARKET_LOCOS + 1 {
                return;
            }
            while let Some(c) = self.market.pop() {
                self.discard[c as usize] += 1;
            }
            let p = self.turn as u8;
            self.tell(|| Event::Replaced { p });
        }
    }

    /// Deal everything seat `p` can't see again: the cards the others drew from the deck,
    /// the deck, the tickets they have or refused, and the order of the tickets left. With `hint` above 0 their
    /// tickets fit their routes: the odds of one are exp(hint * the share of its way built).
    pub fn redeal(&mut self, p: usize, seed: u64, hint: f64) {
        let mut rng = Rng(seed);
        let mut unseen = [0; MAX];
        for (q, s) in self.all_seats[..self.n].iter_mut().enumerate() {
            if q != p {
                for c in 0..N_CARDS {
                    let n = s.hand[c] - s.seen[c];
                    unseen[q] += n;
                    (0..n).for_each(|_| self.deck.push(c as u8));
                }
                s.hand = s.seen;
                for list in [&s.tickets[..], &s.offer[..], &s.gone[..]] {
                    list.iter().for_each(|&c| self.ticket_deck.push(c));
                }
            }
        }
        rng.shuffle(&mut self.deck);
        rng.shuffle(&mut self.ticket_deck);
        let fresh = if hint > 0.0 { distances(self.map, &[NOBODY; MAX_ROUTES], p, self.n) } else { [[0; MAX_CITIES]; MAX_CITIES] };
        for (q, s) in self.all_seats[..self.n].iter_mut().enumerate() {
            if q != p {
                for _ in 0..unseen[q] {
                    s.hand[self.deck.pop().expect("a card") as usize] += 1;
                }
                if hint > 0.0 {
                    for x in s.tickets.iter_mut() {
                        // the largest of (progress + noise) picks with odds of exp(hint * progress)
                        let best = (0..self.ticket_deck.len()).map(|i| {
                            let t = &self.map.tickets[self.ticket_deck[i] as usize];
                            let left = (s.dist[t.a][t.b] as f64 / fresh[t.a][t.b] as f64).min(1.0);
                            let u = ((rng.next() >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
                            (hint * (1.0 - left) - (-u.ln()).ln(), i)
                        }).max_by(|a, b| a.0.total_cmp(&b.0)).expect("a ticket").1;
                        let last = self.ticket_deck.len() - 1;
                        self.ticket_deck.swap(best, last);
                        *x = self.ticket_deck.pop().expect("a ticket");
                    }
                }
                let drawn = if hint > 0.0 { s.tickets.len() } else { 0 };
                for x in s.tickets.iter_mut().chain(s.offer.iter_mut()).chain(s.gone.iter_mut()).skip(drawn) {
                    *x = self.ticket_deck.pop().expect("a ticket");
                }
            }
        }
        self.rng = Shuffler::Fast(rng);
    }

    /// Whether a ticket's cities are joined by two ways of seat `p`'s own that share no route.
    pub fn toured(&self, p: usize, c: u8) -> bool {
        let t = &self.map.tickets[c as usize];
        two_ways(self.map, t.a, t.b, |r| (self.owner[r] == p as u8).then_some(0)).is_some()
    }

    /// Per seat, as if the game ended now.
    pub fn scores(&self) -> Vec<Score> {
        let rules = &self.map.rules;
        let best = self.seats().iter().map(|s| s.path).max().unwrap();
        let mut out: Vec<Score> = self.seats().iter().enumerate().map(|(p, s)| {
            let mut out = Score { routes: s.route_points as i32, tickets: 0, missed: 0, finished: 0, bonus: 0, tours: 0,
                                  path: if s.path > 0 && s.path == best { rules.path_bonus } else { 0 } };
            for &c in s.tickets.iter() {
                let points = self.map.tickets[c as usize].points as i32;
                if s.left(self.map, c) == 0 {
                    out.tickets += points;
                    out.finished += 1;
                    out.tours += (rules.tours && self.toured(p, c)) as i32;
                } else {
                    out.missed -= points;
                }
            }
            out.bonus = TOUR_POINTS[(out.tours as usize).min(TOUR_POINTS.len() - 1)];
            out
        }).collect();
        let most = out.iter().map(|x| x.finished).max().unwrap();
        out.iter_mut().filter(|x| x.finished == most && most > 0).for_each(|x| x.bonus += rules.ticket_bonus);
        out
    }

    /// +1 / 0 / -1 by place (shared places share), plus `coef * clip(own - best other)`.
    pub fn rewards(&self, coef: f64, clip: f64) -> Vec<f32> {
        let scores = self.scores();
        let keys: Vec<_> = scores.iter().map(|s| (s.total(), s.finished, s.path)).collect();
        (0..self.n).map(|p| {
            let (mut place, mut best) = (0i32, i32::MIN);
            for q in (0..self.n).filter(|&q| q != p) {
                place += (keys[p] > keys[q]) as i32 - (keys[p] < keys[q]) as i32;
                best = best.max(keys[q].0);
            }
            let margin = coef * ((keys[p].0 - best) as f64).clamp(-clip, clip);
            place as f32 / (self.n - 1) as f32 + margin as f32
        }).collect()
    }
}
