//! What is in the box: the 73 building cards, 12 Wonders, 10 Progress tokens and the three
//! structures of the base game, with their published names, costs and effects.

pub const WOOD: usize = 0;
pub const CLAY: usize = 1;
pub const STONE: usize = 2;
pub const GLASS: usize = 3;
pub const PAPYRUS: usize = 4;
pub const RESOURCES: [&str; 5] = ["wood", "clay", "stone", "glass", "papyrus"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Brown,
    Grey,
    Blue,
    Green,
    Yellow,
    Red,
    Purple,
}

pub const KINDS: [&str; 7] = ["brown", "grey", "blue", "green", "yellow", "red", "purple"];

/// The scientific symbols; `LAW` is only on the Progress token.
pub const SYMBOLS: [&str; 7] = ["wheel", "mortar", "pendulum", "quill", "sundial", "armillary", "law"];
pub const LAW_SYMBOL: usize = 6;

/// What the Guilds count, in the city that has the most of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guild {
    /// 1 coin now and 1 point at the end for each card of these colours.
    Cards(&'static [Kind]),
    /// 2 points for each Wonder built.
    Wonders,
    /// 1 point for each set of 3 coins.
    Coins,
}

#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub name: &'static str,
    /// 1 to 3; 4 for the Guilds, which are shuffled into Age III and have a back of their own.
    pub age: u8,
    pub kind: Kind,
    pub coins: u8,
    /// Resources needed, as in `RESOURCES`.
    pub needs: [u8; 5],
    /// The card whose owner builds this one for free.
    pub free_after: Option<&'static str>,
    pub makes: [u8; 5],
    /// Makes one of wood, clay and stone; or one of glass and papyrus.
    pub any_raw: bool,
    pub any_goods: bool,
    /// Resources that cost 1 coin from now on.
    pub fixed: [bool; 5],
    pub points: u8,
    pub shields: u8,
    pub symbol: Option<u8>,
    pub gain: u8,
    /// Coins for each own card of this colour, or for each own Wonder (None).
    pub gain_per: Option<(Option<Kind>, u8)>,
    pub guild: Option<Guild>,
}

const PLAIN: Card = Card {
    name: "", age: 1, kind: Kind::Brown, coins: 0, needs: [0; 5], free_after: None, makes: [0; 5], any_raw: false,
    any_goods: false, fixed: [false; 5], points: 0, shields: 0, symbol: None, gain: 0, gain_per: None, guild: None,
};

/// "WWG" as counts.
const fn res(s: &str) -> [u8; 5] {
    let (b, mut out, mut i) = (s.as_bytes(), [0; 5], 0);
    while i < b.len() {
        let r = match b[i] {
            b'W' => WOOD,
            b'C' => CLAY,
            b'S' => STONE,
            b'G' => GLASS,
            b'P' => PAPYRUS,
            _ => panic!("not a resource"),
        };
        out[r] += 1;
        i += 1;
    }
    out
}

const fn brown(name: &'static str, age: u8, coins: u8, makes: &str) -> Card {
    Card { name, age, kind: Kind::Brown, coins, makes: res(makes), ..PLAIN }
}
const fn grey(name: &'static str, age: u8, coins: u8, makes: &str) -> Card {
    Card { name, age, kind: Kind::Grey, coins, makes: res(makes), ..PLAIN }
}
const fn red(name: &'static str, age: u8, coins: u8, needs: &str, shields: u8, free_after: Option<&'static str>) -> Card {
    Card { name, age, kind: Kind::Red, coins, needs: res(needs), shields, free_after, ..PLAIN }
}
const fn green(name: &'static str, age: u8, coins: u8, needs: &str, symbol: u8, points: u8,
               free_after: Option<&'static str>) -> Card {
    Card { name, age, kind: Kind::Green, coins, needs: res(needs), symbol: Some(symbol), points, free_after, ..PLAIN }
}
const fn blue(name: &'static str, age: u8, needs: &str, points: u8, free_after: Option<&'static str>) -> Card {
    Card { name, age, kind: Kind::Blue, needs: res(needs), points, free_after, ..PLAIN }
}
const fn yellow(name: &'static str, age: u8, coins: u8, needs: &str) -> Card {
    Card { name, age, kind: Kind::Yellow, coins, needs: res(needs), ..PLAIN }
}
const fn trade(name: &'static str, needs: &str, per: Option<Kind>, each: u8, free_after: Option<&'static str>) -> Card {
    Card { gain_per: Some((per, each)), points: 3, free_after, ..yellow(name, 3, 0, needs) }
}
const fn guild(name: &'static str, needs: &str, what: Guild) -> Card {
    Card { name, age: 4, kind: Kind::Purple, needs: res(needs), guild: Some(what), ..PLAIN }
}

