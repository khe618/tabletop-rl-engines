//! The rules of Five Tribes: The Djinns of Naqala, the base game with Fakirs, for 2 to 4 players.
//!
//! - The 30 tiles lie in 5 rows of 6 with 3 random meeples on each. Everyone has 50 gold and 8 camels; with two
//!   players 11 camels and two turn markers, so both play twice a round.
//! - A round starts with bids for the turn order, in the order in which the markers played last. A spot costs 0, 1, 3, 5, 8, 12
//!   or 18 gold and holds one marker, 0 up to three; whoever bids 0 last plays first of those. The highest spot
//!   plays first.
//! - A turn: take all meeples of a tile and drop them one by one, each on a tile beside the last one (not diagonally),
//!   never turning straight back. The last must go to a tile that already had a meeple of its color before the
//!   move. Take it and all of its color from there; if no meeple is left and there is no camel, the tile is yours.
//! - Then the tribe acts. Viziers and Elders are kept. Merchants bring as many cards from the start of the row. Builders bring
//!   gold: their number, and 1 for every Fakir discarded, times the blue tiles among the nine around and including
//!   the last. Assassins kill one meeple at most as many steps away as there are Assassins and discarded Fakirs, or a Vizier or
//!   Elder that an opponent keeps; a tile emptied that way is yours too.
//! - Then the tile acts. An Oasis gets a Palm Tree and a Village a Palace, no matter whose it is. The markets sell cards (3
//!   gold for one of the first three, 6 for two of the first six) and a Sacred Place a Djinn (2 Elders, or an Elder and
//!   a Fakir), if one likes.
//! - Djinn powers that cost something work once a turn, at any point of their owner's turn where there is
//!   something to decide.
//! - At the end of a turn suits of different Merchandise can be sold.
//! - The round in which someone places their last camel is the last, and so is the one in which nobody can move any more.
//!
//! What the rulebook and the designer's answers leave open is settled so (docs/five-tribes-rulings.md has the
//! sources): a kill that would cost Fakirs is never forced; Kandicha's owner gets for a killed Builder
//! what it would have earned where it stood; Ba'al pays nothing for his own arrival; and a player with neither gold nor
//! goods left, when all spots for 0 are taken, gets the next one for what they have.
//!
//! The state is plain numbers, so a copy is cheap. Piles are kept as counts: what comes up is drawn when it is
//! needed. The only secrets are the generator that draws and the cards somebody took from the pile unseen (`Seat::secret`).

use crate::data::*;
use crate::rng::Rng;

pub const MAX_SEATS: usize = 4;
pub const NONE: u8 = 255;
/// Several times as many as in any real game.
pub const MAX_ROUNDS: u8 = 60;

/// Take the meeples of a tile, end on another, and collect a color there: `GOAL + (start * 30 + end) * 5 + color`.
pub const GOAL: usize = 0;
/// Drop a meeple of a color on the tile in a direction: `DROP + color * 4 + direction`.
pub const DROP: usize = GOAL + TILES * TILES * COLOURS;
/// Kill a meeple: `TARGET + tile * 5 + color`.
pub const TARGET: usize = DROP + COLOURS * 4;
/// Kill what an opponent keeps: `RIVAL + (seats after one's own - 1) * 2`, and 1 more for an Elder.
pub const RIVAL: usize = TARGET + TILES * COLOURS;
/// Discard so many Fakirs for the Builders.
pub const FAKIRS: usize = RIVAL + 2 * (MAX_SEATS - 1);
pub const MAX_FAKIRS: usize = CARD_COUNTS[FAKIR] as usize;
/// A tile for a Djinn's power.
pub const PICK: usize = FAKIRS + MAX_FAKIRS + 1;
/// Take a card of this kind from the row.
pub const TAKE: usize = PICK + TILES;
/// Take a Djinn from the row: `BUY + place * 2`, and 1 more to pay with a Fakir.
pub const BUY: usize = TAKE + CARDS;
/// Sibittis: keep this one of the three.
pub const KEEP: usize = BUY + 6;
/// Use a Djinn: `POWER + djinn * 2`, and 1 more to pay (the last part) with a Fakir.
pub const POWER: usize = KEEP + 3;
/// Put a card of this kind into the suit to sell.
pub const SELL: usize = POWER + 2 * DJINNS;
/// Bid for this spot; 0 stands for all three that cost nothing.
pub const BID: usize = SELL + GOODS;
/// Go on: no (more) of this.
pub const DONE: usize = BID + SPOTS.len();
pub const N_ACTIONS: usize = DONE + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Phase {
    Bid,
    /// Choose which meeples to move, and where to.
    Move,
    /// Drop them on the way.
    Drop,
    /// How many Fakirs help the Builders?
    Build,
    Kill,
    /// A Palm Tree or Palace is about to be placed: here, or elsewhere with Lamia or Hagis?
    Place,
    /// Where should a Djinn act?
    Pick,
    Market,
    Sacred,
    /// Which of Sibittis's three?
    Keep,
    End,
    /// Putting a suit together.
    Suit,
    Over,
}

pub const PHASES: [Phase; 13] = [
    Phase::Bid, Phase::Move, Phase::Drop, Phase::Build, Phase::Kill, Phase::Place, Phase::Pick, Phase::Market, Phase::Sacred,
    Phase::Keep, Phase::End, Phase::Suit, Phase::Over,
];
pub const PHASE_NAMES: [&str; 13] =
    ["bid", "move", "drop", "build", "kill", "place", "pick", "market", "sacred", "keep", "end", "suit", "over"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub kind: Kind,
    pub points: u8,
    pub meeples: [u8; COLOURS],
    /// Whose camel is there.
    pub camel: u8,
    pub palms: u8,
    pub palaces: u8,
}

impl Tile {
    pub fn count(&self) -> usize {
        self.meeples.iter().map(|&n| n as usize).sum()
    }

    fn bare(&self) -> bool {
        self.camel == NONE && self.palms == 0 && self.palaces == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    pub gold: u16,
    pub camels: u8,
    pub viziers: u8,
    pub elders: u8,
    pub cards: [u8; CARDS],
    /// Those of `cards` that nobody else has seen.
    pub secret: [u8; CARDS],
    pub djinns: u32,
}

impl Seat {
    pub fn has(&self, djinn: usize) -> bool {
        self.djinns >> djinn & 1 == 1
    }

