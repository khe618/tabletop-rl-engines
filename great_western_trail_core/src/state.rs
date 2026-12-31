//! The rules of Great Western Trail (second edition, base game) for two to four players.
//!
//! In turn, everyone moves their herder along the trail (**phase A**), uses the location it reaches (**phase B**), and
//! draws up to their hand limit (**phase C**). On a neutral building or one of their own, a player may use each local
//! action once, in any order, or else a single auxiliary action. On anything else, only the latter.
//!
//! In **Kansas City** they choose three tiles that go to the job market, the trail or the outlaw section, are paid for the
//! different cattle in their hand, and deliver it to a city: a disc from their board goes there, which opens up what was
//! under it. Then the herder starts over.
//!
//! The game ends once the job market is full: everyone else has one more turn. Points come from eleven things (`Points`).
//!
//! What is to be done waits in `todo`, a stack of `Job`s. Its top is the decision that is open. `settle_up` carries out
//! what needs no decision, and skips a job with nothing to choose from.
//!
//! Decks, bags and stacks are kept as sets, and a card or tile is drawn at random when it is needed. Hidden are only the
//! hands: everyone knows which cards a player owns, but for objective cards that went from the stack to a hand (`secret`).

use crate::data::*;
use crate::rng::Rng;

/// The most players there can be.
pub const N: usize = 4;
pub const NOBODY: u8 = 255;
pub const NONE: u8 = 255;

// ---- moves ----

pub const EFFECT: usize = 0;
/// A space of the trail: where to go, which way, where to build, what to remove or copy.
pub const NODE: usize = EFFECT + EFFECTS;
pub const ENGINE: usize = NODE + NODES;
/// Discard (or remove) a card.
pub const CARD: usize = ENGINE + TRACK;
/// Play an objective card.
pub const PLAY: usize = CARD + FACES;
/// Gain an objective card from the display, or (`OBJECTIVE_STACK`) the top one of the stack.
pub const GAIN: usize = PLAY + OBJECTIVES;
pub const OBJECTIVE_STACK: usize = GAIN + OBJECTIVES;
pub const TILE: usize = OBJECTIVE_STACK + 1;
pub const HIRE_A: usize = TILE + TILES;
pub const BUILD: usize = HIRE_A + 3;
pub const BUY: usize = BUILD + PRIVATES;
/// While buying: a cowboy draws two more cards into the market.
pub const DRAW_TWO: usize = BUY + OFFERS;
/// Single auxiliary actions, then double ones.
pub const AUX: usize = DRAW_TWO + 1;
pub const DISC_A: usize = AUX + 2 * AUXES;
pub const STATION_A: usize = DISC_A + DISCS;
pub const CITY_A: usize = STATION_A + STATIONS;
/// Which kind of worker becomes the station master.
pub const WORKER: usize = CITY_A + CITIES;
/// How many cards to draw, or temporary certificates to use: 0 to 6.
pub const NUMBER: usize = WORKER + 3;
/// Use an exchange token.
pub const TOKEN: usize = NUMBER + 7;
pub const DONE: usize = TOKEN + 1;
pub const N_ACTIONS: usize = DONE + 1;

pub type Mask = [u64; N_ACTIONS.div_ceil(64)];

fn set(m: &mut Mask, a: usize) {
    m[a / 64] |= 1 << (a % 64);
}
fn has(m: &Mask, a: usize) -> bool {
    m[a / 64] >> (a % 64) & 1 == 1
}

// ---- what lies on the trail ----

/// What lies on a space of the trail, in a byte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum On {
    Nothing,
    Neutral(u8),
    /// Whose, and which of the twelve.
    Private(u8, u8),
    /// Which of the `TILES`.
    Tile(u8),
}
impl On {
    pub fn read(x: u8) -> On {
        match x {
            0 => On::Nothing,
            1..=7 => On::Neutral(x - 1),
            8..=55 => On::Private((x - 8) / 12, (x - 8) % 12),
            _ => On::Tile(x - 56),
        }
    }
    pub fn byte(self) -> u8 {
        match self {
            On::Nothing => 0,
            On::Neutral(i) => 1 + i,
            On::Private(p, b) => 8 + 12 * p + b,
            On::Tile(t) => 56 + t,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    /// Phase A.
    Turn,
    /// By an action: phase B follows at once.
    Herder,
    /// By an objective card: no fees, and the location isn't used.
    Stroll,
}

/// What still has to be done. `opt`: the player may do without.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    /// The first turn: on which neutral building to start.
    Settle,
    Walk { max: u8, how: How },
    /// Several ways lead there; `via` are the spaces chosen so far, as bits.
    Fork { to: u8, max: u8, how: How, via: u64 },
    /// Phase B. `tile`: 0 to 6 a neutral building, from 7 the private ones, `NONE` where only an auxiliary action is
    /// possible. `node` counts for the risk action. `used` are the local actions used, as bits.
    Local { tile: u8, node: u8, used: u8, acted: bool },
    /// An action (or one of two) that the player may use now.
    Offer(u8, u8),
    /// Choose the card that this action asks for.
    Give(Fx),
    /// Discard so many cards, or remove them from the game.
    Drop { n: u8, gone: bool, opt: bool },
    Draw { max: u8, opt: bool },
    Aux { opt: bool },
    Hire { more: i8, opt: bool },
    Build { per: u8, opt: bool },
    Site { b: u8, per: u8 },
    Buy { cowboys: u8, bought: bool },
    Hazard { price: u8, opt: bool },
    Bounty { opt: bool },
    Objective { shown: bool, hand: bool, opt: bool },
    Engine { max: u8, opt: bool },
    /// Exactly so many spaces back. `then` what it was for: `AUX` 2 or 4, or `REVERSE`.
    Back { n: u8, then: u8 },
    /// An extraordinary delivery: any number of spaces back.
    Extra,
    /// Back from the last space of the railroad.
    Return,
    /// The engine has stopped: if at a station, it may be upgraded.
    Landed,
    Upgrade { station: u8 },
    /// Which station behind the engine to upgrade.
    AnyStation,
    Master { station: u8 },
    /// Choose a tile of this column.
    Foresee(u8),
    Income,
    Deliver { budget: u8, extra: bool },
    Disc { city: u8, extra: bool },
    Home,
    EndTurn,
}
pub const REVERSE: u8 = 9;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Turn,
    Settle,
    /// To this space, passing `y`.
    Step,
    Fee,
    Pay,
    Get,
    Cert,
    Draw,
    Discard,
    Remove,
    Shuffle,
    Use,
    Aux,
    Hire,
    Build,
    Buy,
    Market,
    Hazard,
    Outlaw,
    Objective,
    Play,
    Engine,
    Upgrade,
    Disc,
    Master,
    Tile,
    Income,
    City,
    Token,
    Spend,
    Home,
    LastRound,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub what: What,
    pub p: u8,
    pub x: i16,
    pub y: i16,
    pub z: i16,
}

