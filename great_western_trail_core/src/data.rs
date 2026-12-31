//! What is in the box of Great Western Trail (second edition, base game): cattle, objective cards,
//! buildings, tiles, station masters, the trail and the railroad.

pub const COWBOY: usize = 0;
pub const BUILDER: usize = 1;
pub const ENGINEER: usize = 2;
pub const WORKERS: [&str; 3] = ["cowboy", "builder", "engineer"];

// ---- cattle and objective cards ----

pub struct Cattle {
    pub name: &'static str,
    /// Breeding value.
    pub value: u8,
}

/// The types of cattle, by color: gray, green, black, white; yellow, red, blue, brown, purple.
pub const COLORS: usize = 9;
pub const CATTLE: [Cattle; COLORS] = [
    Cattle { name: "Criollo", value: 1 },
    Cattle { name: "Santa Gertrudis", value: 2 },
    Cattle { name: "Pineywoods", value: 2 },
    Cattle { name: "Galloway", value: 2 },
    Cattle { name: "Black Angus", value: 3 },
    Cattle { name: "Longhorn", value: 3 },
    Cattle { name: "Corriente", value: 3 },
    Cattle { name: "Shorthorn", value: 4 },
    Cattle { name: "Hereford", value: 5 },
];
pub const CRIOLLO: usize = 0;
pub const SANTA_GERTRUDIS: usize = 1;
pub const PINEYWOODS: usize = 2;
pub const GALLOWAY: usize = 3;
pub const BLACK_ANGUS: usize = 4;
pub const SHORTHORN: usize = 7;
pub const HEREFORD: usize = 8;

/// Kinds of cattle cards: color, victory points, how many a herd starts with, how many the market has.
pub const COWS: usize = 13;
pub const COW: [(usize, u8, u8, u8); COWS] = [
    (0, 0, 5, 0), (1, 0, 3, 0), (2, 0, 3, 0), (3, 0, 3, 0),
    (4, 1, 0, 7), (5, 2, 0, 7), (6, 3, 0, 7),
    (7, 3, 0, 3), (7, 4, 0, 3), (7, 5, 0, 3),
    (8, 5, 0, 2), (8, 6, 0, 2), (8, 7, 0, 2),
];
/// The kinds of each color, fewest points first.
pub const fn of_color(c: usize) -> (usize, usize) {
    if c < SHORTHORN { (c, c + 1) } else if c == SHORTHORN { (7, 10) } else { (10, 13) }
}

/// What an objective card asks for, one at a time.
pub const TASKS: usize = 9;
pub const T_BUILDING: usize = 0;
pub const T_THREE: usize = 1;
pub const T_FOUR: usize = 2;
pub const T_FIVE: usize = 3;
pub const T_ORANGE: usize = 4;
pub const T_GREEN: usize = 5;
pub const T_HAZARD: usize = 6;
pub const T_STATION: usize = 7;
pub const T_NEW_YORK: usize = 8;

pub struct Objective {
    pub fx: Option<Fx>,
    pub needs: [u8; TASKS],
    pub points: i8,
    /// Lost if it isn't fulfilled.
    pub penalty: i8,
    pub copies: u8,
}

const fn goal(fx: Fx, needs: [u8; TASKS], points: i8, penalty: i8) -> Objective {
    Objective { fx: Some(fx), needs, points, penalty, copies: 1 }
}
const fn start(needs: [u8; TASKS]) -> Objective {
    Objective { fx: None, needs, points: 3, penalty: 0, copies: 0 }
}