    fn spend(&mut self, card: usize) {
        self.cards[card] -= 1;
        self.secret[card] = self.secret[card].min(self.cards[card]);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Points {
    pub gold: i32,
    pub viziers: i32,
    pub elders: i32,
    pub djinns: i32,
    pub palms: i32,
    pub palaces: i32,
    pub tiles: i32,
    pub goods: i32,
}

impl Points {
    pub fn total(&self) -> i32 {
        self.gold + self.viziers + self.elders + self.djinns + self.palms + self.palaces + self.tiles + self.goods
    }
}

/// What happened, for whoever shows the game: a kind, the seat, and numbers with names.
pub type Log<'a> = &'a mut dyn FnMut(&'static str, usize, &[(&'static str, i64)]);

/// For those who don't want to know.
pub fn quiet(_: &'static str, _: usize, _: &[(&'static str, i64)]) {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub n: usize,
    pub tiles: [Tile; TILES],
    pub bag: [u8; COLOURS],
    pub seats: [Seat; MAX_SEATS],
    /// The face-up Resource cards, from the start of the row.
    pub row: [u8; 9],
    pub row_n: u8,
    pub pile: [u8; CARDS],
    pub discard: [u8; CARDS],
    /// The face-up Djinns.
    pub djinns: [u8; 3],
    pub djinn_pile: u32,
    pub djinn_discard: u32,
    /// Whose turn marker is where on the Bid Order track; those before `bidder` have bid.
    pub order: [u8; MAX_SEATS],
    pub bidder: u8,
    /// Whose marker is on which spot of the Turn Order track.
    pub track: [u8; SPOTS.len()],
    /// The next round's Bid Order track.
    pub next: [u8; MAX_SEATS],
    pub next_n: u8,
    pub phase: Phase,
    /// The phase that a Djinn's power or the placing of a Palm Tree interrupts.
    back: Phase,
    pub turn: usize,
    /// Djinns whose power has been used this turn.
    pub used: u32,
    /// Spots that Kumarbi takes off this bid's price.
    pub cut: u8,
    pub doubled: bool,
    /// The meeples on the way, where the last was dropped, and where it came from (4: nowhere).
    pub hand: [u8; COLOURS],
    pub here: u8,
    ban: u8,
    pub origin: u8,
    pub goal: u8,
    pub colour: u8,
    /// How many were collected.
    pub got: u8,
    /// Kills to come, and where or whom the first one hit (a tile, or `TILES` + seat).
    pub kills: u8,
    pub victim: u8,
    /// The tile that gets a Palm Tree or Palace.
    pub site: u8,
    pub palace: bool,
    /// The Djinn that a tile is picked for.
    pub pick: u8,
    /// Cards still to take in a market, and whether they are paid for.
    pub takes: u8,
    pub paid: bool,
    pub offer: [u8; 3],
    pub suit: u16,
    /// Someone has placed their last camel.
    pub last: bool,
    /// Someone couldn't move.
    pub stuck: bool,
    pub round: u8,
    /// Goes up with every draw, so that a search sees that chance had a part.
    pub draws: u16,
    rng: Rng,
}

/// The numbers of the bits that are set.
pub fn bits(mut x: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (x != 0).then(|| {
            let i = x.trailing_zeros() as usize;
            x &= x - 1;
            i
        })
    })
}

/// The best that these cards bring as suits, with `wild` cards that count as any kind.
pub fn goods_value(cards: &[u8; CARDS], wild: usize) -> i32 {
    // The largest suits first: each further card of a suit brings at least as much as the one before.
    let mut sizes = [0usize; 24];
    let mut n = 0;
    while cards[..GOODS].iter().any(|&c| c as usize > n) {
        sizes[n] = cards[..GOODS].iter().filter(|&&c| c as usize > n).count();
        n += 1;
    }
    let mut left = wild;
    for s in sizes.iter_mut() {
        let more = left.min(GOODS - *s);
        *s += more;
        left -= more;
    }
    sizes.iter().map(|&s| i32::from(SUIT[s])).sum()
}

impl State {
    pub fn new(n: usize, seed: u64) -> Self {
        assert!((2..=MAX_SEATS).contains(&n));
        let mut rng = Rng(seed);
        let mut set = Vec::new();
        for (kind, points, count) in TILE_SET {
            set.extend(std::iter::repeat_n(Tile { kind, points, meeples: [0; COLOURS], camel: NONE, palms: 0, palaces: 0 }, count));
        }
        rng.shuffle(&mut set);
        let markers = if n == 2 { 4 } else { n };
        let mut order: Vec<u8> = (0..markers).map(|i| (i % n) as u8).collect();
        rng.shuffle(&mut order);
        order.resize(MAX_SEATS, NONE);
        let seat = Seat {
            gold: START_GOLD, camels: if n == 2 { 11 } else { 8 }, viziers: 0, elders: 0, cards: [0; CARDS], secret: [0; CARDS], djinns: 0,
        };
        let mut s = State {
            n,
            tiles: set.try_into().expect("30 tiles"),
            bag: MEEPLES,
            seats: [seat; MAX_SEATS],
            row: [NONE; 9],
            row_n: 0,
            pile: CARD_COUNTS,
            discard: [0; CARDS],
            djinns: [NONE; 3],
            djinn_pile: (1 << DJINNS) - 1,
            djinn_discard: 0,
            order: order.try_into().expect("four places"),
            bidder: 0,
            track: [NONE; SPOTS.len()],
            next: [NONE; MAX_SEATS],
            next_n: 0,
            phase: Phase::Bid,
            back: Phase::End,
            turn: 0,
            used: 0,
            cut: 0,
            doubled: false,
            hand: [0; COLOURS],
            here: NONE,
            ban: 4,
            origin: NONE,
            goal: NONE,
            colour: NONE,
            got: 0,
            kills: 0,
            victim: NONE,
            site: NONE,
            palace: false,
            pick: NONE,
            takes: 0,
            paid: false,
            offer: [NONE; 3],
            suit: 0,
            last: false,
            stuck: false,
            round: 1,
            draws: 0,
            rng,
        };
        for t in 0..TILES {
            for _ in 0..3 {
                let c = s.draw_meeple().expect("90 meeples");
                s.tiles[t].meeples[c] += 1;
            }
        }
        s.refill();
        s.turn = s.order[0] as usize;
        s
    }

    pub fn markers(&self) -> usize {
        if self.n == 2 { 4 } else { self.n }
    }

    pub fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    // ---- chance

