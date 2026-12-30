//! The rules of 7 Wonders Duel, the base game.
//!
//! First both players draft four Wonders each: from four on the table the first player takes one,
//! the second two and the first the last, then the same with four more and the roles swapped.
//!
//! Each of the three ages then has its own structure of 20 cards, every second row face down. In
//! a turn the player takes a card that no other card lies on, and builds it, discards it for
//! coins (2, and 1 for each own yellow card), or builds a Wonder with it. A resource that the
//! city doesn't make costs 2 coins and 1 for each of the same that the opponent's brown and grey
//! cards make. When the turn is over, the cards that were uncovered are turned up.
//!
//! Shields move the Conflict pawn; whoever brings it into the opponent's capital wins at once.
//! So does whoever has six different scientific symbols. A pair of the same ones gives a
//! Progress token. After Age III the points decide, then those of the blue cards; if these are
//! even too, the players share the victory.

use crate::data::*;
use crate::rng::Rng;

pub const BUILD: usize = 0;
pub const DISCARD: usize = BUILD + SLOTS;
/// Then for each slot the player's four Wonders.
pub const WONDER: usize = DISCARD + SLOTS;
/// Draft this Wonder.
pub const DRAFT: usize = WONDER + 4 * SLOTS;
/// Take this Progress token.
pub const TOKEN: usize = DRAFT + N_WONDERS;
/// Destroy this card, or build it from the discard pile.
pub const CARD: usize = TOKEN + N_TOKENS;
/// Begin the next age, or let the opponent do so.
pub const START: usize = CARD + N_CARDS;
pub const N_ACTIONS: usize = START + 2;

pub const COLOURS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Phase {
    Draft,
    Turn,
    /// A pair of symbols: take a Progress token from the board.
    Token,
    /// The Great Library: take one of the three drawn.
    Library,
    DestroyBrown,
    DestroyGrey,
    Mausoleum,
    /// Who begins the next age?
    Starter,
    Over,
}

pub const PHASES: [Phase; 9] = [Phase::Draft, Phase::Turn, Phase::Token, Phase::Library, Phase::DestroyBrown,
                                Phase::DestroyGrey, Phase::Mausoleum, Phase::Starter, Phase::Over];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum How {
    Civilian,
    Military,
    Scientific,
}

/// What happened, for whoever shows the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Draft { seat: u8, wonder: u8 },
    /// `slot` is `NONE` for a card from the discard pile. `trade`: the coins paid for resources.
    Build { seat: u8, card: u8, slot: u8, paid: u16, trade: u16, free: bool },
    Discard { seat: u8, card: u8, slot: u8, coins: u16 },
    Wonder { seat: u8, wonder: u8, card: u8, slot: u8, paid: u16, trade: u16 },
    /// The eighth Wonder leaves the game.
    Gone { seat: u8, wonder: u8 },
    Coins { seat: u8, coins: i16, why: Why },
    Shields { seat: u8, shields: u8, pawn: i8 },
    /// The seat may choose a Progress token.
    Pair { seat: u8 },
    Token { seat: u8, token: u8, library: bool },
    Destroy { seat: u8, card: u8 },
    Again { seat: u8 },
    Reveal { slot: u8, card: u8 },
    Age { age: u8 },
    Starts { seat: u8 },
    End { winner: u8, how: How },
}

/// Where coins come from or go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Card(u8),
    Wonder(u8),
    Token(u8),
    Military,
}

/// What it takes to build something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Cost {
    pub total: u16,
    /// The part of it that is for resources.
    pub trade: u16,
    /// Free thanks to another card.
    pub free: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct City {
    pub coins: u16,
    pub cards: u128,
    /// In the order of the draft; `NONE` where there is none (yet, or any more).
    pub wonders: [u8; 4],
    /// The card under each that is built.
    pub built: [u8; 4],
    pub tokens: u16,
    // worked out from the cards and Wonders
    pub makes: [u8; 5],
    pub fixed: [bool; 5],
    pub any_raw: u8,
    pub any_goods: u8,
    pub colours: [u8; COLOURS],
    pub symbols: [u8; 7],
}

impl City {
    const EMPTY: City = City {
        coins: 7, cards: 0, wonders: [NONE; 4], built: [NONE; 4], tokens: 0, makes: [0; 5], fixed: [false; 5], any_raw: 0,
        any_goods: 0, colours: [0; COLOURS], symbols: [0; 7],
    };