/// Different objective cards; the last four are starting ones, of which everyone gets one.
pub const OBJECTIVES: usize = 25;
pub const DECK_OBJECTIVES: usize = 21;
pub const OBJECTIVE: [Objective; OBJECTIVES] = [
    //                       building 3 4 5 orange green hazard station New York
    goal(Fx::Money(2),       [1, 0, 0, 0, 2, 0, 0, 0, 0], 3, 2),
    goal(Fx::Money(2),       [1, 0, 0, 0, 1, 1, 0, 0, 0], 3, 2),
    goal(Fx::Money(2),       [0, 0, 1, 0, 0, 0, 2, 0, 0], 3, 2),
    goal(Fx::Money(2),       [0, 0, 0, 0, 0, 0, 1, 2, 0], 3, 2),
    goal(Fx::Money(2),       [1, 3, 0, 0, 0, 0, 0, 0, 0], 4, 2),
    Objective { fx: Some(Fx::Aux), needs: [0, 0, 0, 0, 0, 0, 0, 0, 1], points: 5, penalty: 3, copies: 4 },
    goal(Fx::Draw3,          [2, 0, 0, 0, 0, 0, 1, 0, 0], 3, 2),
    goal(Fx::Draw3,          [0, 0, 0, 0, 1, 1, 0, 1, 0], 3, 2),
    goal(Fx::Draw3,          [0, 0, 0, 1, 0, 0, 1, 0, 0], 3, 2),
    goal(Fx::Draw3,          [0, 0, 0, 0, 0, 2, 0, 1, 0], 3, 2),
    goal(Fx::Draw3,          [0, 3, 0, 0, 0, 0, 0, 1, 0], 4, 2),
    goal(Fx::Engine(2),      [0, 0, 2, 0, 0, 1, 0, 1, 0], 5, 3),
    goal(Fx::Engine(2),      [0, 1, 1, 1, 0, 0, 0, 0, 0], 5, 3),
    goal(Fx::Engine(2),      [2, 0, 0, 0, 0, 2, 0, 0, 0], 5, 3),
    goal(Fx::Engine(3),      [1, 0, 0, 0, 1, 0, 2, 0, 0], 5, 3),
    goal(Fx::Engine(3),      [0, 0, 0, 0, 0, 0, 2, 2, 0], 5, 3),
    goal(Fx::Stroll,         [2, 0, 0, 0, 0, 0, 2, 0, 0], 5, 2),
    goal(Fx::Stroll,         [0, 0, 0, 0, 2, 0, 0, 2, 0], 5, 2),
    goal(Fx::Stroll,         [0, 1, 1, 1, 0, 0, 0, 0, 0], 5, 2),
    goal(Fx::Stroll,         [0, 1, 1, 0, 0, 0, 2, 0, 0], 5, 2),
    goal(Fx::Stroll,         [2, 0, 0, 0, 0, 0, 0, 2, 0], 5, 2),
    start([1, 1, 1, 0, 0, 0, 0, 0, 0]),
    start([0, 0, 0, 0, 0, 1, 0, 2, 0]),
    start([2, 0, 0, 0, 0, 0, 1, 0, 0]),
    start([0, 0, 0, 0, 1, 0, 2, 0, 0]),
];
pub const DISPLAY: usize = 4;

/// Every kind of card a deck can hold: cattle, then objective cards.
pub const KINDS: usize = COWS + OBJECTIVES;
/// Cards as a player chooses among them: Shorthorns with different points are played alike.
pub const FACES: usize = COLORS + OBJECTIVES;

// ---- what actions do ----

/// One action as it is printed on a tile or card. The number of each (`Fx::id`) is also that of the move that
/// chooses it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fx {
    Money(u8),
    /// Discard a card of this color for so many dollars.
    Sell(u8, u8),
    /// Discard two cards of the same type for so many dollars.
    Pair(u8),
    /// Discard a card with a breeding value of 3 for $7.
    Three,
    /// Discard any cattle card: $6 and an objective card into the hand.
    Exchange,
    /// Discard any cattle card: a certificate.
    AnyCert,
    /// Discard a card of this color for so many certificates and dollars.
    Certify(u8, u8, u8),
    /// Discard an objective card: up to two certificates.
    Scrap,
    /// Discard a Santa Gertrudis: engine up to 2 forward.
    Haul,
    Cert(u8),
    /// As many certificates as possible.
    CertMax,
    Objective,
    /// Hire a worker for so much more.
    Hire(i8),
    /// Place a building at so much per builder.
    Build(u8),
    Buy,
    /// Remove a hazard for so much.
    Hazard(u8),
    Bounty,
    /// Engine up to so many spaces forward.
    Engine(u8),
    EnginePerEngineer,
    EnginePerWoods,
    EnginePerHazard,
    /// Pay $2: engine up to 2 forward.
    Ticket,
    /// Engine one back, and $3.
    Reverse,
    /// One single or one double auxiliary action.
    Aux,
    /// Herder up to so many steps forward, and use that location.
    Herder(u8),
    /// Objective card: herder up to 3 steps, without fees and without using the location.
    Stroll,
    MoneyPerWoods,
    MoneyPerBuilder,
    MoneyPerEngineer,
    MoneyPerStation,
    /// For every pair of a green and an orange outlaw: up to two certificates and $2.
    OutlawPairs,
    /// Draw up to as many cards as cowboys, then discard as many.
    DrawPerCowboy,
    Draw3,
    /// Extraordinary delivery.
    Extra,
    /// Copy an adjacent building.
    Copy,
    /// Upgrade a station behind the engine.
    Upgrade,
    /// Gain an exchange token.
    Token,
    /// A permanent certificate, or two.
    Permanent(u8),
}