    fn draw(&mut self, counts: &[u8]) -> Option<usize> {
        let all: usize = counts.iter().map(|&n| n as usize).sum();
        if all == 0 {
            return None;
        }
        self.draws = self.draws.wrapping_add(1);
        let mut k = self.rng.below(all);
        for (i, &n) in counts.iter().enumerate() {
            if k < n as usize {
                return Some(i);
            }
            k -= n as usize;
        }
        unreachable!()
    }

    fn draw_meeple(&mut self) -> Option<usize> {
        let c = self.draw(&{ self.bag })?;
        self.bag[c] -= 1;
        Some(c)
    }

    fn draw_card(&mut self) -> Option<usize> {
        if self.pile == [0; CARDS] {
            self.pile = std::mem::take(&mut self.discard);
        }
        let c = self.draw(&{ self.pile })?;
        self.pile[c] -= 1;
        Some(c)
    }

    fn draw_djinn(&mut self) -> Option<u8> {
        if self.djinn_pile == 0 {
            self.djinn_pile = std::mem::take(&mut self.djinn_discard);
        }
        let n = self.djinn_pile.count_ones() as usize;
        if n == 0 {
            return None;
        }
        self.draws = self.draws.wrapping_add(1);
        let k = self.rng.below(n);
        let d = bits(self.djinn_pile).nth(k).expect("a Djinn");
        self.djinn_pile &= !(1 << d);
        Some(d as u8)
    }

    fn refill(&mut self) {
        while self.row_n < 9 {
            let Some(c) = self.draw_card() else { break };
            self.row[self.row_n as usize] = c as u8;
            self.row_n += 1;
        }
        let mut up: Vec<u8> = self.djinns.iter().copied().filter(|&d| d != NONE).collect();
        while up.len() < 3 {
            let Some(d) = self.draw_djinn() else { break };
            up.push(d);
        }
        up.resize(3, NONE);
        self.djinns = up.try_into().expect("three places");
    }

    /// Everything that `seat` can't know, drawn anew: what comes up, and what others took unseen.
    pub fn redeal(&mut self, seat: usize, rng: &mut Rng) {
        self.rng = Rng(rng.next());
        let mut had = [0; MAX_SEATS];
        for p in (0..self.n).filter(|&p| p != seat) {
            for c in 0..CARDS {
                let n = std::mem::take(&mut self.seats[p].secret[c]);
                self.seats[p].cards[c] -= n;
                self.pile[c] += n;
                had[p] += n;
            }
        }
        // only now that all of them are back: nobody is more likely to get their own again
        for p in 0..self.n {
            for _ in 0..had[p] {
                let c = self.draw(&{ self.pile }).expect("as many as were put back");
                self.pile[c] -= 1;
                self.seats[p].secret[c] += 1;
                self.seats[p].cards[c] += 1;
            }
        }
        // Sibittis's three are for the seat to act alone, but they show only in its own decision
    }

    pub fn reseed(&mut self, seed: u64) {
        self.rng = Rng(seed);
    }

    /// Tells the outcomes of chance apart.
    pub fn outcome(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |x: u64| h = (h ^ x).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
        self.row.iter().chain(&self.djinns).chain(&self.offer).chain(&self.bag).chain(&self.pile).for_each(|&x| add(x.into()));
        self.seats[..self.n].iter().for_each(|s| s.cards.iter().for_each(|&x| add(x.into())));
        self.tiles.iter().for_each(|t| t.meeples.iter().for_each(|&x| add(x.into())));
        h
    }

    // ---- what counts

    /// Blue tiles among the up to nine around and including this one.
    pub fn blue_around(&self, t: usize) -> usize {
        bits(AROUND[t] | 1 << t).filter(|&x| self.tiles[x].kind.is_blue()).count()
    }

    pub fn points(&self, p: usize) -> Points {
        let s = &self.seats[p];
        let mut x = Points { gold: s.gold.into(), ..Default::default() };
        let fewer = self.seats[..self.n].iter().filter(|q| q.viziers < s.viziers).count() as i32;
        x.viziers = i32::from(s.viziers) * if s.has(JAFAAR) { 3 } else { 1 } + 10 * fewer;
        x.elders = i32::from(s.elders) * if s.has(SHAMHAT) { 4 } else { 2 };
        x.djinns = bits(s.djinns).map(|d| i32::from(DJINN[d].1)).sum();
        for t in self.tiles.iter().filter(|t| t.camel as usize == p) {
            x.tiles += i32::from(t.points);
            x.palms += i32::from(t.palms) * if s.has(HAURVATAT) { 5 } else { 3 };
            x.palaces += i32::from(t.palaces) * 5;
        }
        x.goods = goods_value(&s.cards, if s.has(AL_AMIN) { s.cards[FAKIR] as usize / 2 } else { 0 });
        x
    }

    /// From +1 for the best to -1 for the last, by how many are above and below, and a little for the
    /// distance to the average of the others; what one gains the others lose.
    pub fn rewards(&self, coef: f32, clip: f32) -> [f32; MAX_SEATS] {
        let total: Vec<i32> = (0..self.n).map(|p| self.points(p).total()).collect();
        std::array::from_fn(|p| {
            if p >= self.n {
                return 0.0;
            }
            let above = total.iter().filter(|&&x| x > total[p]).count() as f32;
            let below = total.iter().filter(|&&x| x < total[p]).count() as f32;
            let others = (total.iter().sum::<i32>() - total[p]) as f32 / (self.n - 1) as f32;
            (below - above) / (self.n - 1) as f32 + coef * (total[p] as f32 - others).clamp(-clip, clip)
        })
    }

    /// Everyone's share of the win: 1, split among those who tie.
    pub fn shares(&self) -> [f32; MAX_SEATS] {
        let total: Vec<i32> = (0..self.n).map(|p| self.points(p).total()).collect();
        let best = *total.iter().max().expect("players");
        let n = total.iter().filter(|&&x| x == best).count() as f32;
        std::array::from_fn(|p| if p < self.n && total[p] == best { 1.0 / n } else { 0.0 })
    }

    // ---- what is allowed

    fn me(&self) -> &Seat {
        &self.seats[self.turn]
    }

    fn holding(&self) -> [u32; COLOURS] {
        let mut out = [0; COLOURS];
        for (i, t) in self.tiles.iter().enumerate() {
            (0..COLOURS).filter(|&c| t.meeples[c] > 0).for_each(|c| out[c] |= 1 << i);
        }
        out
    }