#[derive(Clone, Debug)]
pub struct Seat {
    pub money: i16,
    /// Temporary certificates.
    pub certs: u8,
    pub tokens: u8,
    /// Cowboys, builders, engineers, with the ones printed on the board.
    pub workers: [u8; 3],
    pub hand: [u8; KINDS],
    pub draw: [u8; KINDS],
    pub discard: [u8; KINDS],
    /// Objective cards in hand that the others haven't seen, because they came from the stack.
    pub secret: [u8; OBJECTIVES],
    /// The objective area.
    pub area: [u8; OBJECTIVES],
    /// Discs still on the player's board, by kind of space.
    pub discs: [u8; DISCS],
    /// Where each private building lies: its space, 0 if it is still to be placed, `NONE` if it is out of the game.
    pub built: [u8; PRIVATES],
    pub herder: u8,
    /// On `TRACK`.
    pub engine: u8,
    /// Upgraded stations and station master tiles, as bits.
    pub stations: u16,
    pub masters: u16,
    pub cities: [u8; CITIES],
    /// Flood, drought and rockfall tiles, and their points.
    pub hazards: [u8; 3],
    pub hazard_points: u8,
    pub outlaws: [u8; 2],
    /// Has the job market token.
    pub token: bool,
    pub turns: u16,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Points {
    pub money: i32,
    pub buildings: i32,
    pub cities: i32,
    pub stations: i32,
    pub hazards: i32,
    pub cattle: i32,
    pub objectives: i32,
    pub masters: i32,
    pub workers: i32,
    pub disc: i32,
    pub market: i32,
}
impl Points {
    pub fn list(&self) -> [i32; 11] {
        [self.money, self.buildings, self.cities, self.stations, self.hazards, self.cattle, self.objectives, self.masters, self.workers, self.disc, self.market]
    }
    pub fn total(&self) -> i32 {
        self.list().iter().sum()
    }
}

#[derive(Clone, Debug)]
pub struct State {
    pub n: usize,
    pub seats: Vec<Seat>,
    pub turn: usize,
    pub over: bool,
    /// The seat that filled the job market: the game ends before its next turn.
    pub last: Option<u8>,
    /// Which side of each private building is used, by everyone: 0 for a, 1 for b.
    pub sides: [u8; PRIVATES],
    /// `On`, as bytes.
    pub board: [u8; NODES],
    /// A worker (1 to 3) or 0 on each space.
    pub jobs: [[u8; N]; JOB_ROWS],
    /// Where the next worker goes; the job market token is in this row.
    pub job_row: u8,
    pub job_at: u8,
    pub market: [u8; COWS],
    pub stock: [u8; COWS],
    pub display: [u8; OBJECTIVES],
    pub stack: [u8; OBJECTIVES],
    pub bags: [[u8; TILES]; 3],
    pub foresight: [[u8; 2]; 3],
    /// The station master tile beside each of the first stations, `NONE` once a worker (`posted`: 1 to 3) stands there.
    pub masters: [u8; MASTER_SPOTS],
    pub posted: [u8; MASTER_SPOTS],
    /// Local actions used this turn, by building: none may be used twice.
    pub spent: [u8; NEUTRALS + PRIVATES],
    pub todo: Vec<Job>,
    /// The legal moves.
    pub mask: Mask,
    pub rng: Rng,
    /// How many times something was drawn at random.
    pub draws: u32,
    pub quiet: bool,
    pub events: Vec<Event>,
}

/// Draws one of a set at random.
fn pick<const K: usize>(from: &mut [u8; K], rng: &mut Rng) -> Option<usize> {
    let total: usize = from.iter().map(|&x| x as usize).sum();
    if total == 0 {
        return None;
    }
    let mut i = rng.below(total);
    for (k, x) in from.iter_mut().enumerate() {
        if i < *x as usize {
            *x -= 1;
            return Some(k);
        }
        i -= *x as usize;
    }
    unreachable!()
}
fn total(x: &[u8]) -> usize {
    x.iter().map(|&n| n as usize).sum()
}

/// A space of the railroad as twice its number; a turnout is half a space on.
pub fn along(t: usize) -> usize {
    if t <= LAST { 2 * t } else { 2 * TURNOUT[t - LAST - 1] + 1 }
}
/// The station at a space of the railroad.
pub fn station_at(t: usize) -> Option<usize> {
    if t == LAST { Some(STATIONS - 1) } else { t.checked_sub(LAST + 1) }
}
/// The space of a station.
pub fn space_of(station: usize) -> usize {
    if station == STATIONS - 1 { LAST } else { LAST + 1 + station }
}

impl State {
    /// `first_game`: the setup the rulebook recommends for one: a sides, neutral buildings on their letters.
    pub fn deal(seed: u64, n: usize, first_game: bool) -> State {
        assert!((2..=N).contains(&n));
        let mut rng = Rng(seed);
        let mut herd = [0; KINDS];
        (0..COWS).for_each(|k| herd[k] = COW[k].2);
        let seat = Seat {
            money: 0, certs: 0, tokens: 1, workers: [1; 3], hand: [0; KINDS], draw: herd, discard: [0; KINDS], secret: [0; OBJECTIVES], area: [0; OBJECTIVES],
            discs: DISC, built: [0; PRIVATES], herder: START as u8, engine: 0, stations: 0, masters: 0, cities: [0; CITIES], hazards: [0; 3],
            hazard_points: 0, outlaws: [0; 2], token: false, turns: 0,
        };
        // the first auxiliary actions have one space without a disc from the start: `DISC` counts only those with one
        let mut s = State {
            n, seats: vec![seat; n], turn: 0, over: false, last: None, sides: [0; PRIVATES], board: [0; NODES], jobs: [[0; N]; JOB_ROWS],
            job_row: 0, job_at: 0, market: [0; COWS], stock: std::array::from_fn(|k| COW[k].3), display: [0; OBJECTIVES],
            stack: std::array::from_fn(|k| OBJECTIVE[k].copies), bags: std::array::from_fn(|b| std::array::from_fn(|k| supply(b, k))),
            foresight: [[NONE; 2]; 3], masters: [NONE; MASTER_SPOTS], posted: [0; MASTER_SPOTS], spent: [0; NEUTRALS + PRIVATES], todo: Vec::with_capacity(16),
            mask: [0; N_ACTIONS.div_ceil(64)], rng: Rng(0), draws: 0, quiet: true, events: Vec::new(),
        };
        let mut left = [1; MASTERS];
        (0..MASTER_SPOTS).for_each(|i| s.masters[i] = pick(&mut left, &mut rng).unwrap() as u8);
        let mut left = [1; NEUTRALS];
        for at in 0..NEUTRALS {
            let tile = if first_game { at } else { pick(&mut left, &mut rng).unwrap() };
            s.board[NEUTRAL_AT[at]] = On::Neutral(tile as u8).byte();
        }
        if !first_game {
            s.sides = std::array::from_fn(|_| rng.below(2) as u8);
        }
        s.rng = rng;
        let mut placed = 0;
        while placed < 7 {
            let t = pick(&mut s.bags[0], &mut s.rng).unwrap();
            match s.spot_for(t) {
                Some(at) => {
                    s.board[at] = On::Tile(t as u8).byte();
                    placed += 1;
                }
                None => s.bags[0][t] += 1,
            }
        }
        for _ in 0..2 * n - 1 {
            let t = pick(&mut s.bags[1], &mut s.rng).unwrap();
            s.employ(t);
        }
        s.refill_foresight();
        s.fill_market();
        s.fill_display();
        let mut starts: [u8; OBJECTIVES] = std::array::from_fn(|k| u8::from(k >= DECK_OBJECTIVES));
        for p in 0..n {
            let k = pick(&mut starts, &mut s.rng).unwrap();
            s.seats[p].area[k] = 1;
        }
        for p in 0..n {
            s.seats[p].money = 6 + p as i16;
            s.turn = p;
            s.draw_cards(4 + p);
        }
        s.turn = 0;
        s.draws = 0;
        s.begin();
        s.settle_up();
        s
    }

    // ---- little helpers ----

