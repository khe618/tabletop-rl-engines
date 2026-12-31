//! What is in the box of Five Tribes (the base game, with Fakirs): the 30 tiles, the 90 meeples, the 54 Resource
//! cards, the 22 Djinns and the Turn Order track.

pub const W: usize = 6;
pub const H: usize = 5;
pub const TILES: usize = W * H;

pub const COLOURS: usize = 5;
pub const VIZIER: usize = 0;
pub const ELDER: usize = 1;
pub const MERCHANT: usize = 2;
pub const BUILDER: usize = 3;
pub const ASSASSIN: usize = 4;
pub const TRIBES: [&str; COLOURS] = ["Vizier", "Elder", "Merchant", "Builder", "Assassin"];
/// Meeples of each tribe.
pub const MEEPLES: [u8; COLOURS] = [16, 20, 18, 18, 18];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Oasis,
    Village,
    SmallMarket,
    LargeMarket,
    SacredPlace,
}

pub const KINDS: [Kind; 5] = [Kind::Oasis, Kind::Village, Kind::SmallMarket, Kind::LargeMarket, Kind::SacredPlace];
pub const KIND_NAMES: [&str; 5] = ["Oasis", "Village", "Small Market", "Large Market", "Sacred Place"];

impl Kind {
    /// Villages and Sacred Places have their points on blue, the others on red.
    pub fn is_blue(self) -> bool {
        matches!(self, Kind::Village | Kind::SacredPlace)
    }
}

/// (kind, points, how many)
pub const TILE_SET: [(Kind, u8, usize); 8] = [
    (Kind::Oasis, 8, 6),
    (Kind::Village, 5, 5),
    (Kind::SmallMarket, 6, 8),
    (Kind::LargeMarket, 4, 4),
    (Kind::SacredPlace, 6, 4),
    (Kind::SacredPlace, 10, 1),
    (Kind::SacredPlace, 12, 1),
    (Kind::SacredPlace, 15, 1),
];

/// Kinds of Resource cards: nine kinds of Merchandise, then Fakirs.
pub const CARDS: usize = 10;
pub const GOODS: usize = 9;
pub const FAKIR: usize = 9;
pub const CARD_NAMES: [&str; CARDS] = ["Ivory", "Jewels", "Gold", "Papyrus", "Silk", "Spice", "Fish", "Wheat", "Pottery", "Fakir"];
pub const CARD_COUNTS: [u8; CARDS] = [2, 2, 2, 4, 4, 4, 6, 6, 6, 18];
/// What a suit of so many different kinds is worth.
pub const SUIT: [u16; GOODS + 1] = [0, 1, 3, 7, 13, 21, 30, 40, 50, 60];

/// The price of each spot of the Turn Order track; the highest plays first.
pub const SPOTS: [u16; 9] = [0, 0, 0, 1, 3, 5, 8, 12, 18];
pub const ZEROS: usize = 3;

pub const PALMS: u8 = 12;
pub const PALACES: u8 = 10;
pub const START_GOLD: u16 = 50;

pub const DJINNS: usize = 22;
pub const AL_AMIN: usize = 0;
pub const ANUN_NAK: usize = 1;
pub const BAAL: usize = 2;
pub const BOAZ: usize = 3;
pub const BOURAQ: usize = 4;
pub const ECHIDNA: usize = 5;
pub const ENKI: usize = 6;
pub const HAGIS: usize = 7;
pub const HAURVATAT: usize = 8;
pub const IBLIS: usize = 9;
pub const JAFAAR: usize = 10;
pub const KANDICHA: usize = 11;
pub const KUMARBI: usize = 12;
pub const LAMIA: usize = 13;
pub const LETA: usize = 14;
pub const MARID: usize = 15;
pub const MONKIR: usize = 16;
pub const NEKIR: usize = 17;
pub const SHAMHAT: usize = 18;
pub const SIBITTIS: usize = 19;
pub const SLOAR: usize = 20;
pub const UTUG: usize = 21;