    /// Every (start, end, color) that a move can have.
    pub fn each_goal(&self, mut f: impl FnMut(usize, usize, usize)) {
        if self.stuck {
            return;
        }
        let holding = self.holding();
        for (i, t) in self.tiles.iter().enumerate() {
            let k = t.count();
            if k == 0 {
                continue;
            }
            let ends = reach(i, 4, k) & !(1 << i);
            for c in (0..COLOURS).filter(|&c| t.meeples[c] > 0) {
                bits(ends & holding[c]).for_each(|e| f(i, e, c));
            }
        }
    }

    pub fn can_move(&self) -> bool {
        if self.stuck {
            return false;
        }
        let holding = self.holding();
        self.tiles.iter().enumerate().any(|(i, t)| {
            let k = t.count();
            k > 0 && {
                let ends = reach(i, 4, k) & !(1 << i);
                (0..COLOURS).any(|c| t.meeples[c] > 0 && ends & holding[c] != 0)
            }
        })
    }

    fn payable(&self, cost: Cost, fakir: bool) -> bool {
        let (e, f) = (self.me().elders, self.me().cards[FAKIR]);
        match (cost, fakir) {
            (Cost::Free, _) => false,
            (Cost::One, false) => e >= 1,
            (Cost::One, true) => f >= 1,
            (Cost::Two, false) => e >= 2,
            (Cost::Two, true) => e >= 1 && f >= 1,
            (Cost::Fakir | Cost::Fakirs, x) => x && f >= 1,
        }
    }

    /// The tiles that a Djinn's power can be used on.
    pub fn sites(&self, djinn: usize) -> u32 {
        let on = |f: &dyn Fn(&Tile) -> bool| (0..TILES).filter(|&t| f(&self.tiles[t])).fold(0u32, |a, t| a | 1 << t);
        let camel = self.me().camels > 0;
        match djinn {
            ANUN_NAK if self.bag.iter().sum::<u8>() >= 3 => on(&|t| t.bare() && t.count() == 0),
            LETA if camel => on(&|t| t.bare() && t.count() == 0),
            UTUG if camel => on(&|t| t.bare() && t.count() > 0),
            BOURAQ if self.palaces_left() > 0 => on(&|t| t.kind == Kind::Village),
            ENKI if self.palms_left() > 0 => on(&|t| t.kind == Kind::Oasis),
            LAMIA | HAGIS if self.site != NONE => AROUND[self.site as usize],
            _ => 0,
        }
    }

    pub fn palms_left(&self) -> u8 {
        PALMS - self.tiles.iter().map(|t| t.palms).sum::<u8>()
    }

    pub fn palaces_left(&self) -> u8 {
        PALACES - self.tiles.iter().map(|t| t.palaces).sum::<u8>()
    }

    /// Can the power be used now, whatever it costs?
    fn ready(&self, d: usize) -> bool {
        if !self.me().has(d) || d != KUMARBI && self.used >> d & 1 == 1 {
            return false;
        }
        let pause = match self.phase {
            Phase::Move | Phase::Build | Phase::Sacred | Phase::End => true,
            Phase::Kill => self.kills == 1,
            Phase::Market => !self.paid,
            _ => false,
        };
        match d {
            ANUN_NAK | BOURAQ | ENKI | LETA | UTUG => pause && self.sites(d) != 0,
            SIBITTIS => pause && self.djinn_pile | self.djinn_discard != 0,
            SLOAR => pause, // the Fakir that pays for it may be all that there is to draw
            ECHIDNA => self.phase == Phase::Build,
            IBLIS => self.phase == Phase::Kill && self.kills == 1 && self.has_victims(2),
            LAMIA => self.phase == Phase::Place && !self.palace,
            HAGIS => self.phase == Phase::Place && self.palace,
            KUMARBI => self.phase == Phase::Bid && self.any_bid(self.cut as usize + 1),
            _ => false,
        }
    }

    fn each_power(&self, f: &mut impl FnMut(usize)) {
        if self.me().djinns == 0 {
            return;
        }
        for d in bits(self.me().djinns) {
            let cost = DJINN[d].2;
            if cost == Cost::Free || !(self.payable(cost, false) || self.payable(cost, true)) || !self.ready(d) {
                continue;
            }
            (0..2).filter(|&x| self.payable(cost, x == 1)).for_each(|x| f(POWER + 2 * d + x));
        }
    }

    /// Fakirs that a kill on this tile takes.
    pub fn fakirs_for(&self, t: usize) -> usize {
        distance(self.goal as usize, t).saturating_sub(self.got as usize)
    }

    /// Every kill of the seat to act, with the Fakirs it takes; `at_least` meeples must be where it happens.
    fn each_kill(&self, at_least: usize, mut f: impl FnMut(usize, usize)) {
        let (me, f_left) = (self.turn, self.me().cards[FAKIR] as usize);
        for (i, t) in self.tiles.iter().enumerate() {
            let cost = if self.victim == NONE { self.fakirs_for(i) } else { 0 };
            if cost > f_left || t.count() < at_least || self.victim != NONE && self.victim as usize != i {
                continue;
            }
            (0..COLOURS).filter(|&c| t.meeples[c] > 0).for_each(|c| f(TARGET + i * COLOURS + c, cost));
        }
        for k in 1..self.n {
            let q = (me + k) % self.n;
            let s = &self.seats[q];
            if s.has(BOAZ) || ((s.viziers + s.elders) as usize) < at_least || self.victim != NONE && self.victim as usize != TILES + q {
                continue;
            }
            [s.viziers, s.elders].iter().enumerate().filter(|(_, &n)| n > 0).for_each(|(w, _)| f(RIVAL + 2 * (k - 1) + w, 0));
        }
    }

    fn has_victims(&self, at_least: usize) -> bool {
        let mut any = false;
        self.each_kill(at_least, |_, _| any = true);
        any
    }

    /// The price of a spot with so many Fakirs for Kumarbi.
    pub fn price(&self, spot: usize, cut: usize) -> u16 {
        SPOTS[spot.saturating_sub(cut)]
    }

    /// Spots that can be bid for: free ones that are worth the Fakirs spent on Kumarbi.
    fn each_bid(&self, cut: usize, mut f: impl FnMut(usize)) {
        if cut == 0 && self.track[0] == NONE {
            f(BID);
        }
        for i in ZEROS..SPOTS.len() {
            if self.track[i] == NONE && i + 1 >= ZEROS + cut && self.price(i, cut) <= self.me().gold {
                f(BID + i);
            }
        }
    }