    fn log(&mut self, what: What, x: i16, y: i16, z: i16) {
        if !self.quiet {
            self.events.push(Event { what, p: self.turn as u8, x, y, z });
        }
    }
    fn me(&self) -> &Seat {
        &self.seats[self.turn]
    }
    fn my(&mut self) -> &mut Seat {
        &mut self.seats[self.turn]
    }
    fn get(&mut self, n: i16) {
        if n > 0 {
            self.my().money += n;
            self.log(What::Get, n, 0, 0);
        }
    }
    fn pay(&mut self, n: i16) {
        if n > 0 {
            self.my().money -= n;
            self.log(What::Pay, n, 0, 0);
        }
    }
    pub fn job(&self) -> Job {
        *self.todo.last().unwrap_or(&Job::EndTurn)
    }
    pub fn building(&self, tile: u8) -> &'static Building {
        let t = tile as usize;
        if t < NEUTRALS { &NEUTRAL[t] } else { &PRIVATE[t - NEUTRALS][self.sides[t - NEUTRALS] as usize] }
    }
    pub fn private(&self, b: usize) -> &'static Building {
        &PRIVATE[b][self.sides[b] as usize]
    }
    pub fn on(&self, node: usize) -> On {
        On::read(self.board[node])
    }

    pub fn cert_limit(&self, p: usize) -> u8 {
        let d = &self.seats[p].discs;
        match (d[D_CERT4], d[D_CERT6]) {
            (0, 0) => 6,
            (0, _) => 4,
            _ => 3,
        }
    }
    pub fn hand_limit(&self, p: usize) -> usize {
        6 - self.seats[p].discs[D_HAND] as usize
    }
    pub fn step_limit(&self, p: usize) -> u8 {
        let d = &self.seats[p].discs;
        (if self.n == 4 { 4 } else { 3 }) + (1 - d[D_STEP]) * (if self.n == 2 { 1 } else { 2 }) + (1 - d[D_STEP3])
    }
    pub fn permanent(&self, p: usize) -> u8 {
        (0..MASTERS).filter(|m| self.seats[p].masters >> m & 1 == 1).map(|m| if let Fx::Permanent(k) = MASTER[m].fx[0] { k } else { 0 }).sum()
    }
    pub fn buildings(&self, p: usize) -> usize {
        self.seats[p].built.iter().filter(|&&x| x != 0 && x != NONE).count()
    }
    pub fn woods(&self, p: usize) -> usize {
        self.seats[p].built.iter().filter(|&&x| x != 0 && x != NONE && in_woods(x as usize)).count()
    }
    fn pairs(&self, p: usize) -> u8 {
        self.seats[p].outlaws[0].min(self.seats[p].outlaws[1])
    }
    /// 0 if closed, 1 if single, 2 if it may also be doubled.
    pub fn aux_level(&self, p: usize, i: usize) -> u8 {
        2 - self.seats[p].discs[i]
    }
    /// Certificates after so many more.
    fn cert_after(&self, p: usize, n: u8) -> u8 {
        let (at, limit) = (CERTS.iter().position(|&c| c == self.seats[p].certs).unwrap(), self.cert_limit(p));
        CERTS[at..=(at + n as usize).min(CERTS.len() - 1)].iter().copied().filter(|&c| c <= limit).max().unwrap()
    }
    fn gain_certs(&mut self, n: u8) {
        let (from, to) = (self.me().certs, self.cert_after(self.turn, n));
        if to != from {
            self.my().certs = to;
            self.log(What::Cert, to.into(), i16::from(to) - i16::from(from), 0);
        }
    }

    // ---- cards ----

    fn draw_cards(&mut self, n: usize) -> usize {
        let mut drawn = 0;
        for _ in 0..n {
            let p = self.turn;
            if total(&self.seats[p].draw) == 0 {
                if total(&self.seats[p].discard) == 0 {
                    break;
                }
                let q = &mut self.seats[p];
                std::mem::swap(&mut q.draw, &mut q.discard);
                self.log(What::Shuffle, 0, 0, 0);
            }
            let k = pick(&mut self.seats[p].draw, &mut self.rng).unwrap();
            self.draws += 1;
            self.seats[p].hand[k] += 1;
            self.log(What::Draw, k as i16, 0, 0);
            drawn += 1;
        }
        drawn
    }
    fn hand_has(&self, f: usize) -> usize {
        let h = &self.me().hand;
        if f < COLORS { let (a, b) = of_color(f); total(&h[a..b]) } else { h[COWS + f - COLORS] as usize }
    }
    /// The card with this face that has the fewest points leaves the hand.
    fn give(&mut self, f: usize, gone: bool) {
        let k = if f < COLORS { let (a, b) = of_color(f); (a..b).find(|&k| self.me().hand[k] > 0).unwrap() } else { COWS + f - COLORS };
        let q = self.my();
        q.hand[k] -= 1;
        if !gone {
            q.discard[k] += 1;
        }
        self.log(if gone { What::Remove } else { What::Discard }, k as i16, 0, 0);
    }
    fn fill_market(&mut self) {
        while total(&self.market) < MARKET[self.n - 2] && self.to_market() {}
    }
    fn to_market(&mut self) -> bool {
        let Some(k) = pick(&mut self.stock, &mut self.rng) else { return false };
        self.draws += 1;
        self.market[k] += 1;
        self.log(What::Market, k as i16, 0, 0);
        true
    }
    fn fill_display(&mut self) {
        while total(&self.display) < DISPLAY {
            let Some(k) = pick(&mut self.stack, &mut self.rng) else { break };
            self.draws += 1;
            self.display[k] += 1;
        }
    }

    // ---- tiles ----

    /// Where an outlaw or hazard tile goes.
    fn spot_for(&self, t: usize) -> Option<usize> {
        if t < T_HAZARDS {
            return OUTLAW.into_iter().find(|&at| self.board[at] == 0);
        }
        let first = HAZARD_AT[(t - T_HAZARDS) / VARIANTS];
        (first..first + 4).find(|&at| self.board[at] == 0)
    }
    pub fn market_full(&self) -> bool {
        self.job_row as usize == JOB_ROWS
    }
    /// A worker goes to the job market.
    fn employ(&mut self, t: usize) {
        let (row, at) = (self.job_row as usize, self.job_at as usize);
        self.jobs[row][at] = t as u8 + 1;
        self.job_at += 1;
        if self.job_at as usize == self.n {
            self.job_at = 0;
            self.job_row += 1;
            if REFILL.contains(&(self.job_row as usize)) {
                self.fill_market();
            }
            if self.market_full() {
                self.last = Some(self.turn as u8);
                self.my().token = true;
                self.log(What::LastRound, 0, 0, 0);
            }
        }
    }
    fn refill_foresight(&mut self) {
        for i in 0..3 {
            for j in 0..2 {
                if self.foresight[i][j] == NONE {
                    if let Some(t) = pick(&mut self.bags[i], &mut self.rng) {
                        self.foresight[i][j] = t as u8;
                        self.draws += 1;
                    }
                }
            }
        }
    }

    // ---- the trail ----

    pub fn is_location(&self, node: usize) -> bool {
        node == KANSAS_CITY || self.board[node] != 0
    }
    /// Steps to each space ahead, if at most `max`.
    pub fn steps(&self, from: usize, max: u8) -> [u8; NODES] {
        let mut d = [NONE; NODES];
        d[from] = 0;
        for x in from..KANSAS_CITY {
            if d[x] == NONE {
                continue;
            }
            for &y in next(x) {
                let k = d[x] + u8::from(self.is_location(y));
                if k <= max && k < d[y] {
                    d[y] = k;
                }
            }
        }
        d
    }
    /// The hands on a space, and who gets the fee (`NOBODY`: the bank).
    pub fn hands(&self, node: usize, p: usize) -> (u8, u8) {
        match self.on(node) {
            On::Private(q, b) if q as usize != p => (self.private(b as usize).hand, q),
            On::Tile(t) if t as usize >= T_HAZARDS => (VARIANT[(t as usize - T_HAZARDS) % VARIANTS].0, NOBODY),
            On::Tile(t) => (if t as usize == T_GREEN_OUTLAW { GREEN } else { BLACK }, NOBODY),
            _ => (0, NOBODY),
        }
    }
    pub fn fee(&self, hands: u8) -> i16 {
        let [g, b] = FEE[self.n - 2];
        g * i16::from(hands & GREEN) + b * i16::from(hands >> 1)
    }
    /// Every way there with at most `max` steps that no other one beats: its spaces as bits, and what is paid to each
    /// player and to the bank.
    fn ways(&self, to: usize, max: u8, how: How, via: u64) -> Vec<(u64, [i16; N + 1])> {
        fn go(s: &State, at: usize, to: usize, left: u8, path: u64, f: &mut dyn FnMut(u64)) {
            for &y in next(at).iter().filter(|&&y| y <= to) {
                let k = u8::from(s.is_location(y));
                if k > left {
                    continue;
                }
                let path = path | 1 << y;
                if y == to { f(path) } else { go(s, y, to, left - k, path, f) }
            }
        }
        let mut out: Vec<(u64, [i16; N + 1])> = Vec::new();
        go(self, self.me().herder as usize, to, max, 0, &mut |path| {
            if path & via != via {
                return;
            }
            let fees = if how == How::Stroll { [0; N + 1] } else { self.fees(path) };
            let beats = |a: &[i16; N + 1], b: &[i16; N + 1]| a.iter().zip(b).all(|(x, y)| x <= y);
            if !out.iter().any(|x| beats(&x.1, &fees)) {
                out.retain(|x| !beats(&fees, &x.1));
                out.push((path, fees));
            }
        });
        out
    }
    /// What is paid along a way: as much as one can, in order.
    fn fees(&self, path: u64) -> [i16; N + 1] {
        let (mut money, mut out) = (self.me().money, [0; N + 1]);
        for y in (0..NODES).filter(|y| path >> y & 1 == 1) {
            let (hands, whose) = self.hands(y, self.turn);
            let x = self.fee(hands).min(money);
            money -= x;
            out[if whose == NOBODY { N } else { whose as usize }] += x;
        }
        out
    }
    /// The next spaces that a choice between several ways is about.
    fn forks(&self, ways: &[(u64, [i16; N + 1])]) -> u64 {
        // the first space that isn't on all of them, and the first of each other way
        let all = ways.iter().fold(u64::MAX, |x, w| x & w.0);
        ways.iter().map(|w| { let own = w.0 & !all; own & own.wrapping_neg() }).fold(0, |x, y| x | y)
    }
    fn go(&mut self, to: usize, path: u64, how: How) {
        let from = self.me().herder;
        self.log(What::Step, to as i16, from.into(), 0);
        if how != How::Stroll {
            for y in (0..NODES).filter(|y| path >> y & 1 == 1) {
                let (hands, whose) = self.hands(y, self.turn);
                let x = self.fee(hands).min(self.me().money);
                if x > 0 {
                    self.my().money -= x;
                    if whose != NOBODY {
                        self.seats[whose as usize].money += x;
                    }
                    self.log(What::Fee, x, whose.into(), y as i16);
                }
            }
        }
        self.my().herder = to as u8;
        match how {
            // after phase B has begun, it ends there
            How::Stroll => self.leave(),
            _ => self.arrive(to),
        }
    }
    fn leave(&mut self) {
        while matches!(self.job(), Job::Local { .. }) {
            self.todo.pop();
        }
    }
    fn arrive(&mut self, node: usize) {
        if node == KANSAS_CITY {
            self.todo.extend([Job::Home, Job::Income, Job::Foresee(2), Job::Foresee(1), Job::Foresee(0)]);
            return;
        }
        let tile = match self.on(node) {
            On::Neutral(i) => i,
            On::Private(q, b) if q as usize == self.turn => NEUTRALS as u8 + b,
            _ => NONE,
        };
        self.todo.push(Job::Local { tile, node: node as u8, used: 0, acted: false });
    }
    /// The local actions of a building on this space: its own, then the risk action.
    pub fn slots(&self, tile: u8, node: u8) -> [&'static [Fx]; 4] {
        let mut out: [&'static [Fx]; 4] = [&[]; 4];
        if tile != NONE {
            let does = self.building(tile).does;
            out[..does.len()].copy_from_slice(does);
            // the same action twice (11a) has two entries
            out[3] = match risk(node as usize) {
                Some(Fx::AnyCert) => &[Fx::AnyCert],
                Some(_) => &[Fx::Certify(0, 1, 2)],
                None => &[],
            };
        }
        out
    }
    /// The buildings beside a space that can be copied: (space, tile).
    fn beside(&self, node: usize) -> impl Iterator<Item = (usize, u8)> + '_ {
        (1..KANSAS_CITY).filter(move |&x| next(x).contains(&node) || next(node).contains(&x)).filter_map(|x| {
            let tile = match self.on(x) {
                On::Neutral(i) => i,
                On::Private(_, b) => NEUTRALS as u8 + b,
                _ => return None,
            };
            (self.building(tile).does[0][0] != Fx::Copy).then_some((x, tile))
        })
    }

    // ---- the railroad ----

    fn taken(&self, t: usize) -> bool {
        t != 0 && (0..self.n).any(|q| q != self.turn && self.seats[q].engine as usize == t)
    }
    /// The spaces exactly one step from `t`, skipping other engines.
    fn track_next(&self, t: usize, back: bool, out: &mut u64) {
        let mut visit = |x: usize| if self.taken(x) { self.track_next(x, back, out) } else { *out |= 1 << x };
        if t > LAST {
            let main = TURNOUT[t - LAST - 1];
            visit(if back { main } else { main + 1 });
            return;
        }
        if back && t == 0 || !back && t == LAST {
            return;
        }
        let main = if back { t - 1 } else { t };
        if let Some(i) = TURNOUT.iter().position(|&x| x == main) {
            visit(LAST + 1 + i);
        }
        visit(if back { t - 1 } else { t + 1 });
    }
    /// Where the engine can go with `min` to `max` steps, as bits.
    pub fn track_reach(&self, min: u8, max: u8, back: bool) -> u64 {
        let (mut now, mut out) = (1u64 << self.me().engine, 0);
        for k in 1..=max {
            let mut then = 0;
            (0..TRACK).filter(|t| now >> t & 1 == 1).for_each(|t| self.track_next(t, back, &mut then));
            if k >= min {
                out |= then;
            }
            if then == 0 {
                break;
            }
            now = then;
        }
        out
    }
    /// Spaces from the engine back to `t`, without turnouts and occupied ones: what an extraordinary delivery is worth.
    pub fn spaces_back(&self, t: usize) -> u8 {
        let (from, to) = (along(self.me().engine as usize), along(t));
        (0..LAST).filter(|&x| 2 * x < from && 2 * x >= to && !self.taken(x)).count() as u8
    }
    fn move_engine(&mut self, t: usize) {
        let from = self.me().engine;
        self.my().engine = t as u8;
        self.log(What::Engine, from.into(), t as i16, 0);
    }
    pub fn transport(&self, p: usize, city: usize) -> i16 {
        let (at, to) = (along(self.seats[p].engine as usize).div_ceil(2), CITY[city].value as usize);
        CROSS.iter().filter(|&&c| c >= at && c < to).count() as i16
    }

    // ---- discs ----

    /// Which discs can go to a space, as bits of `DISCS`, or else (from bit 16) from which stations one can be taken.
    fn disc_choices(&self, dark: bool, money: i16, not: usize) -> u32 {
        let q = self.me();
        let white = q.discs[..WHITE_DISCS].iter().any(|&x| x > 0);
        let mut out = 0;
        for d in 0..DISCS {
            if q.discs[d] > 0 && (d < WHITE_DISCS || dark || !white) && (d != D_HAND || money >= HAND_PRICE) {
                out |= 1 << d;
            }
        }
        if out == 0 {
            (0..STATIONS).filter(|&i| i != not && q.stations >> i & 1 == 1).for_each(|i| out |= 1 << (16 + i));
        }
        out
    }
    fn put_discs(m: &mut Mask, x: u32) {
        (0..DISCS).filter(|d| x >> d & 1 == 1).for_each(|d| set(m, DISC_A + d));
        (0..STATIONS).filter(|i| x >> (16 + i) & 1 == 1).for_each(|i| set(m, STATION_A + i));
    }
    fn take_disc(&mut self, a: usize) {
        if a >= STATION_A {
            self.my().stations &= !(1 << (a - STATION_A));
            self.log(What::Disc, (DISCS + a - STATION_A) as i16, 0, 0);
            return;
        }
        let d = a - DISC_A;
        self.my().discs[d] -= 1;
        self.log(What::Disc, d as i16, 0, 0);
        match d {
            D_STEP => self.get(3),
            D_HAND => self.pay(HAND_PRICE),
            _ => {}
        }
    }

    // ---- what is possible ----

    fn builds(&self, per: u8, mut f: impl FnMut(usize, usize)) {
        let q = self.me();
        for b in (0..PRIVATES).filter(|&b| q.built[b] == 0) {
            let need = self.private(b).builders;
            for at in BUILDING_AT {
                let need = match self.on(at) {
                    On::Nothing => need,
                    On::Private(o, old) if o as usize == self.turn && self.private(old as usize).builders < need => need - self.private(old as usize).builders,
                    _ => continue,
                };
                if need <= q.workers[BUILDER] && i16::from(need * per) <= q.money {
                    f(b, at);
                }
            }
        }
    }
    /// The cheapest row with this kind of worker, and what it costs.
    fn job_for(&self, w: usize) -> Option<(usize, i16)> {
        (0..self.job_row as usize).filter(|&r| self.jobs[r].contains(&(w as u8 + 1))).map(|r| (r, HIRE[r])).min_by_key(|x| x.1)
    }
    fn can_hire(&self, w: usize, more: i8) -> bool {
        self.me().workers[w] < ROW && self.job_for(w).is_some_and(|(_, c)| c + i16::from(more) <= self.me().money)
    }
    fn in_market(&self, c: usize) -> usize {
        let (a, b) = of_color(c);
        total(&self.market[a..b])
    }
    fn can_buy(&self, i: usize, cowboys: u8) -> bool {
        let (a, b, need, price) = OFFER[i];
        need <= cowboys && price <= self.me().money && if a == b { self.in_market(a.into()) >= 2 } else { self.in_market(a.into()) >= 1 && (b == 255 || self.in_market(b.into()) >= 1) }
    }
    fn hazards_there(&self) -> impl Iterator<Item = usize> + '_ {
        HAZARD_AT.into_iter().flat_map(|a| a..a + 4).filter(|&x| self.board[x] != 0)
    }
    fn can_aux(&self, i: usize, double: bool) -> bool {
        let (p, n) = (self.turn, 1 + u8::from(double));
        if self.aux_level(p, i) < n {
            return false;
        }
        match i {
            1 => self.deck_left() > 0,
            2 => self.me().money >= n.into() && self.track_reach(n, n, true) != 0,
            3 => self.me().money >= n.into() && self.track_reach(1, n, false) != 0,
            4 => self.track_reach(n, n, true) != 0,
            _ => true,
        }
    }
    fn deck_left(&self) -> usize {
        total(&self.me().draw) + total(&self.me().discard)
    }
    fn upgradable(&self) -> impl Iterator<Item = usize> + '_ {
        let q = self.me();
        (0..STATIONS).filter(move |&i| along(space_of(i)) < along(q.engine as usize) && self.can_upgrade(i))
    }
    fn can_upgrade(&self, i: usize) -> bool {
        let q = self.me();
        q.stations >> i & 1 == 0 && q.money >= STATION[i].0 && self.disc_choices(STATION[i].2, q.money - STATION[i].0, i) != 0
    }
    /// How many spaces an action moves the engine at most.
    fn engine_by(&self, fx: Fx) -> u8 {
        match fx {
            Fx::Engine(n) => n,
            Fx::EnginePerEngineer => self.me().workers[ENGINEER],
            Fx::EnginePerWoods => self.woods(self.turn) as u8,
            Fx::EnginePerHazard => total(&self.me().hazards) as u8,
            Fx::Ticket => 2,
            _ => 0,
        }
    }
    pub fn can(&self, fx: Fx) -> bool {
        let (p, q) = (self.turn, self.me());
        let any = || (0..COLORS).any(|c| self.hand_has(c) > 0);
        match fx {
            Fx::Sell(c, _) | Fx::Certify(c, ..) => self.hand_has(c.into()) > 0,
            Fx::Haul => self.hand_has(SANTA_GERTRUDIS) > 0,
            Fx::Pair(_) => (0..COLORS).any(|c| self.hand_has(c) > 1),
            Fx::Three => (BLACK_ANGUS..SHORTHORN).any(|c| self.hand_has(c) > 0),
            Fx::Exchange | Fx::AnyCert => any(),
            Fx::Scrap => total(&q.hand[COWS..]) > 0,
            Fx::Cert(_) | Fx::CertMax => self.cert_after(p, 9) > q.certs,
            Fx::Objective => total(&self.display) > 0,
            Fx::Hire(more) => (0..3).any(|w| self.can_hire(w, more)),
            Fx::Build(per) => { let mut any = false; self.builds(per, |_, _| any = true); any }
            Fx::Buy => (0..OFFERS).any(|i| self.can_buy(i, q.workers[COWBOY])) || total(&self.stock) > 0,
            Fx::Hazard(n) => q.money >= n.into() && self.hazards_there().next().is_some(),
            Fx::Bounty => OUTLAW.iter().any(|&x| self.board[x] != 0),
            Fx::Ticket => q.money >= 2 && self.track_reach(1, 2, false) != 0,
            Fx::Engine(_) | Fx::EnginePerEngineer | Fx::EnginePerWoods | Fx::EnginePerHazard => self.track_reach(1, self.engine_by(fx), false) != 0,
            Fx::Reverse | Fx::Extra => self.track_reach(1, 1, true) != 0,
            Fx::Aux => (0..AUXES).any(|i| self.can_aux(i, false) || self.can_aux(i, true)),
            Fx::MoneyPerWoods => self.woods(p) > 0,
            Fx::MoneyPerStation => q.stations != 0,
            Fx::OutlawPairs => self.pairs(p) > 0,
            Fx::DrawPerCowboy | Fx::Draw3 => self.deck_left() > 0,
            Fx::Upgrade => self.upgradable().next().is_some(),
            Fx::Copy => matches!(self.job(), Job::Local { node, .. } if self.beside(node.into()).next().is_some()),
            _ => true,
        }
    }

    /// The moves for the job on top; none if there is nothing to decide.
    fn options(&self) -> Mask {
        let mut m: Mask = [0; N_ACTIONS.div_ceil(64)];
        let (p, q) = (self.turn, self.me());
        let mut cards = false;       // may play objective cards
        let mut token = false;
        match self.job() {
            Job::Settle => {
                NEUTRAL_AT.iter().for_each(|&x| set(&mut m, NODE + x));
                token = true;
            }
            Job::Walk { max, how } => {
                let d = self.steps(q.herder.into(), max);
                let end = if how == How::Stroll { KANSAS_CITY } else { KANSAS_CITY + 1 };
                (0..end).filter(|&x| d[x] != NONE && d[x] > 0 && self.is_location(x)).for_each(|x| set(&mut m, NODE + x));
                if how == How::Stroll {
                    set(&mut m, DONE);
                }
                cards = how == How::Turn;
                token = how != How::Stroll;
            }
            Job::Fork { to, max, how, via } => {
                let x = self.forks(&self.ways(to.into(), max, how, via));
                (0..NODES).filter(|y| x >> y & 1 == 1).for_each(|y| set(&mut m, NODE + y));
            }
            Job::Local { tile, node, used, acted } => {
                let mut open = false;
                for (i, slot) in self.slots(tile, node).iter().enumerate().filter(|(_, x)| !x.is_empty()) {
                    if (used | self.spent[tile as usize]) >> i & 1 == 1 {
                        continue;
                    }
                    open = true;
                    for &fx in slot.iter().filter(|&&fx| self.can(fx)) {
                        if fx == Fx::Aux {
                            (0..2 * AUXES).filter(|&a| self.can_aux(a % AUXES, a >= AUXES)).for_each(|a| set(&mut m, AUX + a));
                        } else if fx == Fx::Copy {
                            self.beside(node.into()).for_each(|x| set(&mut m, NODE + x.0));
                        } else {
                            set(&mut m, EFFECT + fx.id());
                        }
                    }
                }
                if !acted {
                    (0..AUXES).filter(|&i| self.can_aux(i, false)).for_each(|i| set(&mut m, AUX + i));
                }
                cards = true;
                token = open || !acted;
                set(&mut m, DONE);
            }
            Job::Offer(a, b) => {
                for id in [a, b].into_iter().filter(|&x| x != NONE) {
                    if self.can(Fx::of(id.into())) {
                        set(&mut m, EFFECT + id as usize);
                    }
                }
                token = b == NONE;
                set(&mut m, DONE);
            }
            Job::Give(fx) => {
                let fits = |f: usize| match fx {
                    Fx::Pair(_) => f < COLORS && self.hand_has(f) > 1,
                    Fx::Three => (BLACK_ANGUS..SHORTHORN).contains(&f) && self.hand_has(f) > 0,
                    Fx::Scrap => f >= COLORS && self.hand_has(f) > 0,
                    _ => f < COLORS && self.hand_has(f) > 0,
                };
                (0..FACES).filter(|&f| fits(f)).for_each(|f| set(&mut m, CARD + f));
            }
            Job::Drop { opt, .. } => {
                (0..FACES).filter(|&f| self.hand_has(f) > 0).for_each(|f| set(&mut m, CARD + f));
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Draw { max, opt } => {
                (1..=(max as usize).min(self.deck_left())).for_each(|k| set(&mut m, NUMBER + k));
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Aux { opt } => {
                (0..2 * AUXES).filter(|&a| self.can_aux(a % AUXES, a >= AUXES)).for_each(|a| set(&mut m, AUX + a));
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Hire { more, opt } => {
                (0..3).filter(|&w| self.can_hire(w, more)).for_each(|w| set(&mut m, HIRE_A + w));
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Build { per, opt } => {
                self.builds(per, |b, _| set(&mut m, BUILD + b));
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Site { b, per } => self.builds(per, |x, at| if x == b as usize { set(&mut m, NODE + at) }),
            Job::Buy { cowboys, .. } => {
                (0..OFFERS).filter(|&i| self.can_buy(i, cowboys)).for_each(|i| set(&mut m, BUY + i));
                if cowboys > 0 && total(&self.stock) > 0 {
                    set(&mut m, DRAW_TWO);
                }
                set(&mut m, DONE);
            }
            Job::Hazard { price, opt } => {
                if q.money >= price.into() {
                    self.hazards_there().for_each(|x| set(&mut m, NODE + x));
                }
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Bounty { opt } => {
                OUTLAW.iter().filter(|&&x| self.board[x] != 0).for_each(|&x| set(&mut m, NODE + x));
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Objective { shown, opt, .. } => {
                (0..OBJECTIVES).filter(|&k| self.display[k] > 0).for_each(|k| set(&mut m, GAIN + k));
                if !shown && total(&self.stack) > 0 {
                    set(&mut m, OBJECTIVE_STACK);
                }
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Engine { .. } | Job::Back { .. } | Job::Extra | Job::Return => {
                let (x, opt) = match self.job() {
                    Job::Engine { max, opt } => (self.track_reach(1, max, false), opt),
                    Job::Back { n, .. } => (self.track_reach(n, n, true), false),
                    _ => (self.track_reach(1, TRACK as u8, true), false),
                };
                (0..TRACK).filter(|t| x >> t & 1 == 1).for_each(|t| set(&mut m, ENGINE + t));
                if opt {
                    set(&mut m, DONE);
                }
            }
            Job::Upgrade { station } => {
                let i = station as usize;
                if self.can_upgrade(i) {
                    Self::put_discs(&mut m, self.disc_choices(STATION[i].2, q.money - STATION[i].0, i));
                }
                set(&mut m, DONE);
            }
            Job::AnyStation => self.upgradable().for_each(|i| set(&mut m, STATION_A + i)),
            Job::Master { station } => {
                if self.masters[station as usize] != NONE {
                    (0..3).filter(|&w| q.workers[w] > 1).for_each(|w| set(&mut m, WORKER + w));
                }
                set(&mut m, DONE);
            }
            Job::Foresee(i) => {
                for t in self.foresight[i as usize].into_iter().filter(|&t| t != NONE && (t > 2 || !self.market_full())) {
                    set(&mut m, TILE + t as usize);
                }
                if m != [0; N_ACTIONS.div_ceil(64)] {
                    cards = true;
                    token = true;
                }
            }
            Job::Income => {
                CERTS.iter().filter(|&&c| c <= q.certs).for_each(|&c| set(&mut m, NUMBER + (q.certs - c) as usize));
                cards = true;
                token = true;
            }
            Job::Deliver { budget, extra } => {
                for (c, x) in CITY.iter().enumerate().filter(|(_, x)| x.value <= budget) {
                    let money = q.money - if extra { 0 } else { self.transport(p, c) };
                    if (q.cities[c] == 0 || c == 0 || c == NEW_YORK) && self.disc_choices(x.dark, money, NONE.into()) != 0 {
                        set(&mut m, CITY_A + c);
                    }
                }
                if extra {
                    set(&mut m, DONE);
                }
            }
            Job::Disc { city, extra } => {
                let money = q.money - if extra { 0 } else { self.transport(p, city.into()) };
                Self::put_discs(&mut m, self.disc_choices(CITY[city as usize].dark, money, NONE.into()));
            }
            Job::Landed | Job::Home | Job::EndTurn => {}
        }
        if cards {
            (0..OBJECTIVES).filter(|&k| q.hand[COWS + k] > 0).for_each(|k| set(&mut m, PLAY + k));
        }
        if token && q.tokens > 0 && self.deck_left() > 0 {
            set(&mut m, TOKEN);
        }
        m
    }

    /// Goes on from a position that a test has set up.
    #[cfg(test)]
    pub fn resume(&mut self, todo: Vec<Job>) {
        self.todo = todo;
        self.settle_up();
    }

    /// Does what needs no decision, until there is one.
    fn settle_up(&mut self) {
        loop {
            if self.over {
                self.mask = [0; N_ACTIONS.div_ceil(64)];
                return;
            }
            match self.job() {
                Job::Landed => {
                    self.todo.pop();
                    if let Some(i) = station_at(self.me().engine.into()) {
                        if i == STATIONS - 1 {
                            self.todo.push(Job::Return);
                        }
                        self.todo.push(Job::Upgrade { station: i as u8 });
                    }
                    continue;
                }
                Job::Home => {
                    self.todo.pop();
                    self.my().herder = START as u8;
                    self.refill_foresight();
                    self.log(What::Home, 0, 0, 0);
                    continue;
                }
                Job::EndTurn => {
                    self.end_turn();
                    continue;
                }
                _ => {}
            }
            let m = self.options();
            match m.iter().map(|x| x.count_ones()).sum::<u32>() {
                0 => {
                    self.todo.pop();
                }
                1 if !matches!(self.job(), Job::Walk { how: How::Turn, .. } | Job::Settle) => {
                    let i = m.iter().position(|&x| x != 0).unwrap();
                    self.act(64 * i + m[i].trailing_zeros() as usize);
                }
                _ => {
                    self.mask = m;
                    return;
                }
            }
        }
    }

    // ---- turns ----

    fn begin(&mut self) {
        self.spent = [0; NEUTRALS + PRIVATES];
        self.todo.clear();
        self.todo.push(Job::EndTurn);
        self.log(What::Turn, self.seats[self.turn].turns as i16 + 1, 0, 0);
        if self.me().turns == 0 {
            self.todo.push(Job::Settle);
            let n = total(&self.me().hand).saturating_sub(4);
            if n > 0 {
                self.todo.push(Job::Drop { n: n as u8, gone: false, opt: false });
            }
        } else {
            self.todo.push(Job::Walk { max: self.step_limit(self.turn), how: How::Turn });
        }
    }
    fn end_turn(&mut self) {
        let p = self.turn;
        self.draw_cards(self.hand_limit(p).saturating_sub(total(&self.me().hand)));
        self.my().turns += 1;
        self.turn = (p + 1) % self.n;
        if self.last == Some(self.turn as u8) {
            self.over = true;
        } else {
            self.begin();
        }
    }

    // ---- carrying things out ----

    /// An action that a card, a worker, or a station master tile offers.
    fn offer(&mut self, fx: &[Fx]) {
        let job = match *fx {
            [a, b] => Job::Offer(a.id() as u8, b.id() as u8),
            [Fx::Money(n)] => return self.get(n.into()),
            [Fx::Cert(n)] => return self.gain_certs(n),
            [Fx::Permanent(_)] => return,
            [Fx::Aux] => Job::Aux { opt: true },
            [Fx::Engine(max)] => Job::Engine { max, opt: true },
            [Fx::Draw3] => Job::Draw { max: 3, opt: true },
            [Fx::Hazard(price)] => Job::Hazard { price, opt: true },
            [Fx::Bounty] => Job::Bounty { opt: true },
            [Fx::Hire(more)] => Job::Hire { more, opt: true },
            [Fx::Build(per)] => Job::Build { per, opt: true },
            // not in Kansas City, from where it doesn't go on
            [Fx::Stroll] => if self.me().herder as usize == KANSAS_CITY { return } else { Job::Walk { max: 3, how: How::Stroll } },
            [fx] => Job::Offer(fx.id() as u8, NONE),
            _ => return,
        };
        self.todo.push(job);
    }

    fn aux(&mut self, i: usize, double: bool) {
        let n = 1 + u8::from(double);
        self.log(What::Aux, i as i16, n.into(), 0);
        match i {
            0 => self.get(n.into()),
            1 => {
                let k = self.draw_cards(n.into());
                self.todo.push(Job::Drop { n: k as u8, gone: false, opt: false });
            }
            2 => {
                self.pay(n.into());
                self.todo.push(Job::Back { n, then: 2 });
            }
            3 => {
                self.pay(n.into());
                self.todo.push(Job::Engine { max: n, opt: false });
            }
            _ => self.todo.push(Job::Back { n, then: 4 }),
        }
    }

    /// Uses an action that `can` be used.
    fn perform(&mut self, fx: Fx) {
        let p = self.turn;
        self.log(What::Use, fx.id() as i16, 0, 0);
        match fx {
            Fx::Money(n) => self.get(n.into()),
            Fx::Sell(c, n) => {
                self.give(c.into(), false);
                self.get(n.into());
            }
            Fx::Certify(c, n, money) => {
                self.give(c.into(), false);
                self.gain_certs(n);
                self.get(money.into());
            }
            Fx::Haul => {
                self.give(SANTA_GERTRUDIS, false);
                self.todo.push(Job::Engine { max: 2, opt: true });
            }
            Fx::Pair(_) | Fx::Three | Fx::Exchange | Fx::AnyCert | Fx::Scrap => self.todo.push(Job::Give(fx)),
            Fx::Cert(n) => self.gain_certs(n),
            Fx::CertMax => self.gain_certs(9),
            Fx::Objective => self.todo.push(Job::Objective { shown: false, hand: false, opt: false }),
            Fx::Hire(more) => self.todo.push(Job::Hire { more, opt: false }),
            Fx::Build(per) => self.todo.push(Job::Build { per, opt: false }),
            Fx::Buy => self.todo.push(Job::Buy { cowboys: self.me().workers[COWBOY], bought: false }),
            Fx::Hazard(price) => self.todo.push(Job::Hazard { price, opt: false }),
            Fx::Bounty => self.todo.push(Job::Bounty { opt: false }),
            Fx::Engine(_) | Fx::EnginePerEngineer | Fx::EnginePerWoods | Fx::EnginePerHazard => self.todo.push(Job::Engine { max: self.engine_by(fx), opt: false }),
            Fx::Ticket => {
                self.pay(2);
                self.todo.push(Job::Engine { max: 2, opt: false });
            }
            Fx::Reverse => self.todo.push(Job::Back { n: 1, then: REVERSE }),
            Fx::Aux => self.todo.push(Job::Aux { opt: false }),
            Fx::Herder(max) => {
                // the rest of the location is given up
                self.leave();
                self.todo.push(Job::Walk { max, how: How::Herder });
            }
            Fx::Stroll => self.todo.push(Job::Walk { max: 3, how: How::Stroll }),
            Fx::MoneyPerWoods => self.get(2 * self.woods(p) as i16),
            Fx::MoneyPerBuilder => self.get(self.me().workers[BUILDER].into()),
            Fx::MoneyPerEngineer => self.get(self.me().workers[ENGINEER].into()),
            Fx::MoneyPerStation => self.get(2 * self.me().stations.count_ones() as i16),
            Fx::OutlawPairs => {
                let n = self.pairs(p);
                self.gain_certs(2 * n);
                self.get(2 * i16::from(n));
            }
            Fx::DrawPerCowboy => self.todo.push(Job::Draw { max: self.me().workers[COWBOY], opt: false }),
            Fx::Draw3 => self.todo.push(Job::Draw { max: 3, opt: false }),
            Fx::Extra => self.todo.push(Job::Extra),
            Fx::Upgrade => self.todo.push(Job::AnyStation),
            Fx::Token => {
                self.my().tokens += 1;
                self.log(What::Token, 1, 0, 0);
            }
            Fx::Copy | Fx::Permanent(_) => {}
        }
    }

    fn mark_used(&mut self, slot: usize) {
        let i = self.todo.len() - 1;
        if let Job::Local { tile, used, acted, .. } = &mut self.todo[i] {
            *used |= 1 << slot;
            *acted = true;
            self.spent[*tile as usize] |= 1 << slot;
        }
    }
    /// The first open local action that this is.
    fn slot_of(&self, fx: Fx) -> Option<usize> {
        let Job::Local { tile, node, used, .. } = self.job() else { return None };
        if tile == NONE {
            return None;
        }
        let gone = used | self.spent[tile as usize];
        self.slots(tile, node).iter().enumerate().position(|(i, x)| gone >> i & 1 == 0 && x.contains(&fx))
    }

    /// Plays a move, which has to be legal.
    pub fn step(&mut self, a: usize) -> Result<(), String> {
        if self.over || a >= N_ACTIONS || !has(&self.mask, a) {
            return Err(format!("illegal move {a} for seat {} at {:?}", self.turn, self.job()));
        }
        self.events.clear();
        self.act(a);
        self.known();
        self.settle_up();
        self.known();
        Ok(())
    }

    /// What has left a hand has been seen.
    fn known(&mut self) {
        for q in &mut self.seats {
            (0..OBJECTIVES).for_each(|k| q.secret[k] = q.secret[k].min(q.hand[COWS + k]));
        }
    }

    fn act(&mut self, a: usize) {
        if a == TOKEN {
            self.my().tokens -= 1;
            self.log(What::Token, -1, 0, 0);
            self.todo.push(Job::Draw { max: 2, opt: false });
            return;
        }
        if (PLAY..GAIN).contains(&a) {
            let k = a - PLAY;
            self.my().hand[COWS + k] -= 1;
            self.my().area[k] += 1;
            self.log(What::Play, k as i16, 0, 0);
            if let Some(fx) = OBJECTIVE[k].fx {
                self.offer(&[fx]);
            }
            return;
        }
        let job = self.job();
        if a == DONE {
            self.todo.pop();
            return;
        }
        match job {
            Job::Settle => {
                self.todo.pop();
                self.my().herder = (a - NODE) as u8;
                self.log(What::Settle, (a - NODE) as i16, 0, 0);
                self.arrive(a - NODE);
            }
            Job::Walk { max, how } => {
                self.todo.pop();
                self.walk(a - NODE, max, how, 0);
            }
            Job::Fork { to, max, how, via } => {
                self.todo.pop();
                self.walk(to.into(), max, how, via | 1 << (a - NODE));
            }
            Job::Local { node, .. } => {
                if a >= AUX {
                    let i = a - AUX;
                    // as a local action if there is one: the others then stay open
                    match self.slot_of(Fx::Aux) {
                        Some(slot) => self.mark_used(slot),
                        None => {
                            // instead of all local actions
                            let at = self.todo.len() - 1;
                            self.todo[at] = Job::Local { tile: NONE, node, used: 0, acted: true };
                        }
                    }
                    self.aux(i % AUXES, i >= AUXES);
                } else if a >= NODE {
                    // the building to copy
                    let at = a - NODE;
                    let tile = self.beside(node.into()).find(|x| x.0 == at).unwrap().1;
                    self.mark_used(self.slot_of(Fx::Copy).unwrap());
                    self.log(What::Use, Fx::Copy.id() as i16, at as i16, 0);
                    // the copying building's own risk action is still there afterwards
                    self.todo.push(Job::Local { tile, node: at as u8, used: 0, acted: true });
                } else {
                    let fx = Fx::of(a - EFFECT);
                    let slot = self.slot_of(fx).unwrap();
                    self.mark_used(slot);
                    self.perform(fx);
                }
            }
            Job::Offer(..) => {
                self.todo.pop();
                // what is accepted is done; choosing nothing after all has no use
                self.perform(Fx::of(a - EFFECT));
            }
            Job::Give(fx) => {
                self.todo.pop();
                let f = a - CARD;
                self.give(f, false);
                match fx {
                    Fx::Pair(n) => {
                        self.give(f, false);
                        self.get(n.into());
                    }
                    Fx::Three => self.get(7),
                    Fx::Exchange => {
                        self.get(6);
                        self.todo.push(Job::Objective { shown: false, hand: true, opt: true });
                    }
                    Fx::AnyCert => self.gain_certs(1),
                    _ => self.gain_certs(2),
                }
            }
            Job::Drop { n, gone, opt } => {
                self.todo.pop();
                self.give(a - CARD, gone);
                if n > 1 {
                    self.todo.push(Job::Drop { n: n - 1, gone, opt });
                }
            }
            Job::Draw { .. } => {
                self.todo.pop();
                let k = self.draw_cards(a - NUMBER);
                self.todo.push(Job::Drop { n: k as u8, gone: false, opt: false });
            }
            Job::Aux { .. } => {
                self.todo.pop();
                self.aux((a - AUX) % AUXES, a - AUX >= AUXES);
            }
            Job::Hire { more, .. } => {
                self.todo.pop();
                let w = a - HIRE_A;
                let (row, price) = self.job_for(w).unwrap();
                let at = (0..N).find(|&i| self.jobs[row][i] == w as u8 + 1).unwrap();
                self.jobs[row][at] = 0;
                self.my().workers[w] += 1;
                self.log(What::Hire, w as i16, price + i16::from(more), (N * row + at) as i16);
                self.pay(price + i16::from(more));
                if let Some(fx) = WORKER_FX[w][self.me().workers[w] as usize - 2] {
                    self.offer(&[fx]);
                }
            }
            Job::Build { per, .. } => {
                self.todo.pop();
                self.todo.push(Job::Site { b: (a - BUILD) as u8, per });
            }
            Job::Site { b, per } => {
                self.todo.pop();
                let (p, at) = (self.turn, a - NODE);
                let mut need = self.private(b.into()).builders;
                if let On::Private(_, old) = self.on(at) {
                    need -= self.private(old.into()).builders;
                    self.my().built[old as usize] = NONE;
                }
                self.board[at] = On::Private(p as u8, b).byte();
                self.my().built[b as usize] = at as u8;
                self.log(What::Build, b.into(), at as i16, (need * per).into());
                self.pay((need * per).into());
            }
            Job::Buy { cowboys, .. } => {
                self.todo.pop();
                if a == DRAW_TWO {
                    (0..2).for_each(|_| { self.to_market(); });
                    self.todo.push(Job::Buy { cowboys: cowboys - 1, bought: true });
                    return;
                }
                let (x, y, need, price) = OFFER[a - BUY];
                for c in [x, y].into_iter().filter(|&c| c != 255) {
                    // the one with the most points
                    let (from, to) = of_color(c.into());
                    let k = (from..to).rev().find(|&k| self.market[k] > 0).unwrap();
                    self.market[k] -= 1;
                    self.my().discard[k] += 1;
                    self.log(What::Buy, k as i16, 0, 0);
                }
                self.pay(price);
                self.todo.push(Job::Buy { cowboys: cowboys - need, bought: true });
            }
            Job::Hazard { price, .. } => {
                self.todo.pop();
                let at = a - NODE;
                let On::Tile(t) = self.on(at) else { unreachable!() };
                let t = t as usize - T_HAZARDS;
                self.board[at] = 0;
                self.my().hazards[t / VARIANTS] += 1;
                self.my().hazard_points += VARIANT[t % VARIANTS].1;
                self.log(What::Hazard, at as i16, (t + T_HAZARDS) as i16, price.into());
                self.pay(price.into());
            }
            Job::Bounty { .. } => {
                self.todo.pop();
                let at = a - NODE;
                let i = OUTLAW.iter().position(|&x| x == at).unwrap();
                let On::Tile(t) = self.on(at) else { unreachable!() };
                self.board[at] = 0;
                self.my().outlaws[t as usize - T_GREEN_OUTLAW] += 1;
                self.log(What::Outlaw, at as i16, t.into(), i as i16);
                if i == 0 {
                    self.my().tokens += 1;
                    self.log(What::Token, 1, 0, 0);
                }
                self.get(BOUNTY[i]);
            }
            Job::Objective { hand, .. } => {
                self.todo.pop();
                let top = a == OBJECTIVE_STACK;
                let k = if top {
                    self.draws += 1;
                    pick(&mut self.stack, &mut self.rng).unwrap()
                } else {
                    self.display[a - GAIN] -= 1;
                    a - GAIN
                };
                let q = self.my();
                (if hand { &mut q.hand } else { &mut q.discard })[COWS + k] += 1;
                q.secret[k] += u8::from(top && hand);
                self.log(What::Objective, k as i16, top.into(), hand.into());
                self.fill_display();
            }
            Job::Engine { .. } => {
                self.todo.pop();
                self.move_engine(a - ENGINE);
                self.todo.push(Job::Landed);
            }
            Job::Back { n, then } => {
                self.todo.pop();
                self.move_engine(a - ENGINE);
                // the reward comes before the station (the designer's ruling)
                self.todo.push(Job::Landed);
                match then {
                    2 => self.gain_certs(n),
                    4 => {
                        self.get(n.into());
                        self.todo.push(Job::Drop { n, gone: true, opt: true });
                    }
                    _ => self.get(3),
                }
            }
            Job::Extra => {
                self.todo.pop();
                let budget = self.spaces_back(a - ENGINE);
                self.move_engine(a - ENGINE);
                self.todo.extend([Job::Landed, Job::Deliver { budget, extra: true }]);
            }
            Job::Return => {
                self.todo.pop();
                self.move_engine(a - ENGINE);
                self.get(3);
                self.todo.push(Job::Landed);
            }
            Job::AnyStation => {
                self.todo.pop();
                self.todo.push(Job::Upgrade { station: (a - STATION_A) as u8 });
            }
            Job::Upgrade { station } => {
                self.todo.pop();
                let i = station as usize;
                self.log(What::Upgrade, i as i16, STATION[i].0, 0);
                self.pay(STATION[i].0);
                self.take_disc(a);
                self.my().stations |= 1 << i;
                if i < MASTER_SPOTS {
                    self.todo.push(Job::Master { station });
                }
            }
            Job::Master { station } => {
                self.todo.pop();
                let (i, w) = (station as usize, a - WORKER);
                let m = std::mem::replace(&mut self.masters[i], NONE) as usize;
                self.posted[i] = w as u8 + 1;
                self.my().workers[w] -= 1;
                self.my().masters |= 1 << m;
                self.log(What::Master, m as i16, i as i16, w as i16);
                self.offer(MASTER[m].fx);
            }
            Job::Foresee(i) => {
                self.todo.pop();
                let t = a - TILE;
                let j = self.foresight[i as usize].iter().position(|&x| x as usize == t).unwrap();
                self.foresight[i as usize][j] = NONE;
                if t < 3 {
                    self.log(What::Tile, t as i16, (N * self.job_row as usize) as i16 + i16::from(self.job_at), i.into());
                    self.employ(t);
                } else {
                    let at = self.spot_for(t);
                    if let Some(at) = at {
                        self.board[at] = On::Tile(t as u8).byte();
                    }
                    self.log(What::Tile, t as i16, at.map_or(-1, |x| x as i16), i.into());
                }
            }
            Job::Income => {
                self.todo.pop();
                let (p, used) = (self.turn, (a - NUMBER) as u8);
                let budget = self.herd_value(p) + self.permanent(p) + used;
                self.my().certs -= used;
                self.log(What::Income, budget.into(), used.into(), 0);
                self.get(budget.into());
                for f in 0..FACES {
                    while self.hand_has(f) > 0 {
                        self.give(f, false);
                    }
                }
                self.todo.push(Job::Deliver { budget, extra: false });
            }
            Job::Deliver { extra, .. } => {
                self.todo.pop();
                self.todo.push(Job::Disc { city: (a - CITY_A) as u8, extra });
            }
            Job::Disc { city, extra } => {
                self.todo.pop();
                let c = city as usize;
                self.log(What::City, c as i16, 0, 0);
                self.take_disc(a);
                self.my().cities[c] += 1;
                if c == 0 {
                    self.get(4);
                }
                if !extra {
                    self.pay(self.transport(self.turn, c));
                }
                if self.me().cities[c] == 1 {
                    for (i, other) in [(c.wrapping_sub(1), c.wrapping_sub(1)), (c, c + 1)] {
                        if i < BETWEEN.len() && other < CITIES && self.me().cities[other] > 0 {
                            match BETWEEN[i].1 {
                                1 => self.todo.push(Job::Objective { shown: true, hand: false, opt: false }),
                                2 => {
                                    self.my().tokens += 1;
                                    self.log(What::Token, 1, 0, 0);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            Job::Landed | Job::Home | Job::EndTurn => unreachable!(),
        }
    }

    fn walk(&mut self, to: usize, max: u8, how: How, via: u64) {
        let ways = self.ways(to, max, how, via);
        if ways.len() == 1 {
            self.go(to, ways[0].0, how);
        } else {
            self.todo.push(Job::Fork { to: to as u8, max, how, via });
        }
    }

    /// The breeding values of the different types of cattle in hand.
    pub fn herd_value(&self, p: usize) -> u8 {
        (0..COLORS).filter(|&c| { let (a, b) = of_color(c); total(&self.seats[p].hand[a..b]) > 0 }).map(|c| CATTLE[c].value).sum()
    }

    // ---- points ----

    /// What a player has for the tasks of objective cards.
    pub fn haves(&self, p: usize) -> [u8; TASKS] {
        let q = &self.seats[p];
        let deck = |c: usize| { let (a, b) = of_color(c); (a..b).map(|k| q.hand[k] + q.draw[k] + q.discard[k]).sum::<u8>() };
        [self.buildings(p) as u8, deck(4) + deck(5) + deck(6), deck(SHORTHORN), deck(HEREFORD), q.outlaws[1], q.outlaws[0], total(&q.hazards) as u8,
            q.stations.count_ones() as u8, q.cities[NEW_YORK]]
    }
    /// The best choice of which objective cards of the deck to count, and of which tasks go to which card.
    /// Cards in the objective area always count. With `pairs`, every two that count are worth 3 more.
    pub fn objectives(&self, p: usize, pairs: bool) -> (i32, i32) {
        self.objectives_from(p, pairs, &[0; OBJECTIVES])
    }
    fn objectives_from(&self, p: usize, pairs: bool, without: &[u8; OBJECTIVES]) -> (i32, i32) {
        let q = &self.seats[p];
        let mut cards: Vec<(usize, bool)> = Vec::new();
        for k in 0..OBJECTIVES {
            cards.extend((0..q.area[k]).map(|_| (k, true)));
            cards.extend((0..q.hand[COWS + k] + q.draw[COWS + k] + q.discard[COWS + k] - without[k]).map(|_| (k, false)));
        }
        cards.sort_by_key(|x| -i32::from(OBJECTIVE[x.0].points + OBJECTIVE[x.0].penalty));
        /// The best (points of the cards, how many count) from card `i` on.
        fn go(cards: &[(usize, bool)], have: [u8; TASKS], got: i32, count: i32, bonus: i32, best: &mut (i32, i32, i32)) {
            let Some((&(k, forced), rest)) = cards.split_first() else {
                let all = got + bonus * (count / 2);
                if all > best.0 {
                    *best = (all, got, count);
                }
                return;
            };
            // as if all the rest were fulfilled
            let most: i32 = cards.iter().map(|x| i32::from(OBJECTIVE[x.0].points)).sum();
            if got + most + bonus * ((count + cards.len() as i32) / 2) <= best.0 {
                return;
            }
            let c = &OBJECTIVE[k];
            if (0..TASKS).all(|t| have[t] >= c.needs[t]) {
                go(rest, std::array::from_fn(|t| have[t] - c.needs[t]), got + i32::from(c.points), count + 1, bonus, best);
            }
            if !forced {
                go(rest, have, got, count, bonus, best);
            }
            if forced || bonus > 0 {
                go(rest, have, got - i32::from(c.penalty), count + 1, bonus, best);
            }
        }
        let mut best = (i32::MIN, 0, 0);
        go(&cards, self.haves(p), 0, 0, if pairs { 3 } else { 0 }, &mut best);
        (best.1, best.2)
    }
    pub fn city_points(&self, p: usize) -> i32 {
        let c = &self.seats[p].cities;
        (0..CITIES).map(|i| CITY_POINTS[i] * i32::from(c[i])).sum::<i32>() + (0..CITIES - 1).filter(|&i| c[i] > 0 && c[i + 1] > 0).map(|i| BETWEEN[i].0).sum::<i32>()
    }
    /// What each station master tile is worth to a player now.
    pub fn master_points(&self, p: usize, m: usize, counted: i32) -> i32 {
        let q = &self.seats[p];
        3 * match m {
            0 => counted / 2,
            1 => i32::from((q.certs + self.permanent(p)) / 2),
            2 => i32::from(self.pairs(p)),
            3 => total(&q.hazards) as i32 / 2,
            4 => return total(&q.workers) as i32,
            5 => q.stations.count_ones() as i32 / 2,
            6 => return 2 * self.buildings(p) as i32,
            _ => 0,
        }
    }
    /// The points if the game ended now.
    pub fn points(&self, p: usize) -> Points {
        self.points_from(p, &[0; OBJECTIVES])
    }
    /// As another player can work them out.
    pub fn points_seen(&self, p: usize) -> Points {
        self.points_from(p, &self.seats[p].secret)
    }
    fn points_from(&self, p: usize, without: &[u8; OBJECTIVES]) -> Points {
        let q = &self.seats[p];
        let (objectives, counted) = self.objectives_from(p, q.masters & 1 == 1, without);
        Points {
            money: i32::from(q.money / 5),
            buildings: (0..PRIVATES).filter(|&b| q.built[b] != 0 && q.built[b] != NONE).map(|b| i32::from(self.private(b).points)).sum(),
            cities: self.city_points(p),
            stations: (0..STATIONS).filter(|i| q.stations >> i & 1 == 1).map(|i| i32::from(STATION[i].1)).sum(),
            hazards: q.hazard_points.into(),
            cattle: (0..COWS).map(|k| i32::from(COW[k].1) * i32::from(q.hand[k] + q.draw[k] + q.discard[k])).sum(),
            objectives,
            masters: (0..MASTERS).filter(|m| q.masters >> m & 1 == 1).map(|m| self.master_points(p, m, counted)).sum(),
            workers: q.workers.iter().map(|&w| 4 * i32::from(w.saturating_sub(4))).sum(),
            disc: 3 * i32::from(1 - q.discs[D_STEP3]),
            market: 2 * i32::from(q.token),
        }
    }
    /// +1 for the winner (shared in a tie), -1 shared by the others, and a little for the margin.
    pub fn rewards(&self, coef: f64, clip: f64) -> [f32; N] {
        let mut out = [0.0; N];
        if !self.over {
            return out;
        }
        let x: Vec<i32> = (0..self.n).map(|p| self.points(p).total()).collect();
        let top = *x.iter().max().unwrap();
        let won = x.iter().filter(|&&y| y == top).count();
        for p in 0..self.n {
            let other = (0..self.n).filter(|&q| q != p).map(|q| x[q]).max().unwrap();
            let base = if x[p] == top { 1.0 / won as f64 } else if won < self.n { -1.0 / (self.n - won) as f64 } else { 0.0 };
            // everybody level: nobody has won
            let base = if won == self.n { 0.0 } else { base };
            out[p] = (base + coef * f64::from(x[p] - other).clamp(-clip, clip)) as f32;
        }
        out
    }

    pub fn is_legal(&self, a: usize) -> bool {
        has(&self.mask, a)
    }
    pub fn legal(&self) -> Vec<usize> {
        (0..N_ACTIONS).filter(|&a| has(&self.mask, a)).collect()
    }

    /// Deals anew what `seat` can't know: which of their cards the others hold, and everything still to be drawn.
    pub fn redeal(&mut self, seat: usize, rng: Rng) {
        self.rng = rng;
        self.quiet = true;
        self.events.clear();
        // (the hand of whoever is in the middle of a turn stays: what is to be decided goes with it)
        let turn = self.turn;
        for p in (0..self.n).filter(|&p| p != seat && p != turn) {
            let q = &mut self.seats[p];
            // objective cards that only they have seen: as good as any in the stack
            let unseen = std::mem::take(&mut q.secret);
            for (k, &m) in unseen.iter().enumerate() {
                q.hand[COWS + k] -= m;
                self.stack[k] += m;
            }
            let n = total(&q.hand);
            (0..KINDS).for_each(|k| q.draw[k] += q.hand[k]);
            q.hand = [0; KINDS];
            for _ in 0..n {
                let k = pick(&mut q.draw, &mut self.rng).unwrap();
                q.hand[k] += 1;
            }
            for _ in 0..total(&unseen) {
                let k = pick(&mut self.stack, &mut self.rng).unwrap();
                q.hand[COWS + k] += 1;
                q.secret[k] += 1;
            }
        }
    }
}