    pub fn has(&self, card: u8) -> bool {
        card != NONE && self.cards >> card & 1 == 1
    }

    pub fn knows(&self, token: usize) -> bool {
        self.tokens >> token & 1 == 1
    }

    pub fn wonders_built(&self) -> usize {
        self.built.iter().filter(|&&c| c != NONE).count()
    }

    pub fn different(&self) -> usize {
        self.symbols.iter().filter(|&&n| n > 0).count()
    }

    fn pay(&mut self, coins: u16) -> u16 {
        let n = coins.min(self.coins);
        self.coins -= n;
        n
    }

    fn put(&mut self, id: u8, there: bool) {
        let c = &CARDS[id as usize];
        let by = |x: &mut u8, n: u8| if there { *x += n } else { *x -= n };
        by(&mut self.colours[c.kind as usize], 1);
        (0..5).for_each(|r| by(&mut self.makes[r], c.makes[r]));
        self.cards ^= 1 << id;
        if there {
            (0..5).for_each(|r| self.fixed[r] |= c.fixed[r]);
            self.any_raw += u8::from(c.any_raw);
            self.any_goods += u8::from(c.any_goods);
            if let Some(s) = c.symbol {
                self.symbols[s as usize] += 1;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub phase: Phase,
    pub turn: u8,
    /// Another turn after this one.
    pub again: bool,
    /// 0 during the draft.
    pub age: u8,
    pub cities: [City; 2],
    /// Spaces of the Conflict pawn from the middle, towards seat 1's capital.
    pub pawn: i8,
    /// Military tokens still there: [side of seat 0, side of seat 1][2 coins, 5 coins].
    pub loot: [[bool; 2]; 2],
    /// The Wonders of the draft, four and four, and how many are taken.
    pub draft: [u8; 8],
    pub drafted: u8,
    /// Progress tokens on the board, and those that aren't in the game.
    pub board: u16,
    pub away: u16,
    /// The Great Library's three.
    pub drawn: u16,
    pub slots: [u8; SLOTS],
    /// Slots that still hold a card, and those whose card is face up.
    pub left: u32,
    pub up: u32,
    /// Every card that has been face up in the game.
    pub seen: u128,
    pub discard: u128,
    pub winner: u8,
    pub how: How,
    pub rng: Rng,
}

/// The seats that draft, one after another.
const DRAFTERS: [u8; 8] = [0, 1, 1, 0, 1, 0, 0, 1];

/// The set bits, from the lowest.
pub fn bits(mut x: u128) -> impl Iterator<Item = u8> {
    std::iter::from_fn(move || {
        (x != 0).then(|| {
            let i = x.trailing_zeros() as u8;
            x &= x - 1;
            i
        })
    })
}

fn colour(kind: Kind) -> u128 {
    static OF: [u128; COLOURS] = {
        let (mut out, mut i) = ([0; COLOURS], 0);
        while i < N_CARDS {
            out[CARDS[i].kind as usize] |= 1 << i;
            i += 1;
        }
        out
    };
    OF[kind as usize]
}

impl State {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng(seed);
        let mut wonders: [u8; N_WONDERS] = std::array::from_fn(|i| i as u8);
        rng.shuffle(&mut wonders);
        let mut tokens: [u8; N_TOKENS] = std::array::from_fn(|i| i as u8);
        rng.shuffle(&mut tokens);
        let board = tokens[..5].iter().fold(0, |m, t| m | 1 << t);
        State {
            phase: Phase::Draft, turn: 0, again: false, age: 0, cities: [City::EMPTY; 2], pawn: 0, loot: [[true; 2]; 2],
            draft: std::array::from_fn(|i| wonders[i]), drafted: 0, board, away: (1 << N_TOKENS) - 1 - board, drawn: 0,
            slots: [NONE; SLOTS], left: 0, up: 0, seen: 0, discard: 0, winner: NONE, how: How::Civilian, rng,
        }
    }

    pub fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    pub fn seat(&self) -> usize {
        self.turn as usize
    }

    pub fn layout(&self) -> &'static Layout {
        &LAYOUTS[self.age.max(1) as usize - 1]
    }

    /// May the card in this slot be taken?
    pub fn is_open(&self, slot: usize) -> bool {
        self.left >> slot & 1 == 1 && self.layout().covers[slot] & self.left == 0
    }

    /// The Wonders on the table that may be drafted now.
    pub fn on_offer(&self) -> &[u8] {
        if self.phase != Phase::Draft { &[] } else if self.drafted < 4 { &self.draft[..4] } else { &self.draft[4..] }
    }

    fn is_drafted(&self, wonder: u8) -> bool {
        self.cities.iter().any(|c| c.wonders.contains(&wonder))
    }

    // ------------------------------------------------------------------ what things cost

    /// What a seat pays for one of each resource.
    pub fn prices(&self, seat: usize) -> [u16; 5] {
        let (me, other) = (&self.cities[seat], &self.cities[1 - seat]);
        std::array::from_fn(|r| if me.fixed[r] { 1 } else { 2 + u16::from(other.makes[r]) })
    }

    fn price(&self, seat: usize, needs: &[u8; 5], coins: u8, fewer: usize) -> Cost {
        let me = &self.cities[seat];
        let mut missing: [u8; 5] = std::array::from_fn(|r| needs[r].saturating_sub(me.makes[r]));
        if missing == [0; 5] {
            return Cost { total: u16::from(coins), trade: 0, free: false };
        }
        let prices = self.prices(seat);
        // whatever makes a resource of choice, or saves one, does so for the dearest that is missing
        let mut save = |from: std::ops::Range<usize>, times: usize| {
            for _ in 0..times {
                let Some(r) = from.clone().filter(|&r| missing[r] > 0).max_by_key(|&r| prices[r]) else { return };
                missing[r] -= 1;
            }
        };
        save(0..3, me.any_raw.into());
        save(3..5, me.any_goods.into());
        save(0..5, fewer);
        let trade = (0..5).map(|r| u16::from(missing[r]) * prices[r]).sum();
        Cost { total: u16::from(coins) + trade, trade, free: false }
    }

    pub fn card_cost(&self, seat: usize, card: u8) -> Cost {
        let (c, me) = (&CARDS[card as usize], &self.cities[seat]);
        if me.has(FREE_AFTER[card as usize]) {
            return Cost { free: true, ..Cost::default() };
        }
        self.price(seat, &c.needs, c.coins, if c.kind == Kind::Blue && me.knows(MASONRY) { 2 } else { 0 })
    }

    pub fn wonder_cost(&self, seat: usize, wonder: u8) -> Cost {
        let fewer = if self.cities[seat].knows(ARCHITECTURE) { 2 } else { 0 };
        self.price(seat, &WONDERS[wonder as usize].needs, 0, fewer)
    }

    pub fn discard_income(&self, seat: usize) -> u16 {
        2 + u16::from(self.cities[seat].colours[Kind::Yellow as usize])
    }

    pub fn wonders_built(&self) -> usize {
        self.cities.iter().map(City::wonders_built).sum()
    }

    // ------------------------------------------------------------------ moves

    pub fn each_legal(&self, mut f: impl FnMut(usize)) {
        let p = self.seat();
        let me = &self.cities[p];
        match self.phase {
            Phase::Draft => self.on_offer().iter().filter(|&&w| !self.is_drafted(w)).for_each(|&w| f(DRAFT + w as usize)),
            Phase::Turn => {
                let may = self.wonders_built() < MOST_WONDERS;
                let wonders: [bool; 4] = std::array::from_fn(|k| {
                    may && me.wonders[k] != NONE && me.built[k] == NONE && self.wonder_cost(p, me.wonders[k]).total <= me.coins
                });
                for i in (0..SLOTS).filter(|&i| self.is_open(i)) {
                    if self.card_cost(p, self.slots[i]).total <= me.coins {
                        f(BUILD + i);
                    }
                    f(DISCARD + i);
                    (0..4).filter(|&k| wonders[k]).for_each(|k| f(WONDER + 4 * i + k));
                }
            }
            Phase::Token => bits(self.board.into()).for_each(|t| f(TOKEN + t as usize)),
            Phase::Library => bits(self.drawn.into()).for_each(|t| f(TOKEN + t as usize)),
            Phase::DestroyBrown | Phase::DestroyGrey | Phase::Mausoleum => bits(self.choices()).for_each(|c| f(CARD + c as usize)),
            Phase::Starter => (0..2).for_each(|x| f(START + x)),
            Phase::Over => {}
        }
    }

    /// The cards to choose from when one is destroyed or taken from the discard pile.
    pub fn choices(&self) -> u128 {
        match self.phase {
            Phase::DestroyBrown => self.cities[1 - self.seat()].cards & colour(Kind::Brown),
            Phase::DestroyGrey => self.cities[1 - self.seat()].cards & colour(Kind::Grey),
            Phase::Mausoleum => self.discard,
            _ => 0,
        }
    }

    pub fn legal(&self) -> Vec<usize> {
        let mut out = Vec::new();
        self.each_legal(|a| out.push(a));
        out
    }

    pub fn is_legal(&self, action: usize) -> bool {
        let mut found = false;
        self.each_legal(|a| found |= a == action);
        found
    }

    /// Will chance have a part in what this legal move leads to? (Never wrongly false.)
    pub fn is_chance(&self, action: usize) -> bool {
        match self.phase {
            Phase::Draft => self.drafted == 3 || self.drafted == 7,
            Phase::Turn => {
                let slot = if action < WONDER { action % SLOTS } else { (action - WONDER) / 4 };
                self.reveals(slot) || (action >= WONDER && {
                    let w = self.cities[self.seat()].wonders[(action - WONDER) % 4];
                    WONDERS[w as usize].power == Power::Library
                })
            }
            Phase::Starter | Phase::Over => false,
            // the structure has already lost the card, but not yet turned up what lay under it
            _ => self.left == 0 && self.age < 3 || (0..SLOTS).any(|i| self.is_open(i) && self.up >> i & 1 == 0),
        }
    }

    fn reveals(&self, slot: usize) -> bool {
        let left = self.left & !(1 << slot);
        left == 0 && self.age < 3 || bits(u128::from(self.layout().under[slot] & left & !self.up))
            .any(|i| self.layout().covers[i as usize] & left == 0)
    }

    /// Play a legal action; `log` hears what happens.
    pub fn step(&mut self, action: usize, log: &mut impl FnMut(Event)) {
        let p = self.seat();
        match self.phase {
            Phase::Draft => {
                let wonder = (action - DRAFT) as u8;
                let at = self.cities[p].wonders.iter().position(|&w| w == NONE).expect("four Wonders each");
                self.cities[p].wonders[at] = wonder;
                log(Event::Draft { seat: self.turn, wonder });
                self.drafted += 1;
                if self.drafted < 8 {
                    self.turn = DRAFTERS[self.drafted as usize];
                } else {
                    self.turn = 0;
                    self.deal(log);
                    self.phase = Phase::Turn;
                }
            }
            Phase::Turn => {
                self.again = false;
                let slot = if action < WONDER { action % SLOTS } else { (action - WONDER) / 4 };
                let card = self.slots[slot];
                self.left &= !(1 << slot);
                if action < DISCARD {
                    let cost = self.card_cost(p, card);
                    self.build(card, slot as u8, cost, log);
                } else if action < WONDER {
                    let coins = self.discard_income(p);
                    self.cities[p].coins += coins;
                    self.discard |= 1 << card;
                    log(Event::Discard { seat: self.turn, card, slot: slot as u8, coins });
                } else {
                    self.wonder((action - WONDER) % 4, card, slot as u8, log);
                }
                if self.phase == Phase::Turn {
                    self.finish(log);
                }
            }
            Phase::Token | Phase::Library => {
                let (token, library) = ((action - TOKEN) as u8, self.phase == Phase::Library);
                if library {
                    self.away &= !(1 << token);
                    self.drawn = 0;
                } else {
                    self.board &= !(1 << token);
                }
                self.cities[p].tokens |= 1 << token;
                log(Event::Token { seat: self.turn, token, library });
                if token as usize == AGRICULTURE || token as usize == URBANISM {
                    self.gain(p, 6, Why::Token(token), log);
                }
                if token as usize == LAW {
                    self.cities[p].symbols[LAW_SYMBOL] += 1;
                    self.check_science(log);
                }
                self.finish(log);
            }
            Phase::DestroyBrown | Phase::DestroyGrey => {
                let card = (action - CARD) as u8;
                self.cities[1 - p].put(card, false);
                self.discard |= 1 << card;
                log(Event::Destroy { seat: self.turn, card });
                self.finish(log);
            }
            Phase::Mausoleum => {
                let card = (action - CARD) as u8;
                self.discard &= !(1 << card);
                self.phase = Phase::Turn;
                self.build(card, NONE, Cost::default(), log);
                if self.phase == Phase::Turn {
                    self.finish(log);
                }
            }
            Phase::Starter => {
                self.turn = if action == START { self.turn } else { 1 - self.turn };
                self.phase = Phase::Turn;
                log(Event::Starts { seat: self.turn });
            }
            Phase::Over => panic!("the game is over"),
        }
    }

    fn gain(&mut self, seat: usize, coins: u16, why: Why, log: &mut impl FnMut(Event)) {
        if coins > 0 {
            self.cities[seat].coins += coins;
            log(Event::Coins { seat: seat as u8, coins: coins as i16, why });
        }
    }

    fn lose(&mut self, seat: usize, coins: u16, why: Why, log: &mut impl FnMut(Event)) {
        let n = self.cities[seat].pay(coins);
        log(Event::Coins { seat: seat as u8, coins: -(n as i16), why });
    }

    fn pay(&mut self, cost: Cost, log: &mut impl FnMut(Event)) {
        let p = self.seat();
        self.cities[p].coins -= cost.total;
        if self.cities[1 - p].knows(ECONOMY) {
            self.gain(1 - p, cost.trade, Why::Token(ECONOMY as u8), log);
        }
    }

    /// Cards of these colours in the city that has the most of them.
    fn most(&self, kinds: &[Kind]) -> u16 {
        self.cities.iter().map(|c| kinds.iter().map(|&k| u16::from(c.colours[k as usize])).sum()).max().unwrap()
    }

    /// The coins that a card brings a seat at once (Urbanism's apart), counting itself.
    pub fn income(&self, seat: usize, card: u8) -> u16 {
        let c = &CARDS[card as usize];
        let me = &self.cities[seat];
        let own = |k: Kind| u16::from(me.colours[k as usize]) + u16::from(k == c.kind && !me.has(card));
        u16::from(c.gain)
            + match c.gain_per {
                Some((Some(k), n)) => u16::from(n) * own(k),
                Some((None, n)) => u16::from(n) * me.wonders_built() as u16,
                None => 0,
            }
            + if let Some(Guild::Cards(kinds)) = c.guild { self.most(kinds) } else { 0 }
    }

    /// Put a card into the city of the seat to act. `cost`: what it pays.
    fn build(&mut self, card: u8, slot: u8, cost: Cost, log: &mut impl FnMut(Event)) {
        let (p, c) = (self.seat(), &CARDS[card as usize]);
        log(Event::Build { seat: self.turn, card, slot, paid: cost.total, trade: cost.trade, free: cost.free });
        self.pay(cost, log);
        self.cities[p].put(card, true);
        if cost.free && self.cities[p].knows(URBANISM) {
            self.gain(p, 4, Why::Token(URBANISM as u8), log);
        }
        self.gain(p, self.income(p, card), Why::Card(card), log);
        if c.shields > 0 {
            self.march(c.shields + u8::from(self.cities[p].knows(STRATEGY)), log);
        }
        if let Some(s) = c.symbol {
            self.check_science(log);
            if self.phase != Phase::Over && self.cities[p].symbols[s as usize] == 2 && self.board != 0 {
                self.phase = Phase::Token;
                log(Event::Pair { seat: self.turn });
            }
        }
    }

    fn wonder(&mut self, k: usize, card: u8, slot: u8, log: &mut impl FnMut(Event)) {
        let p = self.seat();
        let wonder = self.cities[p].wonders[k];
        let (w, cost) = (&WONDERS[wonder as usize], self.wonder_cost(p, wonder));
        log(Event::Wonder { seat: self.turn, wonder, card, slot, paid: cost.total, trade: cost.trade });
        self.pay(cost, log);
        self.cities[p].built[k] = card;
        self.cities[p].any_raw += u8::from(w.any_raw);
        self.cities[p].any_goods += u8::from(w.any_goods);
        if self.wonders_built() == MOST_WONDERS {
            for q in 0..2 {
                for j in 0..4 {
                    if self.cities[q].wonders[j] != NONE && self.cities[q].built[j] == NONE {
                        log(Event::Gone { seat: q as u8, wonder: self.cities[q].wonders[j] });
                        self.cities[q].wonders[j] = NONE;
                    }
                }
            }
        }
        self.gain(p, w.gain.into(), Why::Wonder(wonder), log);
        if w.fine > 0 {
            self.lose(1 - p, w.fine.into(), Why::Wonder(wonder), log);
        }
        if w.shields > 0 {
            self.march(w.shields, log);
            if self.phase == Phase::Over {
                return;
            }
        }
        self.again = w.again || self.cities[p].knows(THEOLOGY);
        self.phase = match w.power {
            Power::DestroyBrown => Phase::DestroyBrown,
            Power::DestroyGrey => Phase::DestroyGrey,
            Power::Mausoleum => Phase::Mausoleum,
            Power::Library => {
                self.draw();
                Phase::Library
            }
            Power::Nothing => Phase::Turn,
        };
        if matches!(w.power, Power::DestroyBrown | Power::DestroyGrey | Power::Mausoleum) && self.choices() == 0 {
            self.phase = Phase::Turn; // nothing to choose from
        }
    }

    fn draw(&mut self) {
        let mut from: Vec<u8> = bits(self.away.into()).collect();
        self.rng.shuffle(&mut from);
        self.drawn = from.iter().take(3).fold(0, |m, t| m | 1 << t);
    }

    /// Move the Conflict pawn away from the seat to act.
    fn march(&mut self, shields: u8, log: &mut impl FnMut(Event)) {
        let p = self.seat();
        let by = if p == 0 { 1 } else { -1 };
        for _ in 0..shields {
            if self.pawn.abs() < CAPITAL || self.pawn.signum() != by {
                self.pawn += by;
            }
        }
        log(Event::Shields { seat: self.turn, shields, pawn: self.pawn });
        let far = self.pawn * by;
        for (i, (space, coins)) in LOOT.into_iter().enumerate() {
            if far >= space && self.loot[1 - p][i] {
                self.loot[1 - p][i] = false;
                self.lose(1 - p, coins.into(), Why::Military, log);
            }
        }
        if far >= CAPITAL {
            self.end(self.turn, How::Military, log);
        }
    }

    fn check_science(&mut self, log: &mut impl FnMut(Event)) {
        if self.cities[self.seat()].different() >= SUPREMACY {
            self.end(self.turn, How::Scientific, log);
        }
    }

    fn end(&mut self, winner: u8, how: How, log: &mut impl FnMut(Event)) {
        (self.phase, self.winner, self.how, self.again) = (Phase::Over, winner, how, false);
        log(Event::End { winner, how });
    }

    /// The seat to act has done everything its card brought.
    fn finish(&mut self, log: &mut impl FnMut(Event)) {
        if self.is_over() {
            return;
        }
        self.phase = Phase::Turn;
        if self.left != 0 {
            for i in 0..SLOTS {
                if self.up >> i & 1 == 0 && self.is_open(i) {
                    self.reveal(i);
                    log(Event::Reveal { slot: i as u8, card: self.slots[i] });
                }
            }
            if self.again {
                log(Event::Again { seat: self.turn });
            } else {
                self.turn = 1 - self.turn;
            }
            return;
        }
        self.again = false; // an extra turn is lost with the end of the age
        if self.age == 3 {
            let (a, b) = (self.points(0), self.points(1));
            let order = a.total().cmp(&b.total()).then(a.blue.cmp(&b.blue));
            let winner = match order {
                std::cmp::Ordering::Greater => 0,
                std::cmp::Ordering::Less => 1,
                std::cmp::Ordering::Equal => NONE,
            };
            return self.end(winner, How::Civilian, log);
        }
        self.deal(log);
        // the weaker army decides who begins; if they are even, whoever played last
        self.turn = match self.pawn {
            0 => self.turn,
            x if x > 0 => 1,
            _ => 0,
        };
        self.phase = Phase::Starter;
    }

    fn reveal(&mut self, slot: usize) {
        self.up |= 1 << slot;
        self.seen |= 1 << self.slots[slot];
    }

    /// Set out the next age: 20 of its 23 cards; in Age III all but 3, and 3 of the 7 Guilds.
    fn deal(&mut self, log: &mut impl FnMut(Event)) {
        self.age += 1;
        let a = self.age as usize;
        let mut cards: Vec<u8> = (AGE_AT[a - 1] as u8..AGE_AT[a] as u8).collect();
        self.rng.shuffle(&mut cards);
        if a == 3 {
            let mut guilds: Vec<u8> = (AGE_AT[3] as u8..AGE_AT[4] as u8).collect();
            self.rng.shuffle(&mut guilds);
            cards.truncate(17);
            cards.extend(&guilds[..3]);
            self.rng.shuffle(&mut cards);
        }
        self.slots.copy_from_slice(&cards[..SLOTS]);
        self.left = (1 << SLOTS) - 1;
        self.up = 0;
        bits(self.layout().up.into()).for_each(|i| self.reveal(i as usize));
        log(Event::Age { age: self.age });
    }

    /// Is there a Guild's back in this face-down slot? (Everyone sees that.)
    pub fn is_guild(&self, slot: usize) -> bool {
        self.slots[slot] as usize >= AGE_AT[3] && self.slots[slot] != NONE
    }

    /// Cards of this age that nobody has seen: in the structure or in the box. Guilds apart.
    pub fn unseen(&self) -> (u128, u128) {
        let part = |i: usize| ((1u128 << AGE_AT[i + 1]) - (1 << AGE_AT[i])) & !self.seen;
        match self.age {
            0 => (0, 0),
            3 => (part(2), part(3)),
            a => (part(a as usize - 1), 0),
        }
    }

    /// Shuffle whatever nobody has seen, so that the state holds no secrets. What the Great
    /// Library drew stays: only its owner is asked.
    pub fn redeal(&mut self, rng: &mut Rng) {
        self.rng = Rng(rng.next());
        if self.phase == Phase::Draft && self.drafted < 4 {
            let known = self.draft[..4].iter().fold(0u32, |m, w| m | 1 << w);
            let mut rest: Vec<u8> = (0..N_WONDERS as u8).filter(|w| known >> w & 1 == 0).collect();
            self.rng.shuffle(&mut rest);
            self.draft[4..].copy_from_slice(&rest[..4]);
        }
        let hidden = self.left & !self.up;
        if hidden == 0 {
            return;
        }
        let (plain, guilds) = self.unseen();
        for (cards, guild) in [(plain, false), (guilds, true)] {
            let (mut from, mut n) = ([0u8; 24], 0);
            for c in bits(cards) {
                from[n] = c;
                n += 1;
            }
            for i in bits(hidden.into()) {
                if self.is_guild(i as usize) == guild {
                    let j = self.rng.below(n);
                    n -= 1;
                    self.slots[i as usize] = from[j];
                    from.swap(j, n);
                }
            }
        }
    }

    /// What chance decided in the last move, as one number: the same for positions that look alike.
    pub fn outcome(&self) -> u128 {
        match self.phase {
            Phase::Draft => self.draft[4..].iter().filter(|_| self.drafted >= 4).fold(0, |m, w| m | 1 << w),
            Phase::Library => self.drawn.into(),
            Phase::Starter => {
                // a new structure: all of it, in order
                let h = bits(self.layout().up.into()).fold(0u64, |h, i| h.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (u64::from(self.slots[i as usize]) + 1));
                1 << 127 | u128::from(h) ^ u128::from(self.guild_backs())
            }
            _ => {
                let h = bits((self.up & self.left).into()).fold(0u64, |h, i| {
                    h.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (u64::from(self.slots[i as usize]) + 1)
                });
                u128::from(h) << 3 | u128::from(self.turn)
            }
        }
    }

    pub fn guild_backs(&self) -> u32 {
        (0..SLOTS).filter(|&i| self.is_guild(i)).fold(0, |m, i| m | 1 << i)
    }

    // ------------------------------------------------------------------ points

    pub fn guild_points(&self, guild: Guild) -> i32 {
        match guild {
            Guild::Cards(kinds) => self.most(kinds).into(),
            Guild::Wonders => 2 * self.cities.iter().map(City::wonders_built).max().unwrap() as i32,
            Guild::Coins => i32::from(self.cities.iter().map(|c| c.coins).max().unwrap() / 3),
        }
    }

    pub fn points(&self, seat: usize) -> Points {
        let me = &self.cities[seat];
        let mut out = Points::default();
        for c in bits(me.cards).map(|c| &CARDS[c as usize]) {
            let n = i32::from(c.points);
            match c.kind {
                Kind::Blue => out.blue += n,
                Kind::Green => out.green += n,
                Kind::Yellow => out.yellow += n,
                Kind::Purple => out.guilds += self.guild_points(c.guild.expect("a Guild")),
                _ => {}
            }
        }
        for k in 0..4 {
            if me.built[k] != NONE {
                out.wonders += i32::from(WONDERS[me.wonders[k] as usize].points);
            }
        }
        for (token, n) in [(AGRICULTURE, 4), (PHILOSOPHY, 7), (MATHEMATICS, 3 * me.tokens.count_ones() as i32)] {
            if me.knows(token) {
                out.progress += n;
            }
        }
        out.coins = i32::from(me.coins / 3);
        let far = if seat == 0 { self.pawn } else { -self.pawn };
        if far > 0 {
            out.military = MILITARY[far as usize];
        }
        out
    }

    /// +1 for the winner, -1 for the loser, 0 for a shared victory.
    pub fn result(&self, seat: usize) -> f32 {
        if self.winner == NONE { 0.0 } else if self.winner as usize == seat { 1.0 } else { -1.0 }
    }

    // ------------------------------------------------------------------ as bytes

    /// Everything about the position, for the bot in a web page. `redeal` first.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![self.phase as u8, self.turn, self.again.into(), self.age, self.pawn as u8, self.drafted];
        out.extend(self.loot.as_flattened().iter().map(|&x| u8::from(x)));
        out.extend(self.draft);
        out.extend(self.slots);
        for c in &self.cities {
            out.extend(c.coins.to_le_bytes());
            out.extend(c.cards.to_le_bytes());
            out.extend(c.wonders);
            out.extend(c.built);
            out.extend(c.tokens.to_le_bytes());
        }
        [self.board, self.away, self.drawn].iter().for_each(|x| out.extend(x.to_le_bytes()));
        [self.left, self.up].iter().for_each(|x| out.extend(x.to_le_bytes()));
        [self.seen, self.discard].iter().for_each(|x| out.extend(x.to_le_bytes()));
        out.extend(self.rng.0.to_le_bytes());
        out
    }