    fn any_bid(&self, cut: usize) -> bool {
        let mut any = false;
        self.each_bid(cut, |_| any = true);
        any
    }

    /// Cards of the row that a market offers now.
    pub fn stall(&self) -> &[u8] {
        let all = if self.tiles[self.goal as usize].kind == Kind::LargeMarket { 6 } else { 3 };
        let taken = if self.paid { 1 } else { 0 };
        &self.row[..(self.row_n as usize).min(all - taken)]
    }

    fn market_price(&self) -> u16 {
        if self.tiles[self.goal as usize].kind == Kind::LargeMarket { 6 } else { 3 }
    }

    /// Calls `f` with every legal action, in rising order within each kind.
    pub fn each_legal(&self, mut f: impl FnMut(usize)) {
        let me = self.me();
        match self.phase {
            Phase::Bid => {
                self.each_bid(self.cut as usize, &mut f);
                self.each_power(&mut f);
                if self.cut == 0 && !self.any_bid(0) {
                    // out of gold and no free spot for nothing: goods may be sold, or else it costs what is left
                    let goods = (0..GOODS).filter(|&c| me.cards[c] > 0);
                    if goods.clone().next().is_some() {
                        goods.for_each(|c| f(SELL + c));
                    } else {
                        f(BID + (ZEROS..SPOTS.len()).find(|&i| self.track[i] == NONE).expect("a free spot"));
                    }
                }
            }
            Phase::Move => {
                let mut any = false;
                self.each_goal(|s, e, c| {
                    any = true;
                    f(GOAL + (s * TILES + e) * COLOURS + c)
                });
                self.each_power(&mut f);
                if !any {
                    f(DONE);
                }
            }
            Phase::Drop => self.each_drop(f),
            Phase::Build => {
                (0..=me.cards[FAKIR] as usize).for_each(|k| f(FAKIRS + k));
                self.each_power(&mut f);
            }
            Phase::Kill => {
                let mut forced = false;
                self.each_kill(if self.victim == NONE { self.kills as usize } else { 1 }, |a, cost| {
                    forced |= cost == 0;
                    f(a);
                });
                self.each_power(&mut f);
                if !forced {
                    f(DONE);
                }
            }
            Phase::Place => {
                self.each_power(&mut f);
                f(DONE);
            }
            Phase::Pick => bits(self.sites(self.pick as usize)).for_each(|t| f(PICK + t)),
            Phase::Market => {
                if self.paid || me.gold >= self.market_price() {
                    let on = self.stall().iter().fold(0u32, |a, &c| a | 1 << c);
                    bits(on).for_each(|c| f(TAKE + c));
                }
                if !self.paid {
                    self.each_power(&mut f);
                    f(DONE);
                }
            }
            Phase::Sacred => {
                for i in (0..3).filter(|&i| self.djinns[i] != NONE) {
                    (0..2).filter(|&x| self.payable(Cost::Two, x == 1)).for_each(|x| f(BUY + 2 * i + x));
                }
                self.each_power(&mut f);
                f(DONE);
            }
            Phase::Keep => (0..3).filter(|&i| self.offer[i] != NONE).for_each(|i| f(KEEP + i)),
            Phase::End => {
                (0..GOODS).filter(|&c| me.cards[c] > 0).for_each(|c| f(SELL + c));
                self.each_power(&mut f);
                f(DONE);
            }
            Phase::Suit => {
                let from = 32 - u32::from(self.suit).leading_zeros() as usize;
                (from..GOODS).filter(|&c| me.cards[c] > 0).for_each(|c| f(SELL + c));
                f(DONE);
            }
            Phase::Over => {}
        }
    }

    fn each_drop(&self, mut f: impl FnMut(usize)) {
        let left: usize = self.hand.iter().map(|&n| n as usize).sum();
        for c in (0..COLOURS).filter(|&c| self.hand[c] > 0) {
            if left > 1 && c == self.colour as usize && self.hand[c] < 2 {
                continue; // the last one must have this color
            }
            for d in 0..4 {
                let t = BESIDE[self.here as usize][d];
                if d != self.ban as usize && t != NOWHERE && reach(t as usize, (d + 2) % 4, left - 1) >> self.goal & 1 == 1 {
                    f(DROP + 4 * c + d);
                }
            }
        }
    }

    pub fn legal(&self) -> Vec<usize> {
        let mut out = Vec::new();
        self.each_legal(|a| out.push(a));
        out
    }

    pub fn is_legal(&self, a: usize) -> bool {
        let mut ok = false;
        self.each_legal(|x| ok |= x == a);
        ok
    }

    // ---- what happens

    /// Play a legal action.
    pub fn step(&mut self, a: usize, log: Log) {
        self.play(a, log);
        // where nothing is left to decide, go on
        while !self.is_over() && self.is_idle() {
            self.play(if self.phase == Phase::Build { FAKIRS } else { DONE }, log);
        }
    }

    /// Is "go on" all that can be done?
    fn is_idle(&self) -> bool {
        match self.phase {
            Phase::Move => {
                let mut any = self.can_move();
                self.each_power(&mut |_| any = true);
                !any
            }
            Phase::Build | Phase::Kill | Phase::Place | Phase::Market | Phase::Sacred | Phase::End => {
                let (mut n, mut only) = (0, 0);
                self.each_legal(|a| (n, only) = (n + 1, a));
                n == 1 && matches!(only, DONE | FAKIRS)
            }
            _ => false,
        }
    }