const WHEEL: u8 = 0;
const MORTAR: u8 = 1;
const PENDULUM: u8 = 2;
const QUILL: u8 = 3;
const SUNDIAL: u8 = 4;
const ARMILLARY: u8 = 5;

pub const N_CARDS: usize = 73;
/// Where each age's cards begin; the last entry but one is where the Guilds do.
pub const AGE_AT: [usize; 5] = [0, 23, 46, 66, 73];

pub static CARDS: [Card; N_CARDS] = [
    // Age I
    brown("Lumber Yard", 1, 0, "W"),
    brown("Logging Camp", 1, 1, "W"),
    brown("Clay Pool", 1, 0, "C"),
    brown("Clay Pit", 1, 1, "C"),
    brown("Quarry", 1, 0, "S"),
    brown("Stone Pit", 1, 1, "S"),
    grey("Glassworks", 1, 1, "G"),
    grey("Press", 1, 1, "P"),
    red("Guard Tower", 1, 0, "", 1, None),
    red("Stable", 1, 0, "W", 1, None),
    red("Garrison", 1, 0, "C", 1, None),
    red("Palisade", 1, 2, "", 1, None),
    green("Workshop", 1, 0, "P", PENDULUM, 1, None),
    green("Apothecary", 1, 0, "G", WHEEL, 1, None),
    green("Scriptorium", 1, 2, "", QUILL, 0, None),
    green("Pharmacist", 1, 2, "", MORTAR, 0, None),
    blue("Theater", 1, "", 3, None),
    blue("Altar", 1, "", 3, None),
    blue("Baths", 1, "S", 3, None),
    Card { fixed: [false, false, true, false, false], ..yellow("Stone Reserve", 1, 3, "") },
    Card { fixed: [false, true, false, false, false], ..yellow("Clay Reserve", 1, 3, "") },
    Card { fixed: [true, false, false, false, false], ..yellow("Wood Reserve", 1, 3, "") },
    Card { gain: 4, ..yellow("Tavern", 1, 0, "") },
    // Age II
    brown("Sawmill", 2, 2, "WW"),
    brown("Brickyard", 2, 2, "CC"),
    brown("Shelf Quarry", 2, 2, "SS"),
    grey("Glass-Blower", 2, 0, "G"),
    grey("Drying Room", 2, 0, "P"),
    red("Walls", 2, 0, "SS", 2, None),
    red("Horse Breeders", 2, 0, "CW", 1, Some("Stable")),
    red("Barracks", 2, 3, "", 1, Some("Garrison")),
    red("Archery Range", 2, 0, "SWP", 2, None),
    red("Parade Ground", 2, 0, "CCG", 2, None),
    green("Library", 2, 0, "SWG", QUILL, 2, Some("Scriptorium")),
    green("Dispensary", 2, 0, "CCS", MORTAR, 2, Some("Pharmacist")),
    green("School", 2, 0, "WPP", WHEEL, 1, None),
    green("Laboratory", 2, 0, "WGG", PENDULUM, 1, None),
    blue("Courthouse", 2, "WWG", 5, None),
    blue("Statue", 2, "CC", 4, Some("Theater")),
    blue("Temple", 2, "WP", 4, Some("Altar")),
    blue("Aqueduct", 2, "SSS", 5, Some("Baths")),
    blue("Rostrum", 2, "SW", 4, None),
    Card { any_goods: true, ..yellow("Forum", 2, 3, "C") },
    Card { any_raw: true, ..yellow("Caravansery", 2, 2, "GP") },
    Card { fixed: [false, false, false, true, true], ..yellow("Customs House", 2, 4, "") },
    Card { gain: 6, ..yellow("Brewery", 2, 0, "") },
    // Age III
    red("Arsenal", 3, 0, "CCCWW", 3, None),
    red("Pretorium", 3, 8, "", 3, None),
    red("Fortifications", 3, 0, "SSCP", 2, Some("Palisade")),
    red("Siege Workshop", 3, 0, "WWWG", 2, Some("Archery Range")),
    red("Circus", 3, 0, "CCSS", 2, Some("Parade Ground")),
    green("Academy", 3, 0, "SWGG", SUNDIAL, 3, None),
    green("Study", 3, 0, "WWGP", SUNDIAL, 3, None),
    green("University", 3, 0, "CGP", ARMILLARY, 2, Some("School")),
    green("Observatory", 3, 0, "SPP", ARMILLARY, 2, Some("Laboratory")),
    blue("Palace", 3, "CSWGG", 7, None),
    blue("Town Hall", 3, "SSSWW", 7, None),
    blue("Obelisk", 3, "SSG", 5, None),
    blue("Gardens", 3, "CCWW", 6, Some("Statue")),
    blue("Pantheon", 3, "CWPP", 6, Some("Temple")),
    blue("Senate", 3, "CCSP", 5, Some("Rostrum")),
    trade("Chamber of Commerce", "PP", Some(Kind::Grey), 3, None),
    trade("Port", "WGP", Some(Kind::Brown), 2, None),
    trade("Armory", "SSG", Some(Kind::Red), 1, None),
    trade("Lighthouse", "CCG", Some(Kind::Yellow), 1, Some("Tavern")),
    trade("Arena", "CSW", None, 2, Some("Brewery")),
    // Guilds
    guild("Merchants Guild", "CWGP", Guild::Cards(&[Kind::Yellow])),
    guild("Shipowners Guild", "CSGP", Guild::Cards(&[Kind::Brown, Kind::Grey])),
    guild("Builders Guild", "SSCWG", Guild::Wonders),
    guild("Magistrates Guild", "WWCP", Guild::Cards(&[Kind::Blue])),
    guild("Scientists Guild", "CCWW", Guild::Cards(&[Kind::Green])),
    guild("Moneylenders Guild", "SSWW", Guild::Coins),
    guild("Tacticians Guild", "SSCP", Guild::Cards(&[Kind::Red])),
];

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub const NONE: u8 = 255;