/// Every action there is, in the order of the moves.
pub const FXS: [Fx; 53] = [
    Fx::Money(2), Fx::Money(4), Fx::Money(12),
    Fx::Sell(0, 2), Fx::Sell(0, 4), Fx::Sell(1, 2), Fx::Sell(2, 2), Fx::Sell(3, 2), Fx::Sell(3, 4),
    Fx::Pair(3), Fx::Pair(4), Fx::Three, Fx::Exchange, Fx::AnyCert,
    Fx::Certify(0, 1, 0), Fx::Certify(0, 2, 0), Fx::Certify(0, 1, 2), Fx::Certify(2, 2, 0), Fx::Scrap, Fx::Haul,
    Fx::Cert(1), Fx::Cert(2), Fx::CertMax, Fx::Objective,
    Fx::Hire(-2), Fx::Hire(-1), Fx::Hire(0), Fx::Hire(2), Fx::Build(1), Fx::Build(2), Fx::Buy,
    Fx::Hazard(0), Fx::Hazard(2), Fx::Hazard(5), Fx::Hazard(7), Fx::Bounty,
    Fx::Engine(2), Fx::Engine(3), Fx::Engine(4), Fx::EnginePerEngineer, Fx::EnginePerWoods, Fx::EnginePerHazard, Fx::Ticket, Fx::Reverse,
    Fx::Aux, Fx::Herder(1), Fx::Herder(2), Fx::Herder(3), Fx::Herder(4), Fx::Herder(5), Fx::Stroll,
    Fx::MoneyPerWoods, Fx::MoneyPerBuilder,
];
/// The rest of them, so that both lists stay readable.
pub const MORE_FXS: [Fx; 10] = [
    Fx::MoneyPerEngineer, Fx::MoneyPerStation, Fx::OutlawPairs, Fx::DrawPerCowboy, Fx::Draw3, Fx::Extra, Fx::Copy, Fx::Upgrade, Fx::Token, Fx::Permanent(1),
];
pub const EFFECTS: usize = FXS.len() + MORE_FXS.len();

impl Fx {
    pub fn id(self) -> usize {
        FXS.iter().chain(&MORE_FXS).position(|&x| x == self).unwrap_or(EFFECTS)
    }
    pub fn of(id: usize) -> Fx {
        if id < FXS.len() { FXS[id] } else { MORE_FXS[id - FXS.len()] }
    }
}

// ---- buildings ----

pub const NO_HAND: u8 = 0;
pub const GREEN: u8 = 1;
pub const BLACK: u8 = 2;

pub struct Building {
    pub builders: u8,
    pub points: u8,
    /// `GREEN` + `BLACK`: what others pay to pass.
    pub hand: u8,
    /// Its local actions, each once; one with two entries is either of them.
    pub does: &'static [&'static [Fx]],
}

const fn tile(builders: u8, points: u8, hand: u8, does: &'static [&'static [Fx]]) -> Building {
    Building { builders, points, hand, does }
}