    fn play(&mut self, a: usize, log: Log) {
        let p = self.turn;
        match a {
            _ if a < DROP => {
                let (s, e, c) = (a / (TILES * COLOURS), a / COLOURS % TILES, a % COLOURS);
                self.hand = std::mem::take(&mut self.tiles[s].meeples);
                (self.origin, self.here, self.goal, self.colour, self.ban) = (s as u8, s as u8, e as u8, c as u8, 4);
                self.phase = Phase::Drop;
                log("lift", p, &[("tile", s as i64)]);
                self.last_drop(log);
            }
            _ if a < TARGET => {
                self.drop_meeple((a - DROP) / 4, (a - DROP) % 4, log);
                self.last_drop(log);
            }
            _ if a < FAKIRS => self.kill(a, log),
            _ if a < PICK => self.build(a - FAKIRS, log),
            _ if a < TAKE => self.picked(a - PICK, log),
            _ if a < BUY => {
                if !self.paid {
                    let cost = self.market_price();
                    self.seats[p].gold -= cost;
                    self.paid = true;
                    log("pay", p, &[("gold", cost.into())]);
                }
                self.take_from_row(a - TAKE, 0, log);
                self.takes -= 1;
                if self.takes == 0 || self.stall().is_empty() {
                    self.phase = Phase::End;
                }
            }
            _ if a < KEEP => {
                let (i, x) = ((a - BUY) / 2, (a - BUY) % 2);
                self.pay(Cost::Two, x == 1, log);
                let d = std::mem::replace(&mut self.djinns[i], NONE);
                self.phase = Phase::End;
                self.gain_djinn(d as usize, log);
            }
            _ if a < POWER => {
                let d = self.offer[a - KEEP];
                for x in std::mem::replace(&mut self.offer, [NONE; 3]) {
                    if x != NONE && x != d {
                        self.djinn_discard |= 1 << x;
                        log("spurn", p, &[("djinn", x.into())]);
                    }
                }
                self.phase = self.back;
                self.gain_djinn(d as usize, log);
            }
            _ if a < SELL => self.power((a - POWER) / 2, (a - POWER) % 2 == 1, log),
            _ if a < BID => {
                if self.phase != Phase::Suit {
                    (self.back, self.phase, self.suit) = (self.phase, Phase::Suit, 0);
                }
                self.suit |= 1 << (a - SELL);
            }
            _ if a < DONE => self.bid(a - BID, log),
            _ => self.go_on(log),
        }
    }

    fn go_on(&mut self, log: Log) {
        let p = self.turn;
        match self.phase {
            Phase::Move => {
                self.stuck = true;
                log("stuck", p, &[]);
                self.phase = Phase::End;
            }
            Phase::Kill => self.after_kills(log),
            Phase::Place => self.place(self.site as usize, log),
            Phase::Market | Phase::Sacred => self.phase = Phase::End,
            Phase::Suit => {
                let kinds = bits(self.suit.into());
                let mut n = 0;
                for c in kinds {
                    self.seats[p].spend(c);
                    self.discard[c] += 1;
                    n += 1;
                }
                self.seats[p].gold += SUIT[n];
                log("sell", p, &[("suit", self.suit.into()), ("gold", SUIT[n].into())]);
                (self.suit, self.phase) = (0, self.back);
            }
            Phase::End => self.end_turn(log),
            _ => unreachable!("nothing to go on from"),
        }
    }

    // ---- bidding

    fn bid(&mut self, spot: usize, log: Log) {
        let p = self.turn;
        let cost = self.price(spot, self.cut as usize).min(self.seats[p].gold);
        self.seats[p].gold -= cost;
        let at = if spot == 0 {
            // the newest plays first of those who pay nothing
            let i = (0..ZEROS).rev().find(|&i| self.track[i] == NONE).expect("a free spot");
            self.track.copy_within(i + 1..ZEROS, i);
            ZEROS - 1
        } else {
            spot
        };
        self.track[at] = p as u8;
        self.cut = 0;
        log("bid", p, &[("spot", at as i64), ("gold", cost.into())]);
        self.bidder += 1;
        if (self.bidder as usize) < self.markers() {
            self.turn = self.order[self.bidder as usize] as usize;
        } else {
            self.next_turn();
        }
    }

    /// The next marker's turn begins, if there is one.
    fn next_turn(&mut self) -> bool {
        let Some(i) = (0..SPOTS.len()).rev().find(|&i| self.track[i] != NONE) else { return false };
        self.turn = std::mem::replace(&mut self.track[i], NONE) as usize;
        self.next[self.next_n as usize] = self.turn as u8;
        self.next_n += 1;
        self.phase = Phase::Move;
        (self.used, self.doubled, self.got) = (0, false, 0);
        (self.origin, self.goal, self.here, self.colour) = (NONE, NONE, NONE, NONE);
        (self.kills, self.victim, self.site) = (0, NONE, NONE);
        true
    }

    fn end_turn(&mut self, log: Log) {
        if self.next_turn() {
            return;
        }
        if self.last || self.stuck || self.round >= MAX_ROUNDS {
            self.phase = Phase::Over;
            log("over", self.turn, &[]);
            return;
        }
        self.order = std::mem::replace(&mut self.next, [NONE; MAX_SEATS]);
        (self.next_n, self.bidder) = (0, 0);
        self.refill();
        self.round += 1;
        self.phase = Phase::Bid;
        self.turn = self.order[0] as usize;
        (self.origin, self.goal, self.here, self.colour, self.used) = (NONE, NONE, NONE, NONE, 0);
        log("round", self.turn, &[("round", self.round.into())]);
    }

    // ---- moving

    fn drop_meeple(&mut self, c: usize, d: usize, log: Log) {
        let p = self.turn;
        let t = BESIDE[self.here as usize][d] as usize;
        self.hand[c] -= 1;
        self.tiles[t].meeples[c] += 1;
        (self.here, self.ban) = (t as u8, ((d + 2) % 4) as u8);
        log("drop", p, &[("tile", t as i64), ("colour", c as i64)]);
        let owner = self.tiles[t].camel;
        if owner != NONE && self.seats[owner as usize].has(MARID) {
            self.reward(owner as usize, MARID, log);
        }
    }

    /// 1 gold for a Djinn's owner in their own turn, 2 in another's.
    fn reward(&mut self, owner: usize, djinn: usize, log: Log) {
        let n = if owner == self.turn { 1 } else { 2 };
        self.seats[owner].gold += n;
        log("gift", owner, &[("djinn", djinn as i64), ("gold", n.into())]);
    }

    fn reward_all(&mut self, djinn: usize, log: Log) {
        if let Some(q) = (0..self.n).find(|&q| self.seats[q].has(djinn)) {
            self.reward(q, djinn, log);
        }
    }

    /// If only one meeple is left, there is only one way to drop it, and the tribe acts.
    fn last_drop(&mut self, log: Log) {
        if self.hand.iter().map(|&n| n as usize).sum::<usize>() != 1 {
            return;
        }
        let c = self.colour as usize;
        let d = (0..4).find(|&d| BESIDE[self.here as usize][d] == self.goal).expect("the last tile is beside this one");
        self.drop_meeple(c, d, log);
        let (p, t) = (self.turn, self.goal as usize);
        self.got = std::mem::take(&mut self.tiles[t].meeples[c]);
        log("collect", p, &[("tile", t as i64), ("colour", c as i64), ("n", self.got.into())]);
        self.claim(t, log);
        match c {
            VIZIER => self.seats[p].viziers += self.got,
            ELDER => self.seats[p].elders += self.got,
            _ => self.bag[c] += self.got,
        }
        match c {
            MERCHANT => {
                for _ in 0..self.got.min(self.row_n) {
                    self.take_from_row(self.row[0] as usize, 1, log);
                }
                self.tile_acts();
            }
            BUILDER => self.phase = Phase::Build,
            ASSASSIN => (self.phase, self.kills, self.victim) = (Phase::Kill, 1, NONE),
            _ => self.tile_acts(),
        }
    }

