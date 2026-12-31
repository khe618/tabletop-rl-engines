//! The rules of Root (the base game for two to four players), after the Law of Root as updated in October 2026.
//!
//! A game is a turn (`stage`) with a stack of things to settle on top of it (`frames`): a move that
//! still needs a destination, a battle, a card owed for Outrage. `settle` runs everything that
//! needs no choice, and stops where somebody has one: `who` then chooses from `legal`.
//! A choice of one thing is made at once, so nobody is ever asked where there is nothing to choose.
//!
//! Factions are numbered M, E, A, V (the Law's setup order), and pieces, scores and hands are kept by faction.
//!
//! Where the Law lets a player choose something that never matters to them, the better way is
//! taken: which of two equal copies of a card is used, that an order of the Decree in a matching
//! clearing uses up the card of that suit before a bird, and the order in which Field Hospitals, Outrage and
//! the loss of a base are settled (the player whose turn it is would choose it, 1.1.3).

use crate::data::*;
use crate::rng::Rng;

/// Add these actions to what is legal, while looking at the game to find them.
macro_rules! offer {
    ($g:ident, $x:expr) => {{
        let mut legal = std::mem::take(&mut $g.legal);
        legal.extend($x);
        $g.legal = legal;
    }};
}

pub const M: usize = 0;
pub const E: usize = 1;
pub const A: usize = 2;
pub const V: usize = 3;
pub const NONE: u8 = 255;
pub const GOAL: i32 = 30;

// where a card is
pub const PILE: u8 = 0;
pub const DISCARD: u8 = 1;
pub const AVAILABLE: u8 = 2;
pub const HAND: u8 = 3;
pub const PLAY: u8 = 7;
pub const DECREE: u8 = 11;
pub const SUPPORT: u8 = 15;
pub const OUT: u8 = 16;

// actions: on a kind of card
pub const PICK: usize = 0;
pub const CRAFT: usize = KINDS;
pub const ORDER: usize = 2 * KINDS; // times 4: the columns
pub const MOBILIZE: usize = 6 * KINDS;
pub const TRAIN: usize = 7 * KINDS;
pub const EXTRA: usize = 8 * KINDS;
pub const AID: usize = 9 * KINDS;
pub const USE: usize = 10 * KINDS;
pub const TAKE: usize = 11 * KINDS;
// on a clearing
pub const HERE: usize = 12 * KINDS;
pub const FROM: usize = HERE + CLEARINGS;
pub const TO: usize = FROM + CLEARINGS;
pub const BATTLE: usize = TO + CLEARINGS;
pub const BUILD: usize = BATTLE + CLEARINGS; // times 3: sawmill, workshop, recruiter
pub const OVERWORK: usize = BUILD + 3 * CLEARINGS;
pub const REVOLT: usize = OVERWORK + CLEARINGS;
pub const SPREAD: usize = REVOLT + CLEARINGS;
pub const ORGANIZE: usize = SPREAD + CLEARINGS;
// others
pub const FOREST: usize = ORGANIZE + CLEARINGS;
pub const TARGET: usize = FOREST + FORESTS;
pub const PIECE: usize = TARGET + 4;
pub const ITEM: usize = PIECE + PIECES; // times 4: how it lies, see `State::items`
pub const COUNT: usize = ITEM + 32; // one to 25
pub const LEADER: usize = COUNT + 25;
pub const CHARACTER: usize = LEADER + 4;
pub const QUEST: usize = CHARACTER + 3;
pub const SUIT: usize = QUEST + 15;
pub const REWARD: usize = SUIT + 3; // points, cards
pub const DONE: usize = REWARD + 2;
pub const RECRUIT: usize = DONE + 1;
pub const EXPLORE: usize = DONE + 2;
pub const STRIKE: usize = DONE + 3;
pub const REPAIR: usize = DONE + 4;
pub const SPECIAL: usize = DONE + 5;
pub const N_ACTIONS: usize = DONE + 6;

// pieces that hits remove
pub const PIECES: usize = 9;
pub const PIECE_NAMES: [&str; PIECES] = ["warrior", "sawmill", "workshop", "recruiter", "wood", "keep", "roost", "base", "sympathy"];
const WARRIOR: usize = 0;
const WOODS: usize = 4;
const KEEP: usize = 5;
const ROOST: usize = 6;
const BASE: usize = 7;
const SYMPATHY: usize = 8;

/// What remains to be settled before the turn goes on. The player to choose comes first where it varies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Keep,
    FirstBuildings,
    Corner,
    Leader,
    Character,
    Woods,
    /// Faction, from.
    To(u8, u8),
    /// Faction, from, to: how many.
    Many(u8, u8, u8),
    /// The second move of a March.
    March,
    /// Along with the Vagabond, from, to.
    Along(u8, u8),
    Look,
    Tax,
    Bank,
    Deliver,
    /// Pieces of any suit still to activate for this card.
    Any(u8, u8),
    /// The card that is taken.
    PayDominance(u8),
    Coalition(u8),
    Wood,
    Recruits,
    /// Clearing, building, wood still to pay.
    PayWood(u8, u8, u8),
    Overtime(u8),
    /// Suit, how many still.
    Supporters(u8, u8),
    Uprising(u8),
    Rise(u8),
    Sympathy(u8),
    BaseLost(u8),
    Trim,
    /// Who owes, where.
    Outrage(u8, u8),
    /// Where, how many warriors.
    Hospital(u8, u8),
    /// Items to damage.
    Damage(u8),
    /// Items to turn face up.
    Refresh(u8),
    /// Items to repair, and whether Daylight ends then.
    Mend(u8, bool),
    /// The card to give.
    AidWho(u8),
    AidWith(u8, u8),
    AidTake(u8),
    Reward(u8),
    Steal,
    Labor,
    /// Strike: whom, then what.
    Strike,
    StrikeAt(u8),
    /// Attacker, where.
    Against(u8, u8),
    Battle,
}
use Frame::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Begin,
    /// Cards that work at the start of Birdsong.
    Dawn,
    Birdsong,
    /// Cards that work anywhere in Birdsong, once more.
    Morning,
    Noon,
    Daylight,
    Decree(u8),
    Dusk,
    Evening,
    Draw,
    Discard,
    Pack,
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Battle {
    pub at: u8,
    pub att: u8,
    pub def: u8,
    /// Whose warriors the Vagabond fights with.
    pub ally: u8,
    pub step: u8,
    /// Hits still to take: attacker, defender.
    pub hits: [u8; 2],
    /// What the dice let each side deal: attacker, defender.
    pub rolled: [u8; 2],
    pub extra: [u8; 2],
    pub dice: [u8; 2],
    /// Whose turn it is to use an effect, and how many have declined in a row.
    pub side: u8,
    pub passed: u8,
    /// Hits taken by the ally's warriors and by the Vagabond's items.
    pub shared: [u8; 2],
    /// Pieces removed so far: attacker's, defender's, ally's.
    pub lost: [[u8; PIECES]; 3],
    pub base: u8,
    /// Whether each side has removed a building or token.
    pub razed: [bool; 2],
}

/// Something that happened, for the pictures: what, who, and up to three numbers. `secret`: only
/// that faction (and the second one named, if any) may know the card in `x`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub what: What,
    pub f: u8,
    pub x: i16,
    pub y: i16,
    pub n: i16,
    pub secret: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Turn,
    Score,
    Draw,
    Discard,
    Spend,
    Craft,
    Use,
    Move,
    Slip,
    Place,
    Remove,
    Battle,
    Ambush,
    Roll,
    Hits,
    Order,
    Turmoil,
    Lead,
    Mobilize,
    Train,
    Outrage,
    Shown,
    Aid,
    Relation,
    Quest,
    Item,
    Damage,
    Repair,
    Exhaust,
    Refresh,
    Rest,
    Steal,
    Dominance,
    Take,
    Heal,
    Shuffle,
    Win,
}

#[derive(Clone, Debug)]
pub struct State {
    pub map: u8,
    pub suits: [u8; CLEARINGS],
    pub n: usize,
    /// Seats in turn order, by faction, and the other way round (NONE: not in the game).
    pub order: [u8; 4],
    pub seat: [u8; 4],
    pub warriors: [[u8; 4]; CLEARINGS],
    /// Sawmills, workshops, recruiters.
    pub built: [[u8; 3]; CLEARINGS],
    pub wood: [u8; CLEARINGS],
    pub keep: u8,
    pub roost: [bool; CLEARINGS],
    /// The suit of the base there, or NONE.
    pub base: [u8; CLEARINGS],
    pub sympathy: [bool; CLEARINGS],
    /// The item under the ruin there, or NONE.
    pub ruin: [u8; CLEARINGS],
    pub supply: [u8; 4],
    pub officers: u8,
    /// Clearing, or 12 + forest.
    pub pawn: u8,
    pub loc: [u8; DECK],
    pub pile: [u8; DECK],
    pub pile_n: u8,
    /// Cards out of sight whose place each faction knows, besides its own.
    pub known: [u64; 4],
    pub vp: [i32; 4],
    /// The suit of an activated dominance card, or NONE.
    pub dominance: [u8; 4],
    /// With whom the Vagabond wins, or NONE.
    pub coalition: u8,
    pub item_supply: [u8; 8],
    pub crafted: [[u8; 8]; 4],
    /// The Vagabond's: face up, face down, damaged face up, damaged face down.
    pub items: [[u8; 4]; 8],
    pub character: u8,
    /// 0 indifferent, 1, 2, 3 allied, 4 hostile.
    pub relation: [u8; 3],
    pub aids: [u8; 3],
    pub quests: [u8; 15],
    pub quest_n: u8,
    pub open: [u8; 3],
    pub quests_done: u16,
    pub leader: u8,
    /// Leaders still face up.
    pub leaders: u8,
    // this turn
    pub turn: u8,
    pub stage: Stage,
    pub step: u8,
    pub actions: u8,
    pub acted: bool,
    pub recruited: bool,
    pub marching: bool,
    /// Crafting pieces activated, by suit.
    pub activated: [u8; 3],
    pub used: u64,
    /// Orders of the Decree carried out: cards, viziers.
    pub obeyed: u64,
    pub viziers: u8,
    pub due: [u8; CLEARINGS],
    pub battle: Battle,
    pub frames: Vec<Frame>,
    pub turns: u16,
    /// The game is given up as a draw after so many turns.
    pub limit: u16,
    pub over: bool,
    /// Bit set of factions.
    pub winners: u8,
    pub who: u8,
    pub legal: Vec<u16>,
    pub rng: Rng,
    pub quiet: bool,
    pub events: Vec<Event>,
}

pub fn suit_of(card: usize) -> usize {
    CARDS[KIND[card] as usize].suit
}
pub fn matches(card: usize, suit: usize) -> bool {
    let s = suit_of(card);
    s == suit || s == BIRD
}

/// The factions that go with a number of players: those whose Reach adds up to what the Law recommends (5.2).
pub fn tables(n: usize) -> &'static [&'static [usize]] {
    match n {
        2 => &[&[M, E]],
        3 => &[&[M, E, A], &[M, E, V], &[M, A, V]],
        _ => &[&[M, E, A, V]],
    }
}