pub const NEUTRALS: usize = 7;
pub const NEUTRAL: [Building; NEUTRALS] = [
    tile(0, 0, 0, &[&[Fx::Sell(3, 2)], &[Fx::Hire(0)], &[Fx::Hire(2)]]),
    tile(0, 0, 0, &[&[Fx::Sell(1, 2)], &[Fx::Build(2)]]),
    tile(0, 0, 0, &[&[Fx::Cert(1), Fx::Objective], &[Fx::EnginePerEngineer]]),
    tile(0, 0, 0, &[&[Fx::Bounty, Fx::Ticket], &[Fx::Aux]]),
    tile(0, 0, 0, &[&[Fx::Sell(2, 2)], &[Fx::Buy]]),
    tile(0, 0, 0, &[&[Fx::Pair(4)], &[Fx::Hazard(7)]]),
    tile(0, 0, 0, &[&[Fx::EnginePerEngineer], &[Fx::Aux]]),
];
/// Private buildings 1 to 12, each with its a side and its b side.
pub const PRIVATES: usize = 12;
pub const PRIVATE: [[Building; 2]; PRIVATES] = [
    [tile(1, 1, GREEN, &[&[Fx::MoneyPerWoods]]),
     tile(1, 1, GREEN, &[&[Fx::Scrap], &[Fx::Reverse]])],
    [tile(1, 1, 0, &[&[Fx::Sell(3, 4)], &[Fx::Buy]]),
     tile(1, 1, 0, &[&[Fx::Haul], &[Fx::Sell(0, 2)]])],
    [tile(1, 1, 0, &[&[Fx::Pair(3)], &[Fx::Herder(1)]]),
     tile(2, 3, 0, &[&[Fx::Aux], &[Fx::Herder(1)]])],
    [tile(2, 3, BLACK, &[&[Fx::Hazard(5)], &[Fx::Herder(2)]]),
     tile(2, 3, BLACK, &[&[Fx::DrawPerCowboy], &[Fx::Herder(3)]])],
    [tile(3, 4, 0, &[&[Fx::Three], &[Fx::Aux]]),
     tile(3, 4, 0, &[&[Fx::Certify(2, 2, 0)], &[Fx::MoneyPerEngineer]])],
    [tile(4, 5, 0, &[&[Fx::Hire(-1)], &[Fx::EnginePerEngineer]]),
     tile(4, 5, 0, &[&[Fx::Copy]])],
    [tile(5, 6, GREEN | BLACK, &[&[Fx::OutlawPairs]]),
     tile(5, 6, GREEN | BLACK, &[&[Fx::EnginePerWoods]])],
    [tile(5, 6, GREEN, &[&[Fx::Bounty, Fx::Aux], &[Fx::Engine(2)]]),
     tile(6, 8, 0, &[&[Fx::Exchange]])],
    [tile(7, 9, 0, &[&[Fx::Engine(3)], &[Fx::Extra]]),
     tile(6, 8, 0, &[&[Fx::Upgrade]])],
    [tile(9, 13, BLACK, &[&[Fx::CertMax], &[Fx::Herder(5)]]),
     tile(8, 11, BLACK, &[&[Fx::Money(4)], &[Fx::Engine(4)], &[Fx::Herder(4)]])],
    [tile(12, 20, 0, &[&[Fx::Hazard(2)], &[Fx::Hazard(2)]]),
     tile(5, 10, 0, &[&[Fx::EnginePerHazard]])],
    [tile(4, 5, 0, &[&[Fx::MoneyPerBuilder], &[Fx::Herder(1)]]),
     tile(3, 4, 0, &[&[Fx::MoneyPerStation], &[Fx::Token]])],
];

// ---- players' boards ----

/// What happens when a worker takes the second to the sixth space of its row.
pub const WORKER_FX: [[Option<Fx>; 5]; 3] = [
    [None, None, Some(Fx::Hazard(0)), None, Some(Fx::Bounty)],
    [None, None, Some(Fx::Build(1)), None, Some(Fx::Build(1))],
    [Some(Fx::Certify(0, 1, 0)), Some(Fx::Sell(0, 2)), Some(Fx::Hire(-2)), Some(Fx::Certify(0, 2, 0)), Some(Fx::Sell(0, 4))],
];
pub const ROW: u8 = 6;

/// The kinds of disc spaces on a player's board, and how many there are of each. The first six have white corners.
pub const DISCS: usize = 10;
pub const DISC: [u8; DISCS] = [1, 1, 2, 2, 2, 1, 1, 1, 1, 2];
pub const WHITE_DISCS: usize = 6;
pub const D_CERT4: usize = 5;
pub const D_CERT6: usize = 6;
/// Step limit, +$3.
pub const D_STEP: usize = 7;
/// Step limit, 3 points.
pub const D_STEP3: usize = 8;
pub const D_HAND: usize = 9;
pub const HAND_PRICE: i16 = 5;
pub const AUXES: usize = 5;
/// The spaces of the certificate track.
pub const CERTS: [u8; 6] = [0, 1, 2, 3, 4, 6];

// ---- the job market ----