    /// Put a camel on a tile that has no meeples and no camel, if there is one left.
    fn claim(&mut self, t: usize, log: Log) {
        let p = self.turn;
        if self.tiles[t].count() == 0 && self.tiles[t].camel == NONE && self.seats[p].camels > 0 {
            self.camel(t, log);
        }
    }

    fn camel(&mut self, t: usize, log: Log) {
        let p = self.turn;
        self.tiles[t].camel = p as u8;
        self.seats[p].camels -= 1;
        self.last |= self.seats[p].camels == 0;
        log("camel", p, &[("tile", t as i64)]);
    }

    /// The first card of this kind; `merchants`: 1 if they bring it.
    fn take_from_row(&mut self, card: usize, merchants: i64, log: Log) {
        let n = self.row_n as usize;
        let i = self.row[..n].iter().position(|&c| c as usize == card).expect("a card of this kind");
        self.row.copy_within(i + 1..n, i);
        self.row[n - 1] = NONE;
        self.row_n -= 1;
        self.seats[self.turn].cards[card] += 1;
        log("card", self.turn, &[("card", card as i64), ("place", i as i64), ("merchants", merchants)]);
    }

    /// The top card of the pile, which nobody else sees.
    fn take_from_pile(&mut self, log: Log) {
        let p = self.turn;
        if let Some(c) = self.draw_card() {
            self.seats[p].cards[c] += 1;
            self.seats[p].secret[c] += 1;
            log("unseen", p, &[("card", c as i64)]);
        }
    }

    // ---- the tribes

    fn build(&mut self, fakirs: usize, log: Log) {
        let p = self.turn;
        (0..fakirs).for_each(|_| self.seats[p].spend(FAKIR));
        self.discard[FAKIR] += fakirs as u8;
        let blue = self.blue_around(self.goal as usize);
        let gold = (self.got as usize + fakirs) * blue * if self.doubled { 2 } else { 1 };
        self.seats[p].gold += gold as u16;
        log("build", p, &[("gold", gold as i64), ("blue", blue as i64), ("builders", self.got.into()), ("fakirs", fakirs as i64)]);
        self.tile_acts();
    }

    fn kill(&mut self, a: usize, log: Log) {
        let p = self.turn;
        let kandicha = self.seats[p].has(KANDICHA);
        if a < RIVAL {
            let (t, c) = ((a - TARGET) / COLOURS, (a - TARGET) % COLOURS);
            let fakirs = if self.victim == NONE { self.fakirs_for(t) } else { 0 };
            (0..fakirs).for_each(|_| self.seats[p].spend(FAKIR));
            self.discard[FAKIR] += fakirs as u8;
            self.victim = t as u8;
            self.tiles[t].meeples[c] -= 1;
            log("kill", p, &[("tile", t as i64), ("colour", c as i64), ("fakirs", fakirs as i64), ("kept", (kandicha && c <= ELDER).into())]);
            match c {
                VIZIER if kandicha => self.seats[p].viziers += 1,
                ELDER if kandicha => self.seats[p].elders += 1,
                _ => self.bag[c] += 1,
            }
            if kandicha && c == MERCHANT {
                self.take_from_pile(log);
            }
            if kandicha && c == BUILDER {
                let gold = self.blue_around(t) as u16;
                self.seats[p].gold += gold;
                log("gift", p, &[("djinn", KANDICHA as i64), ("gold", gold.into())]);
            }
        } else {
            let (q, c) = ((p + 1 + (a - RIVAL) / 2) % self.n, (a - RIVAL) % 2);
            self.victim = (TILES + q) as u8;
            if c == VIZIER { self.seats[q].viziers -= 1 } else { self.seats[q].elders -= 1 }
            match c {
                _ if !kandicha => self.bag[c] += 1,
                VIZIER => self.seats[p].viziers += 1,
                _ => self.seats[p].elders += 1,
            }
            log("murder", p, &[("seat", q as i64), ("colour", c as i64), ("kept", kandicha.into())]);
        }
        self.kills -= 1;
        if self.kills == 0 {
            self.after_kills(log);
        }
    }

    fn after_kills(&mut self, log: Log) {
        self.kills = 0;
        if self.victim != NONE {
            self.reward_all(NEKIR, log);
            if (self.victim as usize) < TILES {
                self.claim(self.victim as usize, log);
            }
        }
        self.tile_acts();
    }

    // ---- the tile

    fn tile_acts(&mut self) {
        let t = self.goal;
        self.back = Phase::End;
        self.phase = match self.tiles[t as usize].kind {
            Kind::Oasis if self.palms_left() > 0 => {
                (self.site, self.palace) = (t, false);
                Phase::Place
            }
            Kind::Village if self.palaces_left() > 0 => {
                (self.site, self.palace) = (t, true);
                Phase::Place
            }
            Kind::SmallMarket | Kind::LargeMarket => {
                self.takes = if self.tiles[t as usize].kind == Kind::LargeMarket { 2 } else { 1 };
                self.paid = false;
                Phase::Market
            }
            Kind::SacredPlace => Phase::Sacred,
            _ => Phase::End,
        };
    }

    fn place(&mut self, t: usize, log: Log) {
        let p = self.turn;
        self.site = NONE;
        self.phase = self.back;
        if self.palace {
            self.tiles[t].palaces += 1;
            log("palace", p, &[("tile", t as i64)]);
            self.reward_all(MONKIR, log);
        } else {
            self.tiles[t].palms += 1;
            log("palm", p, &[("tile", t as i64)]);
        }
    }

    // ---- the Djinns

    fn pay(&mut self, cost: Cost, fakir: bool, log: Log) {
        let p = self.turn;
        let elders = match cost {
            Cost::One => u8::from(!fakir),
            Cost::Two => 2 - u8::from(fakir),
            _ => 0,
        };
        self.seats[p].elders -= elders;
        self.bag[ELDER] += elders;
        if fakir {
            self.seats[p].spend(FAKIR);
            self.discard[FAKIR] += 1;
        }
        log("offer", p, &[("elders", elders.into()), ("fakirs", fakir.into())]);
    }