/// For each card, the one that makes it free (`NONE`: no such card).
pub static FREE_AFTER: [u8; N_CARDS] = {
    let (mut out, mut i) = ([NONE; N_CARDS], 0);
    while i < N_CARDS {
        if let Some(name) = CARDS[i].free_after {
            let mut j = 0;
            while !same(CARDS[j].name, name) {
                j += 1;
            }
            out[i] = j as u8;
        }
        i += 1;
    }
    out
};

/// The other way round: the card that each one makes free.
pub static LEADS_TO: [u8; N_CARDS] = {
    let (mut out, mut i) = ([NONE; N_CARDS], 0);
    while i < N_CARDS {
        if FREE_AFTER[i] != NONE {
            out[FREE_AFTER[i] as usize] = i as u8;
        }
        i += 1;
    }
    out
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Nothing,
    /// Put a brown (or grey) card of the opponent's city in the discard pile.
    DestroyBrown,
    DestroyGrey,
    /// Build a card from the discard pile for free.
    Mausoleum,
    /// Take one of 3 Progress tokens drawn from those that aren't in the game.
    Library,
}

#[derive(Clone, Copy, Debug)]
pub struct Wonder {
    pub name: &'static str,
    pub needs: [u8; 5],
    pub points: u8,
    pub shields: u8,
    pub gain: u8,
    /// Coins the opponent loses.
    pub fine: u8,
    pub again: bool,
    pub any_raw: bool,
    pub any_goods: bool,
    pub power: Power,
}

const W0: Wonder = Wonder {
    name: "", needs: [0; 5], points: 0, shields: 0, gain: 0, fine: 0, again: false, any_raw: false, any_goods: false,
    power: Power::Nothing,
};

pub const N_WONDERS: usize = 12;