pub const JOB_ROWS: usize = 12;
pub const HIRE: [i16; JOB_ROWS] = [6, 6, 7, 5, 7, 9, 6, 8, 10, 6, 5, 4];
/// The cattle market is filled up when the token moves on to these rows.
pub const REFILL: [usize; 2] = [6, 9];
/// Cards in the cattle market with 2, 3 and 4 players.
pub const MARKET: [usize; 3] = [7, 10, 13];

/// Ways to buy cattle: (first color, second or 255, cowboys, price). One entry for each move.
pub const OFFERS: usize = 17;
pub const OFFER: [(u8, u8, u8, i16); OFFERS] = [
    (4, 255, 1, 6), (5, 255, 1, 6), (6, 255, 1, 6),
    (4, 255, 2, 3), (5, 255, 2, 3), (6, 255, 2, 3),
    (4, 4, 3, 5), (5, 5, 3, 5), (6, 6, 3, 5), (4, 5, 3, 5), (4, 6, 3, 5), (5, 6, 3, 5),
    (7, 255, 1, 12), (7, 255, 3, 6), (7, 7, 5, 8),
    (8, 255, 2, 12), (8, 255, 4, 6),
];

// ---- tiles of the Kansas City supply ----

/// Kinds of tiles: three workers, a green and an orange outlaw, then five hazard tiles for each of flood, drought and rockfall.
pub const TILES: usize = 20;
pub const T_GREEN_OUTLAW: usize = 3;
pub const T_ORANGE_OUTLAW: usize = 4;
pub const T_HAZARDS: usize = 5;
pub const VARIANTS: usize = 5;
/// (hand, points, copies) of the hazard tiles of each type.
pub const VARIANT: [(u8, u8, u8); VARIANTS] = [(BLACK, 3, 1), (BLACK, 2, 1), (GREEN, 4, 2), (GREEN, 3, 1), (GREEN, 2, 1)];
pub const HAZARDS: [&str; 3] = ["flood", "drought", "rockfall"];
/// Tiles with a 1, 2 and 3 on the back.
pub const fn supply(bag: usize, kind: usize) -> u8 {
    match (bag, kind) {
        (0, T_GREEN_OUTLAW) => 9,
        (0, T_ORANGE_OUTLAW) => 8,
        (1, 0..=2) => 11,
        (2, 0..=2) => 7,
        (2, T_GREEN_OUTLAW) => 2,
        (2, T_ORANGE_OUTLAW) => 3,
        (0, 5..=19) => VARIANT[(kind - 5) % 5].2,
        _ => 0,
    }
}

// ---- the trail ----

/// Spaces, in the order in which herders come by. After Kansas City are the three outlaw spaces beside the trail.
pub const NODES: usize = 52;
pub const START: usize = 0;
pub const FLOOD: usize = 5;
pub const DROUGHT: usize = 12;
pub const TRAIL_OUTLAWS: usize = 25;
pub const ROCKFALL: usize = 36;
pub const KANSAS_CITY: usize = 48;
pub const OUTLAWS: usize = 9;
/// The outlaw section's spaces 1 to 9.
pub const OUTLAW: [usize; OUTLAWS] = [49, 50, 51, 25, 26, 27, 28, 29, 30];
/// What the outlaws on them are worth: an exchange token, then dollars.
pub const BOUNTY: [i16; OUTLAWS] = [0, 1, 2, 3, 4, 5, 6, 8, 10];
/// The spaces of the neutral buildings, A to G.
pub const NEUTRAL_AT: [usize; NEUTRALS] = [1, 11, 20, 23, 33, 42, 45];
pub const HAZARD_AT: [usize; 3] = [FLOOD, DROUGHT, ROCKFALL];
/// Where the trail goes on from each space: one or two spaces.
pub fn next(node: usize) -> &'static [usize] {
    match node {
        1 => &[2, 5],
        4 | 10 => &[11],
        11 => &[17, 12],
        16 | 19 => &[20],
        20 => &[23, 21],
        22 | 24 | 32 => &[33],
        23 => &[24, 25],
        33 => &[34, 36],
        35 | 41 => &[42],
        42 => &[43, 44],
        43 | 44 => &[45],
        45 => &[46, 47],
        46 | 47 => &[KANSAS_CITY],
        KANSAS_CITY.. => &[],
        _ => &ONWARD[node][..],
    }
}
/// The space after each, for the many with only one.
static ONWARD: [[usize; 1]; NODES] = {
    let (mut x, mut i) = ([[0]; NODES], 0);
    while i < NODES {
        x[i][0] = i + 1;
        i += 1;
    }
    x
};
pub const BUILDING_SPACES: usize = 22;
pub const BUILDING_AT: [usize; BUILDING_SPACES] = [2, 3, 4, 9, 10, 16, 17, 18, 19, 21, 22, 24, 31, 32, 34, 35, 40, 41, 43, 44, 46, 47];
pub fn is_building_space(node: usize) -> bool {
    BUILDING_AT.contains(&node)
}
/// Building spaces with a tree.
pub fn in_woods(node: usize) -> bool {
    matches!(node, 10 | 17 | 21 | 22 | 34 | 35 | 41 | 44)
}
/// The risk action attached to a building space.
pub fn risk(node: usize) -> Option<Fx> {
    match node {
        9 | 16 | 31 | 40 => Some(Fx::AnyCert),
        10 | 32 | 41 => Some(Fx::Certify(0, 1, 2)),
        _ => None,
    }
}