    fn gain_djinn(&mut self, d: usize, log: Log) {
        let p = self.turn;
        log("djinn", p, &[("djinn", d as i64)]);
        self.reward_all(BAAL, log);
        self.seats[p].djinns |= 1 << d;
    }

    fn power(&mut self, d: usize, fakir: bool, log: Log) {
        let p = self.turn;
        log("invoke", p, &[("djinn", d as i64)]);
        self.pay(DJINN[d].2, fakir, log);
        self.used |= 1 << d;
        match d {
            KUMARBI => self.cut += 1,
            ECHIDNA => self.doubled = true,
            IBLIS => self.kills = 2,
            SLOAR => self.take_from_pile(log),
            SIBITTIS => {
                (self.back, self.phase) = (self.phase, Phase::Keep);
                for i in 0..3 {
                    self.offer[i] = self.draw_djinn().unwrap_or(NONE);
                }
            }
            LAMIA | HAGIS => (self.phase, self.pick) = (Phase::Pick, d as u8),
            _ => (self.back, self.phase, self.pick) = (self.phase, Phase::Pick, d as u8),
        }
    }

    fn picked(&mut self, t: usize, log: Log) {
        let p = self.turn;
        let d = std::mem::replace(&mut self.pick, NONE) as usize;
        self.phase = self.back;
        match d {
            LAMIA | HAGIS => self.place(t, log),
            BOURAQ | ENKI => (self.site, self.palace, self.phase) = (t as u8, d == BOURAQ, Phase::Place),
            LETA | UTUG => self.camel(t, log),
            _ => {
                for _ in 0..3 {
                    let Some(c) = self.draw_meeple() else { break };
                    self.tiles[t].meeples[c] += 1;
                    log("arrive", p, &[("tile", t as i64), ("colour", c as i64)]);
                }
            }
        }
    }

    // ---- as bytes, for the bot in a web page

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![self.n as u8];
        for t in &self.tiles {
            out.extend([t.kind as u8, t.points]);
            out.extend(t.meeples);
            out.extend([t.camel, t.palms, t.palaces]);
        }
        out.extend(self.bag);
        for s in &self.seats {
            out.extend(s.gold.to_le_bytes());
            out.extend([s.camels, s.viziers, s.elders]);
            out.extend(s.cards);
            out.extend(s.secret);
            out.extend(s.djinns.to_le_bytes());
        }
        out.extend(self.row);
        out.push(self.row_n);
        out.extend(self.pile);
        out.extend(self.discard);
        out.extend(self.djinns);
        out.extend(self.djinn_pile.to_le_bytes());
        out.extend(self.djinn_discard.to_le_bytes());
        out.extend(self.order);
        out.push(self.bidder);
        out.extend(self.track);
        out.extend(self.next);
        out.extend([self.next_n, self.phase as u8, self.back as u8, self.turn as u8]);
        out.extend(self.used.to_le_bytes());
        out.extend([self.cut, self.doubled.into()]);
        out.extend(self.hand);
        out.extend([self.here, self.ban, self.origin, self.goal, self.colour, self.got, self.kills, self.victim, self.site,
                    self.palace.into(), self.pick, self.takes, self.paid.into()]);
        out.extend(self.offer);
        out.extend(self.suit.to_le_bytes());
        out.extend([self.last.into(), self.stuck.into(), self.round]);
        out.extend(self.draws.to_le_bytes());
        out.extend(self.rng.0.to_le_bytes());
        out
    }

    /// `None` if these can't be a position.
    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        struct R<'a>(&'a [u8]);
        impl R<'_> {
            fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
                let (x, rest) = self.0.split_at_checked(N)?;
                self.0 = rest;
                x.try_into().ok()
            }
            fn u8(&mut self) -> Option<u8> {
                self.take::<1>().map(|x| x[0])
            }
        }
        let mut r = R(b);
        let n = r.u8()? as usize;
        if !(2..=MAX_SEATS).contains(&n) {
            return None;
        }
        let mut s = State::new(n, 0);
        for t in s.tiles.iter_mut() {
            t.kind = *KINDS.get(r.u8()? as usize)?;
            t.points = r.u8()?;
            t.meeples = r.take()?;
            [t.camel, t.palms, t.palaces] = r.take()?;
            if t.camel != NONE && t.camel as usize >= n {
                return None;
            }
        }
        s.bag = r.take()?;
        for x in s.seats.iter_mut() {
            x.gold = u16::from_le_bytes(r.take()?);
            [x.camels, x.viziers, x.elders] = r.take()?;
            x.cards = r.take()?;
            x.secret = r.take()?;
            x.djinns = u32::from_le_bytes(r.take()?);
            if x.djinns >> DJINNS != 0 {
                return None;
            }
        }
        s.row = r.take()?;
        s.row_n = r.u8()?;
        s.pile = r.take()?;
        s.discard = r.take()?;
        s.djinns = r.take()?;
        s.djinn_pile = u32::from_le_bytes(r.take()?);
        s.djinn_discard = u32::from_le_bytes(r.take()?);
        s.order = r.take()?;
        s.bidder = r.u8()?;
        s.track = r.take()?;
        s.next = r.take()?;
        s.next_n = r.u8()?;
        s.phase = *PHASES.get(r.u8()? as usize)?;
        s.back = *PHASES.get(r.u8()? as usize)?;
        s.turn = r.u8()? as usize;
        s.used = u32::from_le_bytes(r.take()?);
        s.cut = r.u8()?;
        s.doubled = r.u8()? != 0;
        s.hand = r.take()?;
        [s.here, s.ban, s.origin, s.goal, s.colour, s.got, s.kills, s.victim, s.site] = r.take()?;
        s.palace = r.u8()? != 0;
        [s.pick, s.takes] = r.take()?;
        s.paid = r.u8()? != 0;
        s.offer = r.take()?;
        s.suit = u16::from_le_bytes(r.take()?);
        s.last = r.u8()? != 0;
        s.stuck = r.u8()? != 0;
        s.round = r.u8()?;
        s.draws = u16::from_le_bytes(r.take()?);
        s.rng = Rng(u64::from_le_bytes(r.take()?));
        (r.0.is_empty() && s.turn < n && s.row_n <= 9).then_some(s)
    }
}