impl State {
    /// `fixed`: which faction a seat has, where that is settled (else NONE or nothing). The others are dealt, among those
    /// that go well together, and so is which seat begins.
    pub fn deal(seed: u64, map: usize, n: usize, fixed: &[u8], limit: u16) -> State {
        let mut rng = Rng(seed);
        let fits: Vec<_> = tables(n).iter().filter(|t| fixed.iter().all(|&f| f == NONE || t.contains(&(f as usize)))).collect();
        let mut table = fits[rng.below(fits.len())].to_vec();
        shuffle(&mut table, &mut rng);
        for (i, &f) in fixed.iter().enumerate().filter(|x| *x.1 != NONE) {
            let at = table.iter().position(|&x| x == f as usize).unwrap();
            table.swap(i, at);
        }
        let table = &table[..];
        let first = rng.below(n);
        let m = &MAPS[map];
        let mut suits = m.suits;
        if m.deals_suits {
            suits = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2];
            shuffle(&mut suits, &mut rng);
        }
        let mut g = State {
            map: map as u8, suits, n, order: [NONE; 4], seat: [NONE; 4], warriors: [[0; 4]; CLEARINGS], built: [[0; 3]; CLEARINGS],
            wood: [0; CLEARINGS], keep: NONE, roost: [false; CLEARINGS], base: [NONE; CLEARINGS], sympathy: [false; CLEARINGS],
            ruin: [NONE; CLEARINGS], supply: WARRIORS, officers: 0, pawn: NONE, loc: [PILE; DECK], pile: [0; DECK], pile_n: 0, known: [0; 4],
            vp: [0; 4], dominance: [NONE; 4], coalition: NONE, item_supply: SUPPLY, crafted: [[0; 8]; 4], items: [[0; 4]; 8], character: NONE,
            relation: [0; 3], aids: [0; 3], quests: std::array::from_fn(|i| i as u8), quest_n: 15, open: [NONE; 3], quests_done: 0,
            leader: NONE, leaders: 15, turn: table[first] as u8, stage: Stage::Begin, step: 0, actions: 0, acted: false, recruited: false, marching: false,
            activated: [0; 3], used: 0, obeyed: 0, viziers: 0, due: [0; CLEARINGS], battle: Battle::default(), frames: Vec::with_capacity(8), turns: 0, limit,
            over: false, winners: 0, who: NONE, legal: Vec::with_capacity(64), rng, quiet: true, events: Vec::new(),
        };
        for (i, &f) in table.iter().enumerate() {
            g.order[i] = f as u8;
            g.seat[f] = i as u8;
        }
        for c in 0..DECK {
            if n == 2 && CARDS[KIND[c] as usize].does == Does::Dominance {
                g.loc[c] = OUT; // 5.1.3
            }
        }
        g.shuffle_pile();
        let mut under = RUIN_ITEMS.map(|x| x as u8);
        shuffle(&mut under, &mut g.rng);
        for (c, x) in (0..CLEARINGS).filter(|&c| m.ruins[c]).zip(under) {
            g.ruin[c] = x;
        }
        let mut q = g.quests;
        shuffle(&mut q, &mut g.rng);
        g.quests = q;
        for &f in table {
            for _ in 0..3 {
                g.draw(f);
            }
        }
        // the last one comes first
        if g.plays(V) {
            g.frames.extend([Woods, Character]);
        }
        if g.plays(A) {
            for _ in 0..3 {
                g.draw_supporter();
            }
        }
        if g.plays(E) {
            g.frames.extend([Leader, Corner]);
        }
        if g.plays(M) {
            g.frames.extend([FirstBuildings, Keep]);
        }
        g.settle();
        g
    }

    pub fn plays(&self, f: usize) -> bool {
        self.seat[f] != NONE
    }
    fn say(&mut self, what: What, f: usize, x: i32, y: i32, n: i32) {
        if !self.quiet {
            self.events.push(Event { what, f: f as u8, x: x as i16, y: y as i16, n: n as i16, secret: false });
        }
    }
    fn whisper(&mut self, what: What, f: usize, card: usize, y: i32) {
        if !self.quiet {
            self.events.push(Event { what, f: f as u8, x: KIND[card] as i16, y: y as i16, n: 1, secret: true });
        }
    }

    // ---------------------------------------------------------------- cards
    pub fn cards(&self, loc: u8) -> impl Iterator<Item = usize> + '_ {
        (0..DECK).filter(move |&c| self.loc[c] == loc)
    }
    pub fn held(&self, loc: u8) -> usize {
        self.loc.iter().filter(|&&x| x == loc).count()
    }
    pub fn hand(&self, f: usize) -> usize {
        self.held(HAND + f as u8)
    }
    fn mask(&self, loc: u8) -> u64 {
        self.cards(loc).fold(0, |m, c| m | 1 << c)
    }
    /// A card of this kind there; of several, the one most others know of, so that nothing is given away.
    fn find(&self, kind: usize, loc: u8) -> Option<usize> {
        self.cards(loc).filter(|&c| KIND[c] as usize == kind).max_by_key(|&c| self.known.iter().filter(|k| *k >> c & 1 == 1).count())
    }
    pub fn has(&self, f: usize, kind: usize) -> bool {
        self.find(kind, PLAY + f as u8).is_some()
    }
    /// Whether that card in front of `f` hasn't been used this turn.
    fn ready(&self, f: usize, kind: usize) -> bool {
        self.find(kind, PLAY + f as u8).is_some_and(|c| self.used >> c & 1 == 0)
    }
    fn mark_used(&mut self, f: usize, kind: usize) {
        if let Some(c) = self.find(kind, PLAY + f as u8) {
            self.used |= 1 << c;
            self.say(What::Use, f, kind as i32, 0, 0);
        }
    }
    fn shuffle_pile(&mut self) {
        self.pile_n = 0;
        for c in 0..DECK {
            if self.loc[c] == PILE {
                self.pile[self.pile_n as usize] = c as u8;
                self.pile_n += 1;
            }
        }
        let n = self.pile_n as usize;
        shuffle(&mut self.pile[..n], &mut self.rng);
    }
    fn top(&mut self) -> Option<usize> {
        if self.pile_n == 0 {
            self.reshuffle();
        }
        if self.pile_n == 0 {
            return None;
        }
        self.pile_n -= 1;
        let c = self.pile[self.pile_n as usize] as usize;
        // 2.1: an empty deck is replaced at once
        self.loc[c] = OUT;
        if self.pile_n == 0 {
            self.reshuffle();
        }
        Some(c)
    }
    fn reshuffle(&mut self) {
        let mut any = false;
        for c in 0..DECK {
            if self.loc[c] == DISCARD {
                self.loc[c] = PILE;
                any = true;
            }
        }
        if any {
            self.shuffle_pile();
            self.say(What::Shuffle, 0, 0, 0, 0);
        }
    }
    pub fn draw(&mut self, f: usize) {
        if let Some(c) = self.top() {
            self.loc[c] = HAND + f as u8;
            self.whisper(What::Draw, f, c, 0);
        }
    }
    fn full(&self) -> bool {
        !self.base.iter().any(|&b| b != NONE) && self.held(SUPPORT) >= 5
    }
    fn draw_supporter(&mut self) {
        if let Some(c) = self.top() {
            if self.full() {
                self.discard(c);
            } else {
                self.loc[c] = SUPPORT;
                self.whisper(What::Mobilize, A, c, 1);
            }
        }
    }
    /// Out of a hand, the supporters or play. Dominance cards become available instead (3.3.3).
    fn discard(&mut self, c: usize) {
        let kind = KIND[c] as usize;
        self.known.iter_mut().for_each(|k| *k &= !(1 << c));
        self.loc[c] = if CARDS[kind].does == Does::Dominance { AVAILABLE } else { DISCARD };
        // 2.1
        if self.pile_n == 0 {
            self.reshuffle();
        }
    }
    fn spend(&mut self, f: usize, c: usize) {
        self.say(What::Spend, f, KIND[c] as i32, 0, 1);
        self.discard(c);
    }
    /// A hidden card changes hands: whoever isn't part of it no longer knows what that hand holds.
    fn hand_over(&mut self, c: usize, from: usize, to: u8, receiver: usize) {
        let hand = self.mask(HAND + from as u8);
        for x in 0..4 {
            if x == from || x == receiver {
                self.known[x] |= 1 << c;
            } else {
                self.known[x] &= !hand;
            }
        }
        self.loc[c] = to;
    }
    /// From a hand to the supporters, wherever it fits.
    fn support(&mut self, c: usize, from: usize) {
        if self.full() {
            self.say(What::Discard, from, KIND[c] as i32, 0, 1);
            self.discard(c);
        } else {
            self.whisper(What::Mobilize, from, c, 0);
            self.hand_over(c, from, SUPPORT, A);
        }
    }
    /// A choice among the cards at `loc` that `fits`.
    fn choose(&mut self, base: usize, loc: u8, fits: impl Fn(usize) -> bool) {
        let mut seen = 0u64;
        for c in 0..DECK {
            if self.loc[c] == loc && seen >> KIND[c] & 1 == 0 && fits(c) {
                seen |= 1 << KIND[c];
                self.legal.push((base + KIND[c] as usize) as u16);
            }
        }
    }
    fn count_fitting(&self, loc: u8, suit: usize) -> usize {
        self.cards(loc).filter(|&c| matches(c, suit)).count()
    }

    // ---------------------------------------------------------------- the map
    pub fn near(&self) -> &'static Near {
        &NEAR[self.map as usize]
    }
    pub fn neighbours(&self, c: usize) -> impl Iterator<Item = usize> {
        bits(self.near().adj[c] as u32)
    }
    pub fn buildings(&self, c: usize, f: usize) -> u8 {
        match f {
            M => self.built[c].iter().sum(),
            E => self.roost[c] as u8,
            A => (self.base[c] != NONE) as u8,
            _ => 0,
        }
    }
    pub fn tokens(&self, c: usize, f: usize) -> u8 {
        match f {
            M => self.wood[c] + (self.keep == c as u8) as u8,
            A => self.sympathy[c] as u8,
            _ => 0,
        }
    }
    pub fn free(&self, c: usize) -> bool {
        MAPS[self.map as usize].slots[c] > (0..3).map(|f| self.buildings(c, f)).sum::<u8>() + (self.ruin[c] != NONE) as u8
    }
    fn strength(&self, c: usize, f: usize) -> u8 {
        self.warriors[c][f] + self.buildings(c, f)
    }
    pub fn ruler(&self, c: usize) -> Option<usize> {
        let x = [self.strength(c, M), self.strength(c, E), self.strength(c, A)];
        let top = x[0].max(x[1]).max(x[2]);
        if top == 0 {
            return None;
        }
        if x[E] == top {
            return Some(E); // Lords of the Forest
        }
        match (x[M] == top, x[A] == top) {
            (true, false) => Some(M),
            (false, true) => Some(A),
            _ => None,
        }
    }
    pub fn rules(&self, f: usize, c: usize) -> bool {
        self.ruler(c) == Some(f)
    }
    pub fn ruled(&self, f: usize) -> usize {
        (0..CLEARINGS).filter(|&c| self.rules(f, c)).count()
    }
    /// 6.2.2: only the Marquise places pieces at the keep.
    fn may_place(&self, f: usize, c: usize) -> bool {
        f == M || self.keep != c as u8
    }
    pub fn present(&self, f: usize, c: usize) -> bool {
        if f == V { self.pawn == c as u8 } else { self.strength(c, f) + self.tokens(c, f) > 0 }
    }
    pub fn enemies(&self, a: usize, b: usize) -> bool {
        a != b && self.plays(a) && self.plays(b) && !(self.coalition != NONE && ((a == V && self.coalition == b as u8) || (b == V && self.coalition == a as u8)))
    }
    fn can_go(&self, f: usize, from: usize, to: usize) -> bool {
        self.rules(f, from) || self.rules(f, to)
    }
    fn can_leave(&self, f: usize, from: usize) -> bool {
        self.warriors[from][f] > 0 && self.neighbours(from).any(|to| self.can_go(f, from, to))
    }
    fn can_battle(&self, f: usize, c: usize) -> bool {
        (if f == V { self.pawn == c as u8 } else { self.warriors[c][f] > 0 }) && (0..4).any(|x| self.enemies(f, x) && self.present(x, c))
    }
    fn place(&mut self, f: usize, c: usize, n: u8) -> u8 {
        let n = n.min(self.supply[f]);
        self.supply[f] -= n;
        self.warriors[c][f] += n;
        if n > 0 {
            self.say(What::Place, f, c as i32, 0, n as i32);
        }
        n
    }
    fn walk(&mut self, f: usize, from: usize, to: usize, n: u8) {
        self.warriors[from][f] -= n;
        self.warriors[to][f] += n;
        self.say(What::Move, f, from as i32, to as i32, n as i32);
        if self.sympathy[to] && f != A {
            self.frames.push(Outrage(f as u8, to as u8));
        }
    }
    pub fn count_built(&self, b: usize) -> usize {
        self.built.iter().map(|x| x[b] as usize).sum()
    }
    pub fn roosts(&self) -> usize {
        self.roost.iter().filter(|&&x| x).count()
    }
    pub fn sympathies(&self) -> usize {
        self.sympathy.iter().filter(|&&x| x).count()
    }
    pub fn bases(&self) -> usize {
        self.base.iter().filter(|&&x| x != NONE).count()
    }
    fn wood_left(&self) -> u8 {
        WOOD - self.wood.iter().sum::<u8>()
    }
    /// Clearings whose wood can be used at `c`: linked to it through clearings that the Marquise rules (6.5.4).
    pub fn linked(&self, c: usize) -> u16 {
        let (mut all, mut new) = (1u16 << c, 1u16 << c);
        while new != 0 {
            let x = new.trailing_zeros() as usize;
            new &= new - 1;
            for y in self.neighbours(x) {
                if all >> y & 1 == 0 && self.rules(M, y) {
                    all |= 1 << y;
                    new |= 1 << y;
                }
            }
        }
        all
    }
    fn can_build(&self, c: usize, b: usize) -> bool {
        let i = self.count_built(b);
        i < 6 && self.rules(M, c) && self.free(c) && bits(self.linked(c) as u32).map(|x| self.wood[x]).sum::<u8>() >= BUILD_COST[i]
    }

    // ---------------------------------------------------------------- points
    /// Whether a faction has a score marker.
    pub fn scoring(&self, f: usize) -> bool {
        self.dominance[f] == NONE && !(f == V && self.coalition != NONE)
    }
    pub fn score(&mut self, f: usize, n: i32) {
        if n == 0 || !self.scoring(f) {
            return;
        }
        let before = self.vp[f];
        self.vp[f] = (before + n).max(0);
        self.say(What::Score, f, 0, 0, self.vp[f] - before);
        if self.vp[f] >= GOAL {
            self.win(f);
        }
    }
    fn win(&mut self, f: usize) {
        if self.over {
            return;
        }
        self.over = true;
        self.winners = 1 << f;
        if self.coalition == f as u8 {
            self.winners |= 1 << V;
        }
        self.say(What::Win, f, 0, 0, 0);
    }
    fn dominates(&self, f: usize) -> bool {
        match self.dominance[f] {
            NONE => false,
            3 => MAPS[self.map as usize].corners.iter().any(|&(a, b)| self.rules(f, a) && self.rules(f, b)),
            s => (0..CLEARINGS).filter(|&c| self.suits[c] == s && self.rules(f, c)).count() >= 3,
        }
    }
    /// +1 for winning, and -1 for losing, shared so that it adds up to 0; and a little for points.
    pub fn rewards(&self, coef: f64, clip: f64) -> [f32; 4] {
        let mut out = [0.0; 4];
        let won = self.winners.count_ones() as f64;
        for i in 0..self.n {
            let f = self.order[i] as usize;
            let best = (0..self.n).filter(|&j| j != i).map(|j| self.vp[self.order[j] as usize]).max().unwrap_or(0);
            let base = if won == 0.0 { 0.0 } else if self.winners >> f & 1 == 1 { 1.0 } else { -won / (self.n as f64 - won) };
            // whoever gave up scoring, or won together, has no margin to speak of
            let margin = if self.scoring(f) && !(won > 1.0 && base > 0.0) { (self.vp[f] - best) as f64 } else { 0.0 };
            out[i] = (base + coef * margin.clamp(-clip, clip)) as f32;
        }
        out
    }

    // ---------------------------------------------------------------- the Vagabond
    pub fn up(&self, i: usize) -> u8 {
        self.items[i][0]
    }
    pub fn whole(&self, i: usize) -> u8 {
        self.items[i][0] + self.items[i][1]
    }
    fn tire(&mut self, i: usize, n: u8) {
        self.items[i][0] -= n;
        self.items[i][1] += n;
        self.say(What::Exhaust, V, i as i32, 0, n as i32);
    }
    fn gain(&mut self, i: usize) {
        self.items[i][0] += 1;
        self.say(What::Item, V, i as i32, 0, 1);
    }
    pub fn on_track(&self, i: usize) -> u8 {
        if matches!(i, TEA | COINS | BAG) { self.up(i).min(3) } else { 0 }
    }
    pub fn capacity(&self) -> u8 {
        6 + 2 * self.on_track(BAG)
    }
    pub fn carried(&self) -> u8 {
        (0..8).map(|i| self.items[i].iter().sum::<u8>() - self.on_track(i)).sum()
    }
    /// 9.2.9.3.2
    fn boots(&self, to: usize) -> u8 {
        1 + (0..3).any(|f| self.relation[f] == 4 && self.warriors[to][f] > 0 && self.enemies(V, f)) as u8
    }
    fn relate(&mut self, f: usize, to: u8) {
        if self.relation[f] != to {
            self.relation[f] = to;
            self.say(What::Relation, V, f as i32, 0, to as i32);
        }
    }
    /// The pawn's clearing.
    fn camp(&self) -> Option<usize> {
        (self.pawn < 12).then_some(self.pawn as usize)
    }
    fn stroll(&mut self, to: usize) {
        let from = self.pawn as usize;
        self.pawn = to as u8;
        self.say(What::Slip, V, from as i32, to as i32, 0);
        if from < 12 && to < 12 && (0..3).any(|f| self.can_follow(f, from, to)) {
            self.frames.push(Along(from as u8, to as u8));
        }
    }
    fn can_follow(&self, f: usize, from: usize, to: usize) -> bool {
        self.plays(f) && self.relation[f] == 3 && self.warriors[from][f] > 0 && self.can_go(f, from, to)
    }
    /// Choices among the Vagabond's items: how many of each lie in each of the 4 ways.
    fn choose_items(&mut self, of: [[u8; 4]; 8]) {
        for (i, x) in of.iter().enumerate() {
            for (s, &n) in x.iter().enumerate() {
                if n > 0 {
                    self.legal.push((ITEM + 4 * i + s) as u16);
                }
            }
        }
    }
    fn some_items(&self, ways: &[usize]) -> [[u8; 4]; 8] {
        let mut x = [[0; 4]; 8];
        for (i, y) in x.iter_mut().enumerate() {
            for &s in ways {
                y[s] = self.items[i][s];
            }
        }
        x
    }
    fn damage(&mut self, i: usize, s: usize) {
        self.items[i][s] -= 1;
        self.items[i][s + 2] += 1;
        self.say(What::Damage, V, i as i32, 0, 1);
    }

    // ---------------------------------------------------------------- crafting
    /// Crafting pieces not yet activated, by suit.
    pub fn crafters(&self, f: usize) -> [u8; 3] {
        let mut x = [0u8; 3];
        for c in 0..CLEARINGS {
            x[self.suits[c] as usize] += match f {
                M => self.built[c][1],
                E => self.roost[c] as u8,
                A => self.sympathy[c] as u8,
                _ => if self.pawn == c as u8 { self.up(HAMMER) } else { 0 },
            };
        }
        if f != V {
            (0..3).for_each(|s| x[s] = x[s].saturating_sub(self.activated[s]));
        }
        x
    }
    pub fn craftable(&self, f: usize, kind: usize) -> bool {
        let (card, have) = (&CARDS[kind], self.crafters(f));
        let fits = (0..3).all(|s| have[s] >= card.cost[s]) && have.iter().sum::<u8>() >= card.cost.iter().sum();
        fits && match card.does {
            Does::Item(i, _) => self.item_supply[i] > 0,
            Does::Stays => !self.has(f, kind),
            Does::Favor => true,
            _ => false,
        }
    }
    fn partners(&self) -> Vec<usize> {
        let others: Vec<usize> = (0..3).filter(|&f| self.plays(f) && self.scoring(f)).collect();
        let least = others.iter().map(|&f| self.vp[f]).min().unwrap_or(0);
        others.into_iter().filter(|&f| self.vp[f] == least).collect()
    }
    fn can_activate(&self, f: usize) -> bool {
        self.scoring(f) && self.vp[f] >= 10 && (f != V || (self.n >= 4 && !self.partners().is_empty()))
    }
    fn activate(&mut self, f: usize, suit: usize, n: u8) {
        if f == V { self.tire(HAMMER, n) } else { self.activated[suit] += n }
    }
    fn craft(&mut self, f: usize, c: usize) {
        let kind = KIND[c] as usize;
        let card = &CARDS[kind];
        for s in 0..3 {
            if card.cost[s] > 0 {
                self.activate(f, s, card.cost[s]);
            }
        }
        if card.cost[3] > 0 {
            self.frames.push(Any(kind as u8, card.cost[3]));
        } else {
            self.crafted(f, c);
        }
    }
    fn crafted(&mut self, f: usize, c: usize) {
        let kind = KIND[c] as usize;
        self.say(What::Craft, f, kind as i32, 0, 0);
        match CARDS[kind].does {
            Does::Item(i, points) => {
                self.item_supply[i] -= 1;
                if f == V { self.gain(i) } else { self.crafted[f][i] += 1 }
                self.discard(c);
                self.score(f, if f == E && self.leader != BUILDER as u8 { 1 } else { points });
            }
            Does::Favor => {
                self.discard(c);
                let at: Vec<usize> = (0..CLEARINGS).filter(|&x| self.suits[x] as usize == CARDS[kind].suit).collect();
                self.wipe(f, &at);
            }
            _ => {
                self.known.iter_mut().for_each(|k| *k &= !(1 << c));
                self.loc[c] = PLAY + f as u8;
            }
        }
    }

    // ---------------------------------------------------------------- removing pieces
    /// Take one piece off the map.
    fn lift(&mut self, f: usize, c: usize, piece: usize, n: u8) {
        match piece {
            WARRIOR => {
                self.warriors[c][f] -= n;
                self.supply[f] += n;
            }
            1..=3 => self.built[c][piece - 1] -= n,
            WOODS => self.wood[c] -= n,
            KEEP => self.keep = NONE,
            ROOST => self.roost[c] = false,
            BASE => self.base[c] = NONE,
            _ => self.sympathy[c] = false,
        }
        self.say(What::Remove, f, c as i32, piece as i32, n as i32);
    }
    /// What `f` has there, as `lost` counts it.
    pub fn pieces(&self, f: usize, c: usize) -> [u8; PIECES] {
        let mut x = [0; PIECES];
        if f == V {
            return x;
        }
        x[WARRIOR] = self.warriors[c][f];
        match f {
            M => {
                x[1..4].copy_from_slice(&self.built[c]);
                x[WOODS] = self.wood[c];
                x[KEEP] = (self.keep == c as u8) as u8;
            }
            E => x[ROOST] = self.roost[c] as u8,
            _ => {
                x[BASE] = (self.base[c] != NONE) as u8;
                x[SYMPATHY] = self.sympathy[c] as u8;
            }
        }
        x
    }
    /// Remove all of the enemies of `f` in these clearings.
    fn wipe(&mut self, f: usize, at: &[usize]) {
        let mut gone = Vec::new();
        let mut hurt = false;
        for &c in at {
            hurt |= self.pawn == c as u8 && self.enemies(f, V);
            for x in 0..3 {
                if !self.enemies(f, x) {
                    continue;
                }
                let (p, base) = (self.pieces(x, c), self.base[c]);
                for (i, &n) in p.iter().enumerate().filter(|x| *x.1 > 0) {
                    self.lift(x, c, i, n);
                }
                gone.push(Gone { of: x, by: f, at: c, lost: p, base });
            }
        }
        self.removed(&gone, false, [0; 4]);
        if hurt {
            // on top of the rest: nothing in it depends on the order
            self.frames.push(Damage(3));
        }
    }
    /// Points and what else follows once pieces have been removed. `more`: points for other reasons at the same time.
    fn removed(&mut self, gone: &[Gone], battle: bool, more: [i32; 4]) {
        let mut points = more;
        for x in gone {
            let razed = x.lost[1..].iter().map(|&n| n as i32).sum::<i32>();
            points[x.by] += razed;
            if x.by != V || x.of == V {
                continue;
            }
            let all = razed + x.lost[WARRIOR] as i32;
            let infamy = battle && self.turn == V as u8;
            if self.relation[x.of] == 4 {
                points[V] += if infamy { all } else { 0 };
            } else if x.lost[WARRIOR] > 0 {
                points[V] += if infamy { all - 1 } else { 0 };
                self.relate(x.of, 4);
            }
        }
        // 3.1: whose turn it is comes first
        let start = self.seat[self.turn as usize] as usize;
        for i in 0..self.n {
            let f = self.order[(start + i) % self.n] as usize;
            self.score(f, points[f]);
        }
        let (mut outrage, mut bases, mut hospital) = (Vec::new(), Vec::new(), Vec::new());
        for x in gone {
            if x.lost[SYMPATHY] > 0 && x.by != A {
                outrage.push(Outrage(x.by as u8, x.at as u8));
            }
            if x.lost[BASE] > 0 {
                bases.push(BaseLost(x.base));
            }
            if x.of == M && x.lost[WARRIOR] > 0 {
                hospital.push(Hospital(x.at as u8, x.lost[WARRIOR]));
            }
        }
        let steps = match self.turn as usize {
            A => [bases, outrage, hospital],
            M => [hospital, outrage, bases],
            _ => [outrage, bases, hospital],
        };
        self.frames.extend(steps.into_iter().flatten().rev());
    }

    // ---------------------------------------------------------------- play
    fn run(&mut self, f: Frame) {
        self.frames.push(f);
    }
    fn pop(&mut self) -> Option<usize> {
        self.frames.pop();
        None
    }
    fn go(&mut self, s: Stage) -> Option<usize> {
        self.stage = s;
        self.step = 0;
        None
    }

    pub(crate) fn settle(&mut self) {
        loop {
            self.legal.clear();
            if self.over {
                self.frames.clear();
                self.who = NONE;
                return;
            }
            let asked = match self.frames.last() {
                Some(&f) => self.enter(f),
                None => self.advance(),
            };
            let Some(who) = asked else { continue };
            // only in `redeal`: with these cards, nobody could have begun this
            if self.legal.is_empty() {
                self.who = NONE;
                return;
            }
            if self.legal.len() == 1 {
                let a = self.legal[0] as usize;
                self.act(a);
                continue;
            }
            self.legal.sort_unstable();
            self.who = who as u8;
            return;
        }
    }

    pub fn step(&mut self, a: usize) -> Result<(), String> {
        if self.over {
            return Err("the game is over".into());
        }
        if self.legal.binary_search(&(a as u16)).is_err() || a >= N_ACTIONS {
            return Err(format!("action {a} is not legal"));
        }
        self.events.clear();
        self.act(a);
        self.settle();
        Ok(())
    }

    fn act(&mut self, a: usize) {
        match self.frames.last().copied() {
            Some(f) => self.answer(f, a),
            None => self.do_turn(a),
        }
    }

    /// What there is to choose in a frame; None once it needs nothing more.
    fn enter(&mut self, f: Frame) -> Option<usize> {
        let near = self.near();
        match f {
            Keep => {
                offer!(self, MAPS[self.map as usize].corners.map(|x| (HERE + x.0) as u16));
                Some(M)
            }
            FirstBuildings => {
                let sites = 1 << self.keep | near.adj[self.keep as usize];
                for b in 0..3 {
                    let missing = self.count_built(b) == 0;
                    offer!(self, bits(sites as u32).filter(|&c| missing && self.free(c)).map(|c| (BUILD + b * CLEARINGS + c) as u16));
                }
                if self.legal.is_empty() { self.pop() } else { Some(M) }
            }
            Corner => {
                let corners = MAPS[self.map as usize].corners;
                offer!(self, corners.iter().filter(|x| self.keep == NONE || x.1 == self.keep as usize).map(|x| (HERE + x.0) as u16));
                Some(E)
            }
            Leader => {
                if self.leaders == 0 {
                    self.leaders = 15;
                }
                offer!(self, bits(self.leaders as u32).map(|x| (LEADER + x) as u16));
                Some(E)
            }
            Character => {
                offer!(self, (0..3).map(|x| (CHARACTER + x) as u16));
                Some(V)
            }
            Woods => {
                offer!(self, (0..MAPS[self.map as usize].forests.len()).map(|x| (FOREST + x) as u16));
                Some(V)
            }
            To(f, from) => {
                let (f, from) = (f as usize, from as usize);
                offer!(self, self.neighbours(from).filter(|&to| self.can_go(f, from, to)).map(|to| (TO + to) as u16));
                Some(f)
            }
            Many(f, from, _) => {
                offer!(self, (0..self.warriors[from as usize][f as usize] as usize).map(|n| (COUNT + n) as u16));
                Some(if self.turn == V as u8 { V } else { f as usize })
            }
            March => {
                for c in 0..CLEARINGS {
                    if self.can_leave(M, c) {
                        self.legal.push((FROM + c) as u16);
                    }
                }
                self.legal.push(DONE as u16);
                Some(M)
            }
            Along(from, to) => {
                for f in 0..3 {
                    if self.can_follow(f, from as usize, to as usize) {
                        self.legal.push((TARGET + f) as u16);
                    }
                }
                self.legal.push(DONE as u16);
                Some(V)
            }
            Look | Bank | Deliver => {
                let me = self.turn as usize;
                for x in 0..4 {
                    if x != me && self.plays(x) && (f == Look || self.enemies(me, x)) && (f == Bank || self.hand(x) > 0) {
                        self.legal.push((TARGET + x) as u16);
                    }
                }
                if self.legal.is_empty() { self.pop() } else { Some(me) }
            }
            Tax => {
                let me = self.turn as usize;
                offer!(self, (0..CLEARINGS).filter(|&c| self.warriors[c][me] > 0).map(|c| (HERE + c) as u16));
                Some(me)
            }
            Any(kind, n) => {
                let me = self.turn as usize;
                if n == 0 {
                    self.frames.pop();
                    if let Some(c) = self.find(kind as usize, HAND + me as u8) {
                        self.crafted(me, c);
                    }
                    return None;
                }
                let have = self.crafters(me);
                offer!(self, (0..3).filter(|&s| have[s] > 0).map(|s| (SUIT + s) as u16));
                Some(me)
            }
            PayDominance(c) => {
                let (me, suit) = (self.turn, suit_of(c as usize));
                self.choose(PICK, HAND + me, |x| matches(x, suit));
                Some(me as usize)
            }
            Coalition(_) => {
                let x = self.partners();
                offer!(self, x.iter().map(|&f| (TARGET + f) as u16));
                Some(V)
            }
            Wood | Recruits => {
                let left = if f == Wood { self.wood_left() } else { self.supply[M] };
                let need: u8 = self.due.iter().sum();
                if need == 0 || left == 0 {
                    self.due = [0; CLEARINGS];
                    return self.pop();
                }
                if need <= left {
                    for c in 0..CLEARINGS {
                        let n = std::mem::take(&mut self.due[c]);
                        if n > 0 {
                            self.supplied(f, c, n);
                        }
                    }
                    return self.pop();
                }
                offer!(self, (0..CLEARINGS).filter(|&c| self.due[c] > 0).map(|c| (HERE + c) as u16));
                Some(M)
            }
            PayWood(c, b, left) => {
                let (c, b) = (c as usize, b as usize);
                if left == 0 {
                    let i = self.count_built(b);
                    self.built[c][b] += 1;
                    self.say(What::Place, M, c as i32, 1 + b as i32, 1);
                    self.frames.pop();
                    self.score(M, BUILD_POINTS[b][i]);
                    return None;
                }
                let from = self.linked(c);
                offer!(self, bits(from as u32).filter(|&x| self.wood[x] > 0).map(|x| (HERE + x) as u16));
                Some(M)
            }
            Overtime(c) => {
                let s = self.suits[c as usize] as usize;
                self.choose(PICK, HAND + M as u8, |x| matches(x, s));
                Some(M)
            }
            Supporters(s, n) => {
                if n == 0 {
                    return self.pop();
                }
                let all: Vec<usize> = self.cards(SUPPORT).filter(|&c| matches(c, s as usize)).collect();
                if all.len() == n as usize {
                    all.iter().for_each(|&c| self.spend(A, c));
                    return self.pop();
                }
                // fewer only in `redeal`: then there is nothing to choose, and it deals again
                if all.len() > n as usize {
                    self.choose(PICK, SUPPORT, |x| matches(x, s as usize));
                }
                Some(A)
            }
            Uprising(c) => {
                self.frames.pop();
                self.wipe(A, &[c as usize]);
                None
            }
            Rise(c) => {
                self.frames.pop();
                let (c, s) = (c as usize, self.suits[c as usize]);
                self.base[c] = s;
                self.say(What::Place, A, c as i32, BASE as i32, 1);
                let n = (0..CLEARINGS).filter(|&x| self.sympathy[x] && self.suits[x] == s).count();
                self.place(A, c, n as u8);
                self.train();
                None
            }
            Sympathy(c) => {
                self.frames.pop();
                self.sympathize(c as usize);
                None
            }
            BaseLost(s) => {
                self.frames.pop();
                for c in 0..DECK {
                    if self.loc[c] == SUPPORT && matches(c, s as usize) {
                        self.say(What::Discard, A, KIND[c] as i32, 1, 1);
                        self.discard(c);
                    }
                }
                let n = self.officers.div_ceil(2);
                self.officers -= n;
                self.supply[A] += n;
                self.frames.push(Trim);
                None
            }
            Trim => {
                if self.bases() > 0 || self.held(SUPPORT) <= 5 {
                    return self.pop();
                }
                self.choose(PICK, SUPPORT, |_| true);
                Some(A)
            }
            Outrage(f, c) => {
                let (f, s) = (f as usize, self.suits[c as usize] as usize);
                self.choose(PICK, HAND + f as u8, |x| matches(x, s));
                if self.legal.is_empty() {
                    self.frames.pop();
                    if self.hand(f) > 0 {
                        let hand = self.mask(HAND + f as u8);
                        self.known[A] |= hand;
                        self.say(What::Shown, f, A as i32, 0, 0);
                    }
                    self.say(What::Outrage, f, c as i32, 0, 0);
                    self.draw_supporter();
                    return None;
                }
                Some(f)
            }
            Hospital(c, _) => {
                if self.keep != NONE {
                    let s = self.suits[c as usize] as usize;
                    self.choose(PICK, HAND + M as u8, |x| matches(x, s));
                }
                if self.legal.is_empty() {
                    return self.pop();
                }
                self.legal.push(DONE as u16);
                Some(M)
            }
            Damage(n) => self.pick_items(n, self.some_items(&[0, 1])),
            Refresh(n) => self.pick_items(n, self.some_items(&[1, 3])),
            Mend(n, end) => {
                let x = self.some_items(&[2, 3]);
                let asked = self.pick_items(n, x);
                if asked.is_none() && end {
                    self.stage = Stage::Dusk;
                    self.step = 0;
                }
                asked
            }
            AidWho(_) => {
                let c = self.camp().unwrap();
                offer!(self, (0..3).filter(|&f| self.present(f, c)).map(|f| (TARGET + f) as u16));
                Some(V)
            }
            AidWith(..) => {
                let x = self.some_items(&[0]);
                self.choose_items(x);
                Some(V)
            }
            AidTake(f) => {
                for i in 0..8 {
                    if self.crafted[f as usize][i] > 0 {
                        self.legal.push((ITEM + 4 * i) as u16);
                    }
                }
                if self.legal.is_empty() {
                    self.frames.pop();
                    self.improve(f as usize);
                    return None;
                }
                self.legal.push(DONE as u16);
                Some(V)
            }
            Reward(_) => {
                if self.scoring(V) {
                    self.legal.push(REWARD as u16);
                }
                self.legal.push((REWARD + 1) as u16);
                Some(V)
            }
            Steal => {
                let c = self.camp().unwrap();
                offer!(self, (0..3).filter(|&f| self.present(f, c) && self.hand(f) > 0).map(|f| (TARGET + f) as u16));
                Some(V)
            }
            Labor => {
                let s = self.suits[self.camp().unwrap()] as usize;
                self.choose(PICK, DISCARD, |x| matches(x, s));
                Some(V)
            }
            Strike => {
                let c = self.camp().unwrap();
                offer!(self, (0..3).filter(|&f| self.enemies(V, f) && self.present(f, c)).map(|f| (TARGET + f) as u16));
                Some(V)
            }
            StrikeAt(f) => {
                let x = self.pieces(f as usize, self.camp().unwrap());
                if x[WARRIOR] > 0 {
                    self.legal.push(PIECE as u16);
                } else {
                    offer!(self, (1..PIECES).filter(|&i| x[i] > 0).map(|i| (PIECE + i) as u16));
                }
                Some(V)
            }
            Against(f, c) => {
                let f = f as usize;
                offer!(self, (0..4).filter(|&x| self.enemies(f, x) && self.present(x, c as usize)).map(|x| (TARGET + x) as u16));
                Some(f)
            }
            Battle => self.fight(),
        }
    }

    /// Pick `n` of these items, or all if there are no more.
    fn pick_items(&mut self, n: u8, of: [[u8; 4]; 8]) -> Option<usize> {
        if n == 0 || of.iter().flatten().all(|&x| x == 0) {
            return self.pop();
        }
        self.choose_items(of);
        Some(V)
    }

    fn supplied(&mut self, f: Frame, c: usize, n: u8) {
        if f == Wood {
            self.wood[c] += n;
            self.say(What::Place, M, c as i32, WOODS as i32, n as i32);
        } else {
            self.place(M, c, n);
        }
    }
    fn train(&mut self) {
        if self.supply[A] > 0 {
            self.supply[A] -= 1;
            self.officers += 1;
            self.say(What::Train, A, 0, 0, 1);
        }
    }
    pub(crate) fn sympathize(&mut self, c: usize) {
        let i = self.sympathies();
        self.sympathy[c] = true;
        self.say(What::Place, A, c as i32, SYMPATHY as i32, 1);
        self.score(A, SYMPATHY_POINTS[i]);
    }
    /// 9.2.9.1, after an Aid.
    fn improve(&mut self, f: usize) {
        let r = self.relation[f] as usize;
        if r == 3 {
            self.score(V, 2);
        } else if r < 3 {
            self.aids[f] += 1;
            let (need, points) = RELATION_STEPS[r];
            if self.aids[f] >= need {
                self.aids[f] = 0;
                self.relate(f, r as u8 + 1);
                self.score(V, points);
            }
        }
    }
    fn start_battle(&mut self, f: usize, c: usize, def: usize) {
        self.battle = crate::state::Battle { at: c as u8, att: f as u8, def: def as u8, ally: NONE, base: NONE, ..Default::default() };
        self.say(What::Battle, f, c as i32, def as i32, 0);
        self.run(Battle);
    }
    fn lead(&mut self, l: usize) {
        self.leader = l as u8;
        self.leaders &= !(1 << l);
        self.say(What::Lead, E, l as i32, 0, 0);
    }

    fn answer(&mut self, f: Frame, a: usize) {
        // most are over once answered; those that aren't go back
        self.frames.pop();
        let here = a.wrapping_sub(HERE);
        let target = a.wrapping_sub(TARGET);
        let me = self.turn as usize;
        match f {
            Keep => {
                self.keep = here as u8;
                self.say(What::Place, M, here as i32, KEEP as i32, 1);
                let far = MAPS[self.map as usize].corners.iter().find(|x| x.0 == here).unwrap().1;
                for c in (0..CLEARINGS).filter(|&c| c != far) {
                    self.place(M, c, 1);
                }
            }
            FirstBuildings => {
                self.run(f);
                let x = a - BUILD;
                self.built[x % CLEARINGS][x / CLEARINGS] += 1;
                self.say(What::Place, M, (x % CLEARINGS) as i32, 1 + (x / CLEARINGS) as i32, 1);
            }
            Corner => {
                self.roost[here] = true;
                self.say(What::Place, E, here as i32, ROOST as i32, 1);
                self.place(E, here, 6);
            }
            Leader => self.lead(a - LEADER),
            Character => {
                self.character = (a - CHARACTER) as u8;
                for i in CHARACTERS[a - CHARACTER].1 {
                    self.items[i][0] += 1;
                }
                for i in 0..3 {
                    self.open_quest(i);
                }
            }
            Woods => self.pawn = (CLEARINGS + a - FOREST) as u8,
            To(f, from) => {
                let to = a - TO;
                if self.warriors[from as usize][f as usize] == 1 {
                    self.walk(f as usize, from as usize, to, 1);
                } else {
                    self.run(Many(f, from, to as u8));
                }
            }
            Many(f, from, to) => self.walk(f as usize, from as usize, to as usize, (a - COUNT + 1) as u8),
            March => {
                if a != DONE {
                    self.run(To(M as u8, (a - FROM) as u8));
                }
            }
            Along(from, to) => {
                if a != DONE {
                    self.run(Many(target as u8, from, to));
                }
            }
            Look => {
                let hand = self.mask(HAND + target as u8);
                self.known[me] |= hand;
                self.say(What::Shown, target, me as i32, 0, 0);
            }
            Bank => self.draw(target),
            Deliver => {
                self.rob(target, me);
                self.score(target, 1);
            }
            Tax => {
                self.lift(me, here, WARRIOR, 1);
                self.draw(me);
                if me == M {
                    self.run(Hospital(here as u8, 1));
                }
            }
            Any(kind, n) => {
                self.activate(me, a - SUIT, 1);
                self.run(Any(kind, n - 1));
            }
            PayDominance(c) => {
                let x = self.find(a - PICK, HAND + me as u8).unwrap();
                self.spend(me, x);
                self.loc[c as usize] = HAND + me as u8;
                self.known.iter_mut().for_each(|k| *k |= 1 << c);
                self.say(What::Take, me, KIND[c as usize] as i32, 0, 0);
            }
            Coalition(c) => {
                self.loc[c as usize] = PLAY + V as u8;
                self.known.iter_mut().for_each(|k| *k &= !(1 << c));
                self.coalition = target as u8;
                self.say(What::Dominance, V, suit_of(c as usize) as i32, target as i32, 0);
                if self.relation[target] == 4 {
                    self.relate(target, 0); // 9.2.9.3.4
                }
            }
            Wood | Recruits => {
                self.run(f);
                self.due[here] -= 1;
                self.supplied(f, here, 1);
            }
            PayWood(c, b, left) => {
                self.wood[here] -= 1;
                self.say(What::Spend, M, -1, here as i32, 1);
                self.run(PayWood(c, b, left - 1));
            }
            Overtime(c) => {
                let x = self.find(a - PICK, HAND + M as u8).unwrap();
                self.spend(M, x);
                self.supplied(Wood, c as usize, 1);
            }
            Supporters(s, n) => {
                let x = self.find(a - PICK, SUPPORT).unwrap();
                self.spend(A, x);
                self.run(Supporters(s, n - 1));
            }
            Trim => {
                self.run(f);
                let x = self.find(a - PICK, SUPPORT).unwrap();
                self.say(What::Discard, A, (a - PICK) as i32, 1, 1);
                self.discard(x);
            }
            Outrage(p, c) => {
                let x = self.find(a - PICK, HAND + p).unwrap();
                self.say(What::Outrage, p as usize, c as i32, 0, 1);
                self.support(x, p as usize);
            }
            Hospital(_, n) => {
                if a != DONE {
                    let x = self.find(a - PICK, HAND + M as u8).unwrap();
                    self.spend(M, x);
                    self.say(What::Heal, M, self.keep as i32, 0, n as i32);
                    self.place(M, self.keep as usize, n);
                }
            }
            Damage(n) => {
                self.run(Damage(n - 1));
                self.damage((a - ITEM) / 4, (a - ITEM) % 4);
            }
            Refresh(n) => {
                self.run(Refresh(n - 1));
                let (i, s) = ((a - ITEM) / 4, (a - ITEM) % 4);
                self.items[i][s] -= 1;
                self.items[i][s - 1] += 1;
                self.say(What::Refresh, V, i as i32, 0, 1);
            }
            Mend(n, end) => {
                self.run(Mend(n - 1, end));
                let (i, s) = ((a - ITEM) / 4, (a - ITEM) % 4);
                self.items[i][s] -= 1;
                self.items[i][s - 2] += 1;
                self.say(What::Repair, V, i as i32, 0, 1);
            }
            AidWho(c) => self.run(AidWith(c, target as u8)),
            AidWith(c, f) => {
                self.tire((a - ITEM) / 4, 1);
                self.whisper(What::Aid, V, c as usize, f as i32);
                self.hand_over(c as usize, V, HAND + f, f as usize);
                self.run(AidTake(f));
            }
            AidTake(f) => {
                if a != DONE {
                    let i = (a - ITEM) / 4;
                    self.crafted[f as usize][i] -= 1;
                    self.gain(i);
                }
                self.improve(f as usize);
            }
            Reward(q) => {
                let s = QUESTS[q as usize].0;
                self.quests_done |= 1 << q;
                self.say(What::Quest, V, q as i32, 0, (a - REWARD) as i32);
                if a == REWARD {
                    self.score(V, bits(self.quests_done as u32).filter(|&x| QUESTS[x].0 == s).count() as i32);
                } else {
                    self.draw(V);
                    self.draw(V);
                }
                let i = self.open.iter().position(|&x| x == q).unwrap();
                self.open_quest(i);
            }
            Steal => self.rob(target, V),
            Labor => {
                let x = self.find(a - PICK, DISCARD).unwrap();
                self.loc[x] = HAND + V as u8;
                self.known.iter_mut().for_each(|k| *k |= 1 << x);
                self.say(What::Take, V, (a - PICK) as i32, 0, 0);
            }
            Strike => self.run(StrikeAt(target as u8)),
            StrikeAt(f) => {
                let c = self.camp().unwrap();
                let mut lost = [0; PIECES];
                lost[a - PIECE] = 1;
                let base = self.base[c];
                self.lift(f as usize, c, a - PIECE, 1);
                self.removed(&[Gone { of: f as usize, by: V, at: c, lost, base }], false, [0; 4]);
            }
            Against(f, c) => self.start_battle(f as usize, c as usize, target),
            Battle => {
                self.run(f);
                self.fight_on(a);
            }
            Uprising(_) | Rise(_) | Sympathy(_) | BaseLost(_) => unreachable!(),
        }
    }

    fn open_quest(&mut self, i: usize) {
        self.open[i] = NONE;
        if self.quest_n > 0 {
            self.quest_n -= 1;
            self.open[i] = self.quests[self.quest_n as usize];
        }
    }
    /// A random card from one hand to another.
    fn rob(&mut self, from: usize, to: usize) {
        let n = self.hand(from);
        if n == 0 {
            return;
        }
        let i = self.rng.below(n);
        let c = self.cards(HAND + from as u8).nth(i).unwrap();
        self.whisper(What::Steal, to, c, from as i32);
        self.hand_over(c, from, HAND + to as u8, to);
    }

    // ---------------------------------------------------------------- battle (4.3)
    fn ambushes(&self, f: usize, c: usize) -> bool {
        let s = self.suits[c] as usize;
        self.cards(HAND + f as u8).any(|x| CARDS[KIND[x] as usize].does == Does::Ambush && matches(x, s))
    }
    fn offer_ambush(&mut self, f: usize) -> Option<usize> {
        let s = self.suits[self.battle.at as usize] as usize;
        self.choose(PICK, HAND + f as u8, |x| CARDS[KIND[x] as usize].does == Does::Ambush && matches(x, s));
        self.legal.push(DONE as u16);
        Some(f)
    }
    /// The most rolled hits that a side can deal (4.3.3.1).
    fn most(&self, f: usize) -> u8 {
        let b = &self.battle;
        if f != V {
            return self.warriors[b.at as usize][f];
        }
        self.whole(SWORD) + if b.ally != NONE && b.att == V as u8 { self.warriors[b.at as usize][b.ally as usize] } else { 0 }
    }
    fn fight(&mut self) -> Option<usize> {
        let b = self.battle;
        let (c, att, def) = (b.at as usize, b.att as usize, b.def as usize);
        match b.step {
            0 => {
                if att == V {
                    offer!(self, (0..3).filter(|&f| f != def && self.plays(f) && self.relation[f] == 3 && self.warriors[c][f] > 0).map(|f| (TARGET + f) as u16));
                }
                if self.legal.is_empty() {
                    self.battle.step = 1;
                    return None;
                }
                self.legal.push(DONE as u16);
                Some(V)
            }
            1 => {
                if self.has(att, SCOUTING) || !self.ambushes(def, c) {
                    self.battle.step = 5;
                    return None;
                }
                self.offer_ambush(def)
            }
            2 => {
                if !self.ambushes(att, c) {
                    self.battle.step = 3;
                    return None;
                }
                self.offer_ambush(att)
            }
            3 => {
                self.battle.hits = [2, 0];
                self.battle.step = 4;
                None
            }
            4 | 8 => self.take_hits(),
            5 => {
                // after an ambush: are there any attackers left?
                let left = att == V || self.warriors[c][att] > 0;
                self.battle.step = if left { 6 } else { 9 };
                None
            }
            6 => {
                let d = [self.rng.below(4) as u8, self.rng.below(4) as u8];
                let (low, high) = (d[0].min(d[1]), d[0].max(d[1]));
                let (x, y) = if def == A { (low, high) } else { (high, low) };
                let b = &mut self.battle;
                b.dice = d;
                b.step = 7;
                self.battle.rolled = [x.min(self.most(att)), y.min(self.most(def))];
                let bare = if def == V { self.whole(SWORD) == 0 } else { self.warriors[c][def] == 0 };
                self.battle.extra = [bare as u8 + (att == E && self.leader == COMMANDER as u8) as u8, 0];
                self.say(What::Roll, att, d[0] as i32, d[1] as i32, 0);
                None
            }
            7 => {
                if b.passed == 2 {
                    self.battle.step = 8;
                    self.battle.hits = [b.rolled[1] + b.extra[1], b.rolled[0] + b.extra[0]];
                    let h = self.battle.hits;
                    self.say(What::Hits, att, h[0] as i32, h[1] as i32, 0);
                    return None;
                }
                let f = [att, def][b.side as usize];
                if self.ready(f, ARMORERS) && b.rolled[1 - b.side as usize] > 0 {
                    self.legal.push((USE + ARMORERS) as u16);
                }
                let own = if b.side == 0 { BRUTAL } else { SAPPERS };
                if self.ready(f, own) {
                    self.legal.push((USE + own) as u16);
                }
                self.legal.push(DONE as u16);
                Some(f)
            }
            _ => {
                self.frames.pop();
                if b.shared[0] > b.shared[1] {
                    self.relate(b.ally as usize, 4); // 9.2.9.2.4
                }
                None
            }
        }
    }
    /// Whose pieces take the hits of a side.
    fn take_hits(&mut self) -> Option<usize> {
        let b = self.battle;
        let c = b.at as usize;
        for side in 0..2 {
            let f = [b.att, b.def][side] as usize;
            let left = b.hits[side];
            if left == 0 {
                continue;
            }
            if f == V {
                let x = self.some_items(&[0, 1]);
                self.choose_items(x);
                if side == 0 && b.ally != NONE && self.warriors[c][b.ally as usize] > 0 {
                    self.legal.push(PIECE as u16);
                }
                if self.legal.is_empty() {
                    self.battle.hits[side] = 0;
                    return None;
                }
                return Some(V);
            }
            let x = self.pieces(f, c);
            let n = x[WARRIOR].min(left);
            if n > 0 {
                self.hit(side, WARRIOR, n);
                return None;
            }
            if x.iter().sum::<u8>() <= left {
                for (i, &n) in x.iter().enumerate().filter(|x| *x.1 > 0) {
                    self.hit(side, i, n);
                }
                self.battle.hits[side] = 0;
                return None;
            }
            offer!(self, (1..PIECES).filter(|&i| x[i] > 0).map(|i| (PIECE + i) as u16));
            return Some(f);
        }
        // everybody has taken theirs: now it counts, all at once
        let (att, def) = (b.att as usize, b.def as usize);
        let mut gone = vec![Gone { of: att, by: def, at: c, lost: b.lost[0], base: b.base }, Gone { of: def, by: att, at: c, lost: b.lost[1], base: b.base }];
        if b.ally != NONE {
            gone.push(Gone { of: b.ally as usize, by: def, at: c, lost: b.lost[2], base: NONE });
        }
        let mut more = [0; 4];
        for (side, f) in [(0, att), (1, def)] {
            let razed = b.lost[1 - side][1..].iter().any(|&n| n > 0);
            if razed && !b.razed[side] {
                self.battle.razed[side] = true;
                more[f] += (f == E && self.leader == DESPOT as u8) as i32;
            }
        }
        self.battle.lost = [[0; PIECES]; 3];
        self.battle.step = if b.step == 4 { 5 } else { 9 };
        self.removed(&gone, true, more);
        None
    }
    fn hit(&mut self, side: usize, piece: usize, n: u8) {
        let c = self.battle.at as usize;
        let f = [self.battle.att, self.battle.def][side] as usize;
        if piece == BASE {
            self.battle.base = self.base[c];
        }
        self.battle.lost[side][piece] += n;
        self.battle.hits[side] = self.battle.hits[side].saturating_sub(n);
        self.lift(f, c, piece, n);
    }
    fn fight_on(&mut self, a: usize) {
        let b = self.battle;
        let (att, def) = (b.att as usize, b.def as usize);
        match b.step {
            0 => {
                if a != DONE {
                    self.battle.ally = (a - TARGET) as u8;
                }
                self.battle.step = 1;
            }
            1 | 2 => {
                if a == DONE {
                    self.battle.step = if b.step == 1 { 5 } else { 3 };
                    return;
                }
                let f = if b.step == 1 { def } else { att };
                let c = self.find(a - PICK, HAND + f as u8).unwrap();
                self.say(What::Ambush, f, (a - PICK) as i32, 0, 0);
                self.discard(c);
                self.battle.step = if b.step == 1 { 2 } else { 5 };
            }
            7 => {
                let side = b.side as usize;
                let f = [att, def][side];
                if a == DONE {
                    self.battle.passed += 1;
                    self.battle.side = 1 - b.side;
                    return;
                }
                self.battle.passed = 0;
                let kind = a - USE;
                self.mark_used(f, kind);
                match kind {
                    ARMORERS => self.battle.rolled[1 - side] = 0,
                    _ => self.battle.extra[side] += 1,
                }
                if kind == BRUTAL {
                    self.score(def, 1);
                } else if let Some(c) = self.find(kind, PLAY + f as u8) {
                    self.discard(c);
                }
            }
            _ => {
                let side = (b.hits[0] == 0) as usize;
                if a >= ITEM {
                    self.damage((a - ITEM) / 4, (a - ITEM) % 4);
                    self.battle.hits[side] -= 1;
                    self.battle.shared[1] += 1;
                } else if [att, def][side] == V {
                    let f = b.ally as usize;
                    self.battle.lost[2][WARRIOR] += 1;
                    self.battle.hits[side] -= 1;
                    self.battle.shared[0] += 1;
                    self.lift(f, b.at as usize, WARRIOR, 1);
                } else {
                    self.hit(side, a - PIECE, 1);
                }
            }
        }
    }

    // ---------------------------------------------------------------- the turn
    fn offer_birdsong(&mut self, f: usize) {
        if self.ready(f, DELIVER) && (0..4).any(|x| self.enemies(f, x) && self.hand(x) > 0) {
            self.legal.push((USE + DELIVER) as u16);
        }
        if self.ready(f, CLAIM) {
            self.legal.push((USE + CLAIM) as u16);
        }
    }
    fn offer_battles(&mut self, f: usize) {
        offer!(self, (0..CLEARINGS).filter(|&c| self.can_battle(f, c)).map(|c| (BATTLE + c) as u16));
    }
    fn offer_moves(&mut self, f: usize) {
        offer!(self, (0..CLEARINGS).filter(|&c| self.can_leave(f, c)).map(|c| (FROM + c) as u16));
    }
    /// What every faction can do in Daylight, besides its own actions.
    fn offer_daylight(&mut self, f: usize, craft: bool) {
        let (hand, active) = (HAND + f as u8, self.can_activate(f));
        let have = craft && self.crafters(f).iter().any(|&n| n > 0);
        let mut seen = 0u64;
        for c in 0..DECK {
            let k = KIND[c] as usize;
            if self.loc[c] == hand && seen >> k & 1 == 0 {
                seen |= 1 << k;
                if (have && self.craftable(f, k)) || (active && CARDS[k].does == Does::Dominance) {
                    self.legal.push((CRAFT + k) as u16);
                }
            } else if self.loc[c] == AVAILABLE && self.cards(hand).any(|x| matches(x, CARDS[k].suit)) {
                self.legal.push((TAKE + k) as u16);
            }
        }
        if self.ready(f, CODEBREAKERS) && (0..4).any(|x| x != f && self.plays(x) && self.hand(x) > 0) {
            self.legal.push((USE + CODEBREAKERS) as u16);
        }
        if self.ready(f, TAX) && f != V && (0..CLEARINGS).any(|c| self.warriors[c][f] > 0) {
            self.legal.push((USE + TAX) as u16);
        }
    }
    /// Carry out a choice that isn't particular to a faction's own actions. False if it is.
    fn common(&mut self, f: usize, a: usize) -> bool {
        match a {
            CRAFT..ORDER => {
                let k = a - CRAFT;
                let c = self.find(k, HAND + f as u8).unwrap();
                if CARDS[k].does != Does::Dominance {
                    self.craft(f, c);
                } else if f == V {
                    self.run(Coalition(c as u8));
                } else {
                    self.known.iter_mut().for_each(|x| *x &= !(1 << c));
                    self.loc[c] = PLAY + f as u8;
                    self.dominance[f] = CARDS[k].suit as u8;
                    self.say(What::Dominance, f, CARDS[k].suit as i32, -1, 0);
                }
            }
            TAKE..HERE => {
                let c = self.find(a - TAKE, AVAILABLE).unwrap();
                self.run(PayDominance(c as u8));
            }
            USE..TAKE => {
                let k = a - USE;
                self.mark_used(f, k);
                match k {
                    CODEBREAKERS => self.run(Look),
                    TAX => self.run(Tax),
                    DELIVER => self.run(Deliver),
                    BANK => {
                        self.draw(f);
                        self.run(Bank);
                    }
                    _ => {
                        let c = self.find(k, PLAY + f as u8).unwrap();
                        self.discard(c);
                        self.score(f, self.ruled(f) as i32);
                    }
                }
            }
            _ => return false,
        }
        true
    }
    /// Go on with the turn until there is something to choose.
    fn advance(&mut self) -> Option<usize> {
        let f = self.turn as usize;
        match self.stage {
            Stage::Begin => {
                self.actions = 3;
                (self.acted, self.recruited, self.activated, self.used) = (false, false, [0; 3], 0);
                (self.obeyed, self.viziers) = (0, 0);
                self.say(What::Turn, f, self.turns as i32, 0, 0);
                if self.dominates(f) {
                    self.win(f);
                }
                self.go(Stage::Dawn)
            }
            Stage::Dawn => {
                let bank = self.ready(f, BANK);
                if bank {
                    self.legal.push((USE + BANK) as u16);
                }
                self.offer_birdsong(f);
                if self.legal.is_empty() {
                    return self.go(Stage::Birdsong);
                }
                self.legal.push(DONE as u16);
                Some(f)
            }
            Stage::Birdsong => self.birdsong(f),
            Stage::Morning => {
                if f == E {
                    self.offer_birdsong(f);
                }
                if self.legal.is_empty() {
                    return self.go(Stage::Noon);
                }
                self.legal.push(DONE as u16);
                Some(f)
            }
            Stage::Noon => {
                if self.ready(f, WARREN) {
                    self.offer_battles(f);
                }
                if self.legal.is_empty() {
                    return self.go(Stage::Daylight);
                }
                self.legal.push(DONE as u16);
                Some(f)
            }
            Stage::Daylight => {
                self.offer_daylight(f, f != M || !self.acted);
                match f {
                    M => self.offer_marquise(),
                    A => self.offer_alliance(),
                    V => self.offer_vagabond(),
                    _ => {}
                }
                self.legal.push(DONE as u16);
                Some(f)
            }
            Stage::Decree(col) => self.offer_decree(col as usize),
            Stage::Dusk => {
                if self.ready(f, COBBLER) && f != V {
                    self.offer_moves(f);
                }
                if self.ready(f, COBBLER) && f == V {
                    self.offer_strolls(0);
                }
                if self.legal.is_empty() {
                    return self.go(Stage::Evening);
                }
                self.legal.push(DONE as u16);
                Some(f)
            }
            Stage::Evening => match f {
                E => {
                    self.score(E, ROOST_POINTS[self.roosts()]);
                    self.go(Stage::Draw)
                }
                A if (self.step as u32) < self.officers as u32 => {
                    self.offer_moves(A);
                    self.offer_battles(A);
                    for c in 0..CLEARINGS {
                        if self.base[c] != NONE && self.supply[A] > 0 {
                            self.legal.push((HERE + c) as u16);
                        }
                        if self.warriors[c][A] > 0 && !self.sympathy[c] && self.may_place(A, c) && self.sympathies() < 10 {
                            self.legal.push((ORGANIZE + c) as u16);
                        }
                    }
                    self.legal.push(DONE as u16);
                    Some(A)
                }
                V => {
                    self.aids = [0; 3];
                    if self.pawn >= 12 && self.items.iter().any(|x| x[2] + x[3] > 0) {
                        for x in self.items.iter_mut() {
                            x[0] += x[2] + x[3];
                            (x[2], x[3]) = (0, 0);
                        }
                        self.say(What::Rest, V, 0, 0, 0);
                    }
                    self.go(Stage::Draw)
                }
                _ => self.go(Stage::Draw),
            },
            Stage::Draw => {
                for _ in 0..self.draws(f) {
                    self.draw(f);
                }
                self.go(Stage::Discard)
            }
            Stage::Discard => {
                if self.hand(f) <= 5 {
                    return self.go(if f == V { Stage::Pack } else { Stage::End });
                }
                self.choose(PICK, HAND + f as u8, |_| true);
                Some(f)
            }
            Stage::Pack => {
                if self.carried() <= self.capacity() {
                    return self.go(Stage::End);
                }
                let mut x = self.items;
                (0..8).for_each(|i| x[i][0] -= self.on_track(i));
                self.choose_items(x);
                Some(V)
            }
            Stage::End => {
                let i = self.seat[f] as usize;
                self.turn = self.order[(i + 1) % self.n];
                self.turns += 1;
                if self.turns >= self.limit {
                    self.over = true;
                }
                self.go(Stage::Begin)
            }
        }
    }
    /// How many cards a faction draws in the Evening.
    pub fn draws(&self, f: usize) -> usize {
        1 + match f {
            M => [3, 5].iter().filter(|&&n| self.count_built(2) >= n).count(),
            E => [3, 6].iter().filter(|&&n| self.roosts() >= n).count(),
            A => self.bases(),
            _ => self.on_track(COINS) as usize,
        }
    }

    fn birdsong(&mut self, f: usize) -> Option<usize> {
        match f {
            M => {
                self.due = std::array::from_fn(|c| self.built[c][0]);
                self.go(Stage::Morning);
                self.run(Wood);
                None
            }
            E => match self.step {
                0 => {
                    if self.hand(E) == 0 {
                        self.draw(E);
                    }
                    self.step = 1;
                    None
                }
                // 1: the first card, 2: the second, 3: the second after a bird
                1..=3 => {
                    let bird = self.step == 3;
                    for col in 0..4 {
                        self.choose(ORDER + col * KINDS, HAND + E as u8, |c| !(bird && suit_of(c) == BIRD));
                    }
                    if self.legal.is_empty() {
                        self.step = 4;
                        return None;
                    }
                    if self.step > 1 {
                        self.legal.push(DONE as u16);
                    }
                    Some(E)
                }
                _ => {
                    if self.roosts() > 0 {
                        return self.go(Stage::Morning);
                    }
                    let crowd = |c: usize| self.warriors[c].iter().sum::<u8>();
                    let sites: Vec<usize> = (0..CLEARINGS).filter(|&c| self.free(c) && self.may_place(E, c)).collect();
                    let least = sites.iter().map(|&c| crowd(c)).min();
                    offer!(self, sites.iter().filter(|&&c| Some(crowd(c)) == least).map(|&c| (HERE + c) as u16));
                    if self.legal.is_empty() {
                        return self.go(Stage::Morning);
                    }
                    Some(E)
                }
            },
            A => {
                if self.step == 0 {
                    for c in 0..CLEARINGS {
                        let s = self.suits[c];
                        if self.sympathy[c] && !self.base.contains(&s) && self.count_fitting(SUPPORT, s as usize) >= 2 {
                            self.legal.push((REVOLT + c) as u16);
                        }
                    }
                }
                let placed = self.sympathies();
                if placed < 10 {
                    for c in 0..CLEARINGS {
                        if self.can_spread(c) && self.count_fitting(SUPPORT, self.suits[c] as usize) >= self.spread_cost(c) as usize {
                            self.legal.push((SPREAD + c) as u16);
                        }
                    }
                }
                // after a revolt it may rule more than when it could last use a card
                if !self.legal.is_empty() || self.acted {
                    self.offer_birdsong(A);
                }
                if self.legal.is_empty() {
                    return self.go(Stage::Morning);
                }
                self.legal.push(DONE as u16);
                Some(A)
            }
            _ => {
                if self.step == 0 {
                    self.step = 1;
                    self.run(Refresh(2 * self.on_track(TEA) + 3));
                    return None;
                }
                self.offer_strolls(0);
                if self.pawn < 12 {
                    offer!(self, bits(self.near().woods[self.pawn as usize] as u32).map(|x| (FOREST + x) as u16));
                } else {
                    offer!(self, bits(self.near().beside[self.pawn as usize - 12] as u32).map(|x| (FOREST + x) as u16));
                }
                self.legal.push(DONE as u16);
                Some(V)
            }
        }
    }
    pub fn can_spread(&self, c: usize) -> bool {
        !self.sympathy[c] && self.may_place(A, c) && (self.sympathies() == 0 || self.neighbours(c).any(|x| self.sympathy[x]))
    }
    pub fn martial_law(&self, c: usize) -> bool {
        self.warriors[c][M] >= 3 || self.warriors[c][E] >= 3
    }
    pub fn spread_cost(&self, c: usize) -> u8 {
        SYMPATHY_COST[self.sympathies().min(9)] + self.martial_law(c) as u8
    }
    /// Clearings that the pawn can go to; `boots`: at that price, or 0 for free but for hostile warriors' extra one.
    fn offer_strolls(&mut self, boots: u8) {
        let at = self.pawn as usize;
        let to = if at < 12 { self.near().adj[at] } else { self.near().around[at - 12] };
        for c in bits(to as u32) {
            // a slip is always free (9.4.2), and so is Cobbler's move but for the extra boot
            let need = if self.stage == Stage::Birdsong { 0 } else { boots + self.boots(c) - 1 };
            if self.up(BOOT) >= need {
                self.legal.push((TO + c) as u16);
            }
        }
    }

    fn offer_marquise(&mut self) {
        if self.actions == 0 {
            // only then: spending the card earlier changes nothing
            self.choose(EXTRA, HAND + M as u8, |c| suit_of(c) == BIRD);
            return;
        }
        self.offer_moves(M);
        self.offer_battles(M);
        if !self.recruited && self.supply[M] > 0 && self.count_built(2) > 0 {
            self.legal.push(RECRUIT as u16);
        }
        for c in 0..CLEARINGS {
            for b in 0..3 {
                if self.can_build(c, b) {
                    self.legal.push((BUILD + b * CLEARINGS + c) as u16);
                }
            }
            if self.built[c][0] > 0 && self.wood_left() > 0 && self.count_fitting(HAND + M as u8, self.suits[c] as usize) > 0 {
                self.legal.push((OVERWORK + c) as u16);
            }
        }
    }
    fn offer_alliance(&mut self) {
        self.choose(MOBILIZE, HAND + A as u8, |_| true);
        if self.supply[A] > 0 {
            let bases = self.base;
            self.choose(TRAIN, HAND + A as u8, |c| bases.iter().any(|&b| b != NONE && matches(c, b as usize)));
        }
    }
    fn offer_vagabond(&mut self) {
        self.offer_strolls(1);
        if self.up(HAMMER) > 0 && self.items.iter().any(|x| x[2] + x[3] > 0) {
            self.legal.push(REPAIR as u16);
        }
        let torch = self.up(TORCH) > 0;
        if torch && self.character == RANGER as u8 && self.items.iter().any(|x| x[2] + x[3] > 0) {
            self.legal.push(SPECIAL as u16);
        }
        let Some(c) = self.camp() else { return };
        let s = self.suits[c] as usize;
        if self.up(SWORD) > 0 && self.can_battle(V, c) {
            self.legal.push((BATTLE + c) as u16);
        }
        if torch && self.ruin[c] != NONE {
            self.legal.push(EXPLORE as u16);
        }
        if self.items.iter().any(|x| x[0] > 0) && (0..3).any(|f| self.present(f, c)) {
            self.choose(AID, HAND + V as u8, |x| matches(x, s));
        }
        for q in self.open.into_iter().filter(|&q| q != NONE) {
            let (suit, _, [i, j]) = QUESTS[q as usize];
            if suit == s && self.up(i) > 0 && self.up(j) > (i == j) as u8 {
                self.legal.push((QUEST + q as usize) as u16);
            }
        }
        if self.up(CROSSBOW) > 0 && (0..3).any(|f| self.enemies(V, f) && self.present(f, c)) {
            self.legal.push(STRIKE as u16);
        }
        let special = match self.character as usize {
            THIEF => (0..3).any(|f| self.present(f, c) && self.hand(f) > 0),
            TINKER => self.count_fitting(DISCARD, s) > 0,
            _ => false,
        };
        if torch && special {
            self.legal.push(SPECIAL as u16);
        }
    }

    /// Orders not yet carried out in a column, by suit.
    pub fn orders(&self, col: usize) -> [u8; 4] {
        let mut x = [0; 4];
        for c in self.cards(DECREE + col as u8).filter(|c| self.obeyed >> c & 1 == 0) {
            x[suit_of(c)] += 1;
        }
        if self.leader != NONE {
            for (i, &v) in LEADERS[self.leader as usize].1.iter().enumerate() {
                x[BIRD] += (v == col && self.viziers >> i & 1 == 0) as u8;
            }
        }
        x
    }
    fn can_obey(&self, col: usize, c: usize) -> bool {
        match col {
            0 => self.roost[c] && self.may_place(E, c) && self.supply[E] > 0,
            1 => self.can_leave(E, c),
            2 => self.can_battle(E, c),
            _ => self.rules(E, c) && !self.roost[c] && self.free(c) && self.may_place(E, c) && self.roosts() < 7,
        }
    }
    fn offer_decree(&mut self, col: usize) -> Option<usize> {
        let left = self.orders(col);
        if left == [0; 4] {
            return self.go(if col == 3 { Stage::Dusk } else { Stage::Decree(col as u8 + 1) });
        }
        let verb = [HERE, FROM, BATTLE, HERE][col];
        let mut possible = [false; 4];
        for c in 0..CLEARINGS {
            let s = self.suits[c] as usize;
            if self.can_obey(col, c) {
                possible[s] = true;
                possible[BIRD] = true;
                if left[s] + left[BIRD] > 0 {
                    self.legal.push((verb + c) as u16);
                }
            }
        }
        if self.legal.is_empty() {
            self.turmoil();
            return None;
        }
        // an order that can't be carried out may be taken up first
        if (0..4).any(|s| left[s] > 0 && !possible[s]) {
            self.legal.push(DONE as u16);
        }
        self.offer_daylight(E, false);
        Some(E)
    }
    fn obey(&mut self, col: usize, c: usize) {
        let s = self.suits[c] as usize;
        let own = |g: &State, s: usize| g.cards(DECREE + col as u8).find(|&x| g.obeyed >> x & 1 == 0 && suit_of(x) == s);
        if let Some(x) = own(self, s).or_else(|| own(self, BIRD)) {
            self.obeyed |= 1 << x;
        } else {
            let i = LEADERS[self.leader as usize].1.iter().position(|&v| v == col).unwrap();
            self.viziers |= 1 << i;
        }
        self.say(What::Order, E, col as i32, c as i32, 0);
        match col {
            0 => {
                let n = 1 + (self.leader == CHARISMATIC as u8) as u8;
                if self.place(E, c, n) < n {
                    self.turmoil();
                }
            }
            1 => self.run(To(E as u8, c as u8)),
            2 => self.run(Against(E as u8, c as u8)),
            _ => {
                self.roost[c] = true;
                self.say(What::Place, E, c as i32, ROOST as i32, 1);
            }
        }
    }
    /// 7.7
    fn turmoil(&mut self) {
        let mut birds = 2;
        for c in 0..DECK {
            if (DECREE..DECREE + 4).contains(&self.loc[c]) {
                birds += (suit_of(c) == BIRD) as i32;
                self.discard(c);
            }
        }
        self.say(What::Turmoil, E, 0, 0, birds);
        self.score(E, -birds);
        self.go(Stage::Dusk);
        self.run(Leader);
    }

    fn do_turn(&mut self, a: usize) {
        let f = self.turn as usize;
        match self.stage {
            Stage::Dawn => {
                if a == DONE {
                    self.go(Stage::Birdsong);
                } else {
                    self.common(f, a);
                }
            }
            Stage::Birdsong => match f {
                E if self.step < 4 => {
                    if a == DONE {
                        self.step = 4;
                        return;
                    }
                    let (col, k) = ((a - ORDER) / KINDS, (a - ORDER) % KINDS);
                    let c = self.find(k, HAND + E as u8).unwrap();
                    self.known.iter_mut().for_each(|x| *x &= !(1 << c));
                    self.loc[c] = DECREE + col as u8;
                    self.say(What::Order, E, col as i32, -1, k as i32);
                    self.step = if self.step > 1 { 4 } else if suit_of(c) == BIRD { 3 } else { 2 };
                }
                E => {
                    let c = a - HERE;
                    self.roost[c] = true;
                    self.say(What::Place, E, c as i32, ROOST as i32, 1);
                    self.place(E, c, 3);
                    self.go(Stage::Morning);
                }
                A => match a {
                    DONE => {
                        self.go(Stage::Morning);
                    }
                    REVOLT..SPREAD => {
                        self.acted = true;
                        let c = (a - REVOLT) as u8;
                        self.frames.extend([Rise(c), Uprising(c), Supporters(self.suits[c as usize], 2)]);
                    }
                    SPREAD..ORGANIZE => {
                        self.step = 1;
                        let c = a - SPREAD;
                        self.frames.extend([Sympathy(c as u8), Supporters(self.suits[c], self.spread_cost(c))]);
                    }
                    _ => {
                        self.common(A, a);
                    }
                },
                _ => {
                    self.go(Stage::Morning);
                    if a != DONE {
                        self.go_to(a);
                        // whoever comes along still belongs to the slip
                    }
                }
            },
            Stage::Morning => {
                if a == DONE {
                    self.go(Stage::Noon);
                } else {
                    self.common(f, a);
                }
            }
            Stage::Noon => {
                self.go(Stage::Daylight);
                if a != DONE {
                    self.mark_used(f, WARREN);
                    self.run(Against(f as u8, (a - BATTLE) as u8));
                }
            }
            Stage::Daylight => {
                if a == DONE {
                    self.go(if f == E { Stage::Decree(0) } else { Stage::Dusk });
                } else if !self.common(f, a) {
                    match f {
                        M => self.do_marquise(a),
                        A => {
                            let (k, train) = if a >= TRAIN { (a - TRAIN, true) } else { (a - MOBILIZE, false) };
                            let c = self.find(k, HAND + A as u8).unwrap();
                            if train {
                                self.spend(A, c);
                                self.train();
                            } else {
                                self.support(c, A);
                            }
                        }
                        _ => self.do_vagabond(a),
                    }
                }
            }
            Stage::Decree(col) => {
                if a == DONE {
                    self.turmoil();
                } else if !self.common(E, a) {
                    let verb = [HERE, FROM, BATTLE, HERE][col as usize];
                    self.obey(col as usize, a - verb);
                }
            }
            Stage::Dusk => {
                self.go(Stage::Evening);
                if a != DONE {
                    self.mark_used(f, COBBLER);
                    if f == V {
                        let extra = self.boots(a - TO) - 1;
                        self.tire(BOOT, extra);
                        self.stroll(a - TO);
                    } else {
                        self.run(To(f as u8, (a - FROM) as u8));
                    }
                }
            }
            Stage::Evening => {
                if a == DONE {
                    self.go(Stage::Draw);
                    return;
                }
                self.step += 1;
                match a {
                    HERE..FROM => {
                        self.place(A, a - HERE, 1);
                    }
                    FROM..TO => self.run(To(A as u8, (a - FROM) as u8)),
                    BATTLE..BUILD => self.run(Against(A as u8, (a - BATTLE) as u8)),
                    _ => {
                        let c = a - ORGANIZE;
                        self.lift(A, c, WARRIOR, 1);
                        self.sympathize(c);
                    }
                }
            }
            Stage::Discard => {
                let c = self.find(a - PICK, HAND + f as u8).unwrap();
                self.say(What::Discard, f, (a - PICK) as i32, 0, 1);
                self.discard(c);
            }
            Stage::Pack => self.items[(a - ITEM) / 4][(a - ITEM) % 4] -= 1,
            Stage::Begin | Stage::Draw | Stage::End => unreachable!(),
        }
    }
    fn go_to(&mut self, a: usize) {
        self.stroll(if a >= FOREST { CLEARINGS + a - FOREST } else { a - TO });
    }
    fn do_marquise(&mut self, a: usize) {
        if (EXTRA..AID).contains(&a) {
            let c = self.find(a - EXTRA, HAND + M as u8).unwrap();
            self.spend(M, c);
            self.actions += 1;
            return;
        }
        self.actions -= 1;
        self.acted = true;
        match a {
            RECRUIT => {
                self.recruited = true;
                self.due = std::array::from_fn(|c| self.built[c][2]);
                self.run(Recruits);
            }
            FROM..TO => self.frames.extend([March, To(M as u8, (a - FROM) as u8)]),
            BATTLE..BUILD => self.run(Against(M as u8, (a - BATTLE) as u8)),
            OVERWORK..REVOLT => self.run(Overtime((a - OVERWORK) as u8)),
            _ => {
                let (b, c) = ((a - BUILD) / CLEARINGS, (a - BUILD) % CLEARINGS);
                self.run(PayWood(c as u8, b as u8, BUILD_COST[self.count_built(b)]));
            }
        }
    }
    fn do_vagabond(&mut self, a: usize) {
        match a {
            TO..BATTLE => {
                self.tire(BOOT, self.boots(a - TO));
                self.stroll(a - TO);
            }
            BATTLE..BUILD => {
                self.tire(SWORD, 1);
                self.run(Against(V as u8, (a - BATTLE) as u8));
            }
            AID..USE => {
                let c = self.find(a - AID, HAND + V as u8).unwrap();
                self.run(AidWho(c as u8));
            }
            QUEST..SUIT => {
                let q = a - QUEST;
                for i in QUESTS[q].2 {
                    self.tire(i, 1);
                }
                self.run(Reward(q as u8));
            }
            EXPLORE => {
                let c = self.camp().unwrap();
                self.tire(TORCH, 1);
                let i = std::mem::replace(&mut self.ruin[c], NONE);
                self.gain(i as usize);
                self.score(V, 1);
            }
            STRIKE => {
                self.tire(CROSSBOW, 1);
                self.run(Strike);
            }
            REPAIR => {
                self.tire(HAMMER, 1);
                self.run(Mend(1, false));
            }
            _ => {
                self.tire(TORCH, 1);
                self.run(match self.character as usize {
                    THIEF => Steal,
                    TINKER => Labor,
                    _ => Mend(3, true),
                });
            }
        }
    }

    // ---------------------------------------------------------------- thinking ahead
    /// Deal everything anew that faction `f` can't know: the deck, the other hands, supporters, what is under the ruins,
    /// the quests to come and the dice.
    ///
    /// If somebody else is choosing, they still are, in the same place: that they were asked at all is something `f` knows
    /// (who has no ambush isn't asked for one). Should that be too rare to come up, their cards stay as they are.
    pub fn redeal(&mut self, f: usize, rng: Rng) {
        self.rng = rng;
        if self.over || self.who as usize == f {
            return self.deal_hidden(f, NONE);
        }
        // a card already chosen, to give or to craft, stays with whoever chose it
        let chosen = self.frames.iter().any(|x| matches!(x, Any(..) | AidWho(_) | AidWith(..)));
        for tries in if chosen { TRIES } else { 0 }..=TRIES {
            let mut g = self.clone();
            g.deal_hidden(f, if tries < TRIES { NONE } else { self.who });
            let rng = g.rng;
            g.settle();
            if g.who == self.who && g.frames == self.frames && g.stage == self.stage && g.step == self.step && g.battle == self.battle && !g.over {
                g.rng = rng;
                *self = g;
                return;
            }
            self.rng = rng;
        }
    }

    /// `kept`: a faction whose cards stay where they are.
    fn deal_hidden(&mut self, f: usize, kept: u8) {
        let own = [HAND + f as u8, if f == A { SUPPORT } else { NONE }];
        let mine = self.known[f];
        let hidden: Vec<usize> = (0..DECK)
            .filter(|&c| {
                let x = self.loc[c];
                (x == PILE || (HAND..PLAY).contains(&x) || x == SUPPORT) && !own.contains(&x) && mine >> c & 1 == 0 && (kept == NONE || x != HAND + kept && (kept as usize != A || x != SUPPORT))
            })
            .collect();
        let mut to: Vec<u8> = hidden.iter().map(|&c| self.loc[c]).collect();
        shuffle(&mut to, &mut self.rng);
        for (&c, x) in hidden.iter().zip(to) {
            self.loc[c] = x;
        }
        for x in (0..4).filter(|&x| x != f) {
            self.known[x] &= mine | self.mask(own[0]);
        }
        self.shuffle_pile();
        let n = self.quest_n as usize;
        shuffle(&mut self.quests[..n], &mut self.rng);
        let at: Vec<usize> = (0..CLEARINGS).filter(|&c| self.ruin[c] != NONE).collect();
        let mut x: Vec<u8> = at.iter().map(|&c| self.ruin[c]).collect();
        shuffle(&mut x, &mut self.rng);
        at.iter().zip(x).for_each(|(&c, x)| self.ruin[c] = x);
    }
}

/// How often `redeal` tries to deal the others cards that fit what they are doing.
const TRIES: usize = 40;

pub struct Gone {
    of: usize,
    by: usize,
    at: usize,
    lost: [u8; PIECES],
    base: u8,
}

pub fn shuffle<T>(x: &mut [T], rng: &mut Rng) {
    for i in (1..x.len()).rev() {
        x.swap(i, rng.below(i + 1));
    }
}