// ---- the railroad ----

/// Spaces 0 to 39, then the nine turnouts.
pub const TRACK: usize = 49;
pub const LAST: usize = 39;
pub const STATIONS: usize = 10;
/// The numbered space before each turnout.
pub const TURNOUT: [usize; 9] = [4, 7, 10, 13, 16, 21, 25, 29, 33];
/// What upgrading each station costs, its points, and whether its corners are dark.
pub const STATION: [(i16, u8, bool); STATIONS] = [
    (2, 1, false), (2, 1, false), (4, 2, false), (4, 2, false), (6, 3, true), (8, 5, true), (7, 6, true), (6, 7, true), (5, 8, true), (3, 9, true),
];
pub const MASTER_SPOTS: usize = 5;

pub struct Master {
    /// What it does at once: one of these, or permanent certificates.
    pub fx: &'static [Fx],
    /// Points at the end, as shown.
    pub points: &'static str,
}
pub const MASTERS: usize = 9;
pub const MASTER: [Master; MASTERS] = [
    Master { fx: &[Fx::Hazard(0), Fx::Bounty], points: "3 for every 2 objective cards in your objective area" },
    Master { fx: &[Fx::Permanent(1)], points: "3 for every 2 certificates" },
    Master { fx: &[Fx::Permanent(1)], points: "3 for each pair of a green and an orange outlaw" },
    Master { fx: &[Fx::Permanent(1)], points: "3 for every 2 hazard tiles" },
    Master { fx: &[Fx::Money(2)], points: "1 for each worker" },
    Master { fx: &[Fx::Permanent(1)], points: "3 for every 2 stations with your disc" },
    Master { fx: &[Fx::Cert(2)], points: "2 for each of your buildings on the board" },
    Master { fx: &[Fx::Permanent(2)], points: "" },
    Master { fx: &[Fx::Money(12)], points: "" },
];

pub struct City {
    pub name: &'static str,
    pub value: u8,
    pub dark: bool,
}
pub const CITIES: usize = 10;
pub const NEW_YORK: usize = 9;
const fn city(name: &'static str, value: u8, dark: bool) -> City {
    City { name, value, dark }
}
pub const CITY: [City; CITIES] = [
    city("Kansas City", 0, false), city("Fulton", 1, false), city("St. Louis", 4, false), city("Bloomington", 6, false), city("Peoria", 8, false),
    city("Chicago", 10, true), city("Toledo", 12, true), city("Pittsburgh", 14, false), city("Philadelphia", 16, true), city("New York", 18, true),
];
/// Between each city and the next, once both have a player's disc: points, and an objective card (1) or an exchange token (2).
pub const BETWEEN: [(i32, u8); CITIES - 1] = [(0, 0), (-3, 1), (0, 2), (0, 1), (0, 1), (6, 0), (8, 0), (4, 0), (0, 0)];
/// Points for a disc in the city itself.
pub const CITY_POINTS: [i32; CITIES] = [-6, 0, 0, 0, 0, 0, 0, 0, 6, 9];
/// A cross lies on the track after each of these spaces.
pub const CROSS: [usize; 11] = [3, 4, 5, 7, 9, 10, 11, 13, 15, 16, 17];

/// Fees for a green and a black hand with 2, 3 and 4 players.
pub const FEE: [[i16; 2]; 3] = [[2, 2], [2, 1], [1, 2]];