    /// An unfinished game from `to_bytes`; None if that can't be.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        struct Read<'a>(&'a [u8]);
        impl Read<'_> {
            fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
                let (now, later) = self.0.split_at_checked(N)?;
                self.0 = later;
                now.try_into().ok()
            }
        }
        let mut r = Read(bytes);
        let [phase, turn, again, age, pawn, drafted] = r.take()?;
        let mut s = State::new(0);
        s.phase = *PHASES.get(phase as usize)?;
        (s.turn, s.again, s.age, s.pawn, s.drafted) = (turn, again != 0, age, pawn as i8, drafted);
        let loot: [u8; 4] = r.take()?;
        s.loot = [[loot[0] != 0, loot[1] != 0], [loot[2] != 0, loot[3] != 0]];
        s.draft = r.take()?;
        s.slots = r.take()?;
        for q in 0..2 {
            let c = &mut s.cities[q];
            c.coins = u16::from_le_bytes(r.take()?);
            let cards = u128::from_le_bytes(r.take()?);
            if cards >> N_CARDS != 0 {
                return None;
            }
            bits(cards).for_each(|id| c.put(id, true));
            c.wonders = r.take()?;
            c.built = r.take()?;
            c.tokens = u16::from_le_bytes(r.take()?);
            c.symbols[LAW_SYMBOL] = u8::from(c.knows(LAW));
            for (&w, &b) in c.wonders.iter().zip(&c.built) {
                if w == NONE {
                    continue;
                }
                let w = WONDERS.get(w as usize)?;
                if b != NONE {
                    c.any_raw += u8::from(w.any_raw);
                    c.any_goods += u8::from(w.any_goods);
                }
            }
        }
        s.board = u16::from_le_bytes(r.take()?);
        s.away = u16::from_le_bytes(r.take()?);
        s.drawn = u16::from_le_bytes(r.take()?);
        s.left = u32::from_le_bytes(r.take()?);
        s.up = u32::from_le_bytes(r.take()?);
        s.seen = u128::from_le_bytes(r.take()?);
        s.discard = u128::from_le_bytes(r.take()?);
        s.rng = Rng(u64::from_le_bytes(r.take()?));
        let cards = s.slots.iter().enumerate().all(|(i, &c)| s.left >> i & 1 == 0 || usize::from(c) < N_CARDS);
        let fine = r.0.is_empty() && !s.is_over() && s.turn < 2 && s.age <= 3 && s.drafted <= 8 && s.pawn.abs() < CAPITAL
            && s.draft.iter().all(|&w| usize::from(w) < N_WONDERS) && s.left >> SLOTS == 0 && cards
            && (s.board | s.away | s.drawn) >> N_TOKENS == 0 && (s.seen | s.discard) >> N_CARDS == 0;
        fine.then_some(s)
    }
}

/// A seat's points by category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Points {
    pub blue: i32,
    pub green: i32,
    pub yellow: i32,
    pub guilds: i32,
    pub wonders: i32,
    pub progress: i32,
    pub coins: i32,
    pub military: i32,
}

impl Points {
    pub fn total(&self) -> i32 {
        self.blue + self.green + self.yellow + self.guilds + self.wonders + self.progress + self.coins + self.military
    }
}