pub static WONDERS: [Wonder; N_WONDERS] = [
    Wonder { name: "The Appian Way", needs: res("SSCCP"), points: 3, gain: 3, fine: 3, again: true, ..W0 },
    Wonder { name: "Circus Maximus", needs: res("SSWG"), points: 3, shields: 1, power: Power::DestroyGrey, ..W0 },
    Wonder { name: "The Colossus", needs: res("CCCG"), points: 3, shields: 2, ..W0 },
    Wonder { name: "The Great Library", needs: res("WWWGP"), points: 4, power: Power::Library, ..W0 },
    Wonder { name: "The Great Lighthouse", needs: res("WSPP"), points: 4, any_raw: true, ..W0 },
    Wonder { name: "The Hanging Gardens", needs: res("WWGP"), points: 3, gain: 6, again: true, ..W0 },
    Wonder { name: "The Mausoleum", needs: res("CCGGP"), points: 2, power: Power::Mausoleum, ..W0 },
    Wonder { name: "Piraeus", needs: res("WWSC"), points: 2, any_goods: true, again: true, ..W0 },
    Wonder { name: "The Pyramids", needs: res("SSSP"), points: 9, ..W0 },
    Wonder { name: "The Sphinx", needs: res("SCGG"), points: 6, again: true, ..W0 },
    Wonder { name: "The Statue of Zeus", needs: res("SWCPP"), points: 3, shields: 1, power: Power::DestroyBrown, ..W0 },
    Wonder { name: "The Temple of Artemis", needs: res("WSGP"), gain: 12, again: true, ..W0 },
];

pub const N_TOKENS: usize = 10;
pub const TOKENS: [&str; N_TOKENS] = ["Agriculture", "Architecture", "Economy", "Law", "Masonry", "Mathematics",
                                      "Philosophy", "Strategy", "Theology", "Urbanism"];
pub const AGRICULTURE: usize = 0;
pub const ARCHITECTURE: usize = 1;
pub const ECONOMY: usize = 2;
pub const LAW: usize = 3;
pub const MASONRY: usize = 4;
pub const MATHEMATICS: usize = 5;
pub const PHILOSOPHY: usize = 6;
pub const STRATEGY: usize = 7;
pub const THEOLOGY: usize = 8;
pub const URBANISM: usize = 9;

/// Cards in an age's structure.
pub const SLOTS: usize = 20;

/// The structures, from the far row to the near one: the columns of each row's cards. A card lies
/// under the two of the next row that are half a card to its left and right. Every second row is
/// face down.
const ROWS: [&[&[u8]]; 3] = [
    &[&[5, 7], &[4, 6, 8], &[3, 5, 7, 9], &[2, 4, 6, 8, 10], &[1, 3, 5, 7, 9, 11]],
    &[&[1, 3, 5, 7, 9, 11], &[2, 4, 6, 8, 10], &[3, 5, 7, 9], &[4, 6, 8], &[5, 7]],
    &[&[5, 7], &[4, 6, 8], &[3, 5, 7, 9], &[4, 8], &[3, 5, 7, 9], &[4, 6, 8], &[5, 7]],
];

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub row: [u8; SLOTS],
    pub col: [u8; SLOTS],
    /// The slots that lie on top of each one, as bits.
    pub covers: [u32; SLOTS],
    /// The slots that each one lies on.
    pub under: [u32; SLOTS],
    /// Dealt face up.
    pub up: u32,
}

pub static LAYOUTS: [Layout; 3] = {
    let mut out = [Layout { row: [0; SLOTS], col: [0; SLOTS], covers: [0; SLOTS], under: [0; SLOTS], up: 0 }; 3];
    let mut a = 0;
    while a < 3 {
        let (mut i, mut r) = (0, 0);
        while r < ROWS[a].len() {
            let mut c = 0;
            while c < ROWS[a][r].len() {
                out[a].row[i] = r as u8;
                out[a].col[i] = ROWS[a][r][c];
                if r % 2 == 0 {
                    out[a].up |= 1 << i;
                }
                i += 1;
                c += 1;
            }
            r += 1;
        }
        let mut i = 0;
        while i < SLOTS {
            let mut j = 0;
            while j < SLOTS {
                if out[a].row[j] == out[a].row[i] + 1 && (out[a].col[j] + 1 == out[a].col[i] || out[a].col[j] == out[a].col[i] + 1) {
                    out[a].covers[i] |= 1 << j;
                    out[a].under[j] |= 1 << i;
                }
                j += 1;
            }
            i += 1;
        }
        a += 1;
    }
    out
};

/// Points for the Conflict pawn being this many spaces from the middle.
pub const MILITARY: [i32; 10] = [0, 2, 2, 5, 5, 5, 10, 10, 10, 0];
/// Spaces from the middle to a capital.
pub const CAPITAL: i8 = 9;
/// The Military tokens on each side: the first space where each is taken, and the coins lost.
pub const LOOT: [(i8, u8); 2] = [(3, 2), (6, 5)];
/// Different scientific symbols that win.
pub const SUPREMACY: usize = 6;
/// Wonders that can be built in a game.
pub const MOST_WONDERS: usize = 7;