/// What a Djinn's power costs each time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    /// It always works.
    Free,
    /// 1 Elder or 1 Fakir.
    One,
    /// 1 Elder and (1 Elder or 1 Fakir).
    Two,
    /// 1 Fakir.
    Fakir,
    /// 1 Fakir or more (Kumarbi).
    Fakirs,
}

pub const COST_NAMES: [&str; 5] = ["free", "one", "two", "fakir", "fakirs"];

/// Name, Victory Points, cost.
pub const DJINN: [(&str, u8, Cost); DJINNS] = [
    ("Al-Amin", 5, Cost::Free),
    ("Anun-Nak", 8, Cost::One),
    ("Ba'al", 6, Cost::Free),
    ("Boaz", 6, Cost::Free),
    ("Bouraq", 6, Cost::One),
    ("Echidna", 4, Cost::Two),
    ("Enki", 8, Cost::One),
    ("Hagis", 10, Cost::One),
    ("Haurvatat", 8, Cost::Free),
    ("Iblis", 8, Cost::One),
    ("Jafaar", 6, Cost::Free),
    ("Kandicha", 6, Cost::Free),
    ("Kumarbi", 6, Cost::Fakirs),
    ("Lamia", 10, Cost::One),
    ("Leta", 4, Cost::Two),
    ("Marid", 6, Cost::Free),
    ("Monkir", 6, Cost::Free),
    ("Nekir", 6, Cost::Free),
    ("Shamhat", 6, Cost::Free),
    ("Sibittis", 4, Cost::Two),
    ("Sloar", 8, Cost::Fakir),
    ("Utug", 4, Cost::Two),
];

// ---- where tiles lie

/// Up, right, down, left.
pub const STEPS: [(i32, i32); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];
pub const NOWHERE: u8 = 255;

const fn at(r: i32, c: i32) -> u8 {
    if r < 0 || c < 0 || r >= H as i32 || c >= W as i32 { NOWHERE } else { (r * W as i32 + c) as u8 }
}

/// The tile in each direction.
pub const BESIDE: [[u8; 4]; TILES] = {
    let mut out = [[NOWHERE; 4]; TILES];
    let mut t = 0;
    while t < TILES {
        let mut d = 0;
        while d < 4 {
            out[t][d] = at((t / W) as i32 + STEPS[d].0, (t % W) as i32 + STEPS[d].1);
            d += 1;
        }
        t += 1;
    }
    out
};

/// The up to eight tiles around each, as bits.
pub const AROUND: [u32; TILES] = {
    let mut out = [0; TILES];
    let mut t = 0;
    while t < TILES {
        let mut k = 0;
        while k < 9 {
            let x = at((t / W) as i32 + k / 3 - 1, (t % W) as i32 + k % 3 - 1);
            if x != NOWHERE && k != 4 {
                out[t] |= 1 << x;
            }
            k += 1;
        }
        t += 1;
    }
    out
};

pub fn distance(a: usize, b: usize) -> usize {
    (a / W).abs_diff(b / W) + (a % W).abs_diff(b % W)
}

/// Steps are counted up to here; after that only odd and even matter.
const FAR: usize = 24;

/// `REACH[t][d][k]`: where one can be after exactly `k` steps from `t`, never turning straight back, if the
/// first step may not go in direction `d` (4: any may).
static REACH: [[[u32; FAR]; 5]; TILES] = {
    let mut out = [[[0; FAR]; 5]; TILES];
    let mut k = 0;
    while k < FAR {
        let mut t = 0;
        while t < TILES {
            let mut ban = 0;
            while ban < 5 {
                if k == 0 {
                    out[t][ban][0] = 1 << t;
                } else {
                    let mut d = 0;
                    while d < 4 {
                        let x = BESIDE[t][d];
                        if d != ban && x != NOWHERE {
                            out[t][ban][k] |= out[x as usize][(d + 2) % 4][k - 1];
                        }
                        d += 1;
                    }
                }
                ban += 1;
            }
            t += 1;
        }
        k += 1;
    }
    out
};

pub fn reach(t: usize, ban: usize, k: usize) -> u32 {
    REACH[t][ban][if k < FAR { k } else { FAR - 2 + k % 2 }]
}
