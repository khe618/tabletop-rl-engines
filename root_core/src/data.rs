//! What is printed on Root's cards, faction boards and maps (base game).
//!
//! Cards: names, costs, items and points as on the publisher's pictures of them (Leder Games' card
//! library, github.com/LederCards/cards). Copies, boards and maps: two independent
//! implementations that agree (haunt-roll-fail by way of xalbd/root-game, and Tyler-B-Lee/rootrl);
//! the former says it was compared with a physical copy.

pub const FOX: usize = 0;
pub const RABBIT: usize = 1;
pub const MOUSE: usize = 2;
pub const BIRD: usize = 3;
pub const SUITS: [&str; 4] = ["fox", "rabbit", "mouse", "bird"];

pub const BOOT: usize = 0;
pub const BAG: usize = 1;
pub const CROSSBOW: usize = 2;
pub const HAMMER: usize = 3;
pub const SWORD: usize = 4;
pub const TEA: usize = 5;
pub const COINS: usize = 6;
pub const TORCH: usize = 7;
pub const ITEMS: [&str; 8] = ["boot", "bag", "crossbow", "hammer", "sword", "tea", "coins", "torch"];
/// Law 5.1.5: what can be crafted in one game.
pub const SUPPLY: [u8; 8] = [2, 2, 1, 1, 2, 2, 2, 0];
/// Law 9.3: one under each ruin.
pub const RUIN_ITEMS: [usize; 4] = [BOOT, BAG, HAMMER, SWORD];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Ambush,
    Dominance,
    /// An item from the supply, and points.
    Item(usize, i32),
    /// Removes all enemy pieces in clearings of its suit.
    Favor,
    /// Stays in front of its owner.
    Stays,
}

pub struct Card {
    pub name: &'static str,
    pub suit: usize,
    /// Fox, rabbit, mouse, any.
    pub cost: [u8; 4],
    pub does: Does,
    pub copies: u8,
    pub text: &'static str,
}

const AMBUSH: &str = "When you are attacked in a clearing of this suit, play it to deal two hits at once. An attacker's own matching ambush cancels it.";
const RULE3: &str = "With at least 10 points, play it to win by ruling three clearings of its suit at the start of your Birdsong, and no longer by points.";

const fn card(name: &'static str, suit: usize, cost: [u8; 4], does: Does, copies: u8, text: &'static str) -> Card {
    Card { name, suit, cost, does, copies, text }
}
use Does::*;
const NO: [u8; 4] = [0; 4];
pub const KINDS: usize = 42;
pub const CARDS: [Card; KINDS] = [
    card("Ambush!", BIRD, NO, Ambush, 2, "When you are attacked in any clearing, play it to deal two hits at once. An attacker's own matching ambush cancels it."),
    card("Ambush!", RABBIT, NO, Ambush, 1, AMBUSH),
    card("Ambush!", FOX, NO, Ambush, 1, AMBUSH),
    card("Ambush!", MOUSE, NO, Ambush, 1, AMBUSH),
    card("Anvil", FOX, [1, 0, 0, 0], Item(HAMMER, 2), 1, ""),
    card("Armorers", BIRD, [1, 0, 0, 0], Stays, 2, "In battle, discard it to ignore all rolled hits you take."),
    card("Arms Trader", BIRD, [2, 0, 0, 0], Item(SWORD, 2), 1, ""),
    card("A Visit to Friends", RABBIT, [0, 1, 0, 0], Item(BOOT, 1), 1, ""),
    card("Bake Sale", RABBIT, [0, 2, 0, 0], Item(COINS, 3), 1, ""),
    card("Better Burrow Bank", RABBIT, [0, 2, 0, 0], Stays, 2, "At the start of Birdsong you may draw a card. Then an enemy of your choice draws one."),
    card("Birdy Bindle", BIRD, [0, 0, 1, 0], Item(BAG, 1), 1, ""),
    card("Brutal Tactics", BIRD, [2, 0, 0, 0], Stays, 2, "When you attack, you may deal one more hit. The defender then scores a point."),
    card("Cobbler", RABBIT, [0, 2, 0, 0], Stays, 2, "At the start of Evening you may take a move."),
    card("Codebreakers", MOUSE, [0, 0, 1, 0], Stays, 2, "Once in Daylight you may look at another player's hand."),
    card("Command Warren", RABBIT, [0, 2, 0, 0], Stays, 2, "At the start of Daylight you may start a battle."),
    card("Crossbow", BIRD, [1, 0, 0, 0], Item(CROSSBOW, 1), 1, ""),
    card("Crossbow", MOUSE, [1, 0, 0, 0], Item(CROSSBOW, 1), 1, ""),
    card("Favor of the Foxes", FOX, [3, 0, 0, 0], Favor, 1, "Remove all enemy pieces in fox clearings."),
    card("Favor of the Mice", MOUSE, [0, 0, 3, 0], Favor, 1, "Remove all enemy pieces in mouse clearings."),
    card("Favor of the Rabbits", RABBIT, [0, 3, 0, 0], Favor, 1, "Remove all enemy pieces in rabbit clearings."),
    card("Foxfolk Steel", FOX, [2, 0, 0, 0], Item(SWORD, 2), 1, ""),
    card("Gently Used Knapsack", FOX, [0, 0, 1, 0], Item(BAG, 1), 1, ""),
    card("Investments", MOUSE, [0, 2, 0, 0], Item(COINS, 3), 1, ""),
    card("Mouse-in-a-Sack", MOUSE, [0, 0, 1, 0], Item(BAG, 1), 1, ""),
    card("Protection Racket", FOX, [0, 2, 0, 0], Item(COINS, 3), 1, ""),
    card("Root Tea", RABBIT, [0, 0, 1, 0], Item(TEA, 2), 1, ""),
    card("Root Tea", FOX, [0, 0, 1, 0], Item(TEA, 2), 1, ""),
    card("Root Tea", MOUSE, [0, 0, 1, 0], Item(TEA, 2), 1, ""),
    card("Sappers", BIRD, [0, 0, 1, 0], Stays, 2, "When you are attacked, discard it to deal one more hit."),
    card("Scouting Party", MOUSE, [0, 0, 2, 0], Stays, 2, "When you attack, ambushes don't affect you."),
    card("Smuggler's Trail", RABBIT, [0, 0, 1, 0], Item(BAG, 1), 1, ""),
    card("Stand and Deliver!", FOX, [0, 0, 3, 0], Stays, 2, "Once in Birdsong you may take a random card from an enemy, who then scores a point."),
    card("Sword", MOUSE, [2, 0, 0, 0], Item(SWORD, 2), 1, ""),
    card("Tax Collector", FOX, [1, 1, 1, 0], Stays, 3, "Once in Daylight you may remove one of your warriors from the map to draw a card."),
    card("Travel Gear", FOX, [0, 1, 0, 0], Item(BOOT, 1), 1, ""),
    card("Travel Gear", MOUSE, [0, 1, 0, 0], Item(BOOT, 1), 1, ""),
    card("Woodland Runners", BIRD, [0, 1, 0, 0], Item(BOOT, 1), 1, ""),
    card("Royal Claim", BIRD, [0, 0, 0, 4], Stays, 1, "In Birdsong, discard it to score a point for every clearing you rule."),
    card("Dominance", MOUSE, NO, Dominance, 1, RULE3),
    card("Dominance", RABBIT, NO, Dominance, 1, RULE3),
    card("Dominance", FOX, NO, Dominance, 1, RULE3),
    card("Dominance", BIRD, NO, Dominance, 1, "With at least 10 points, play it to win by ruling two opposite corners at the start of your Birdsong, and no longer by points."),
];
pub const ARMORERS: usize = 5;
pub const BANK: usize = 9;
pub const BRUTAL: usize = 11;
pub const COBBLER: usize = 12;
pub const CODEBREAKERS: usize = 13;
pub const WARREN: usize = 14;
pub const SAPPERS: usize = 28;
pub const SCOUTING: usize = 29;
pub const DELIVER: usize = 31;
pub const TAX: usize = 33;
pub const CLAIM: usize = 37;

pub const DECK: usize = 54;
const fn kinds() -> [u8; DECK] {
    let (mut out, mut k, mut at) = ([0; DECK], 0, 0);
    while k < KINDS {
        let mut i = 0;
        while i < CARDS[k].copies {
            out[at] = k as u8;
            at += 1;
            i += 1;
        }
        k += 1;
    }
    assert!(at == DECK);
    out
}
/// Which kind each of the 54 cards is.
pub const KIND: [u8; DECK] = kinds();

/// Suit, name, the two items.
pub const QUESTS: [(usize, &str, [usize; 2]); 15] = [
    (FOX, "Fundraising", [TEA, COINS]),
    (FOX, "Errand", [TEA, BOOT]),
    (FOX, "Logistics Help", [BOOT, BAG]),
    (FOX, "Repair a Shed", [TORCH, HAMMER]),
    (FOX, "Give a Speech", [TORCH, TEA]),
    (RABBIT, "Guard Duty", [TORCH, SWORD]),
    (RABBIT, "Errand", [TEA, BOOT]),
    (RABBIT, "Give a Speech", [TORCH, TEA]),
    (RABBIT, "Fend off a Bear", [TORCH, CROSSBOW]),
    (RABBIT, "Expel Bandits", [SWORD, SWORD]),
    (MOUSE, "Expel Bandits", [SWORD, SWORD]),
    (MOUSE, "Guard Duty", [TORCH, SWORD]),
    (MOUSE, "Fend off a Bear", [TORCH, CROSSBOW]),
    (MOUSE, "Escort", [BOOT, BOOT]),
    (MOUSE, "Logistics Help", [BOOT, BAG]),
];

pub const FACTIONS: [&str; 4] = ["Marquise de Cat", "Eyrie Dynasties", "Woodland Alliance", "Vagabond"];
pub const WARRIORS: [u8; 4] = [25, 20, 10, 0];
pub const WOOD: u8 = 8;
/// Marquise: sawmill, workshop, recruiter, by how many are built already.
pub const BUILD_COST: [u8; 6] = [0, 1, 2, 3, 3, 4];
pub const BUILD_POINTS: [[i32; 6]; 3] = [[0, 1, 2, 3, 4, 5], [0, 2, 2, 3, 4, 5], [0, 1, 2, 3, 3, 4]];
/// Eyrie: points each Evening by roosts on the map.
pub const ROOST_POINTS: [i32; 8] = [0, 0, 1, 2, 3, 4, 4, 5];
/// Alliance: by how many tokens are on the map already.
pub const SYMPATHY_COST: [u8; 10] = [1, 1, 1, 2, 2, 2, 3, 3, 3, 3];
pub const SYMPATHY_POINTS: [i32; 10] = [0, 1, 1, 1, 2, 2, 3, 4, 4, 4];

pub const BUILDER: usize = 0;
pub const CHARISMATIC: usize = 1;
pub const COMMANDER: usize = 2;
pub const DESPOT: usize = 3;
/// Name, the two columns of the Loyal Viziers, what it does.
pub const LEADERS: [(&str, [usize; 2], &str); 4] = [
    ("Builder", [0, 1], "Crafted items score their full points."),
    ("Charismatic", [0, 2], "Each recruit places two warriors."),
    ("Commander", [1, 2], "Deals one more hit when attacking."),
    ("Despot", [1, 3], "Scores one more point for removing buildings or tokens in a battle."),
];
pub const COLUMNS: [&str; 4] = ["Recruit", "Move", "Battle", "Build"];

pub const THIEF: usize = 0;
pub const TINKER: usize = 1;
pub const RANGER: usize = 2;
pub const CHARACTERS: [(&str, [usize; 4], &str, &str); 3] = [
    ("Thief", [BOOT, TORCH, TEA, SWORD], "Steal", "Take a random card from a player in your clearing."),
    ("Tinker", [BOOT, TORCH, BAG, HAMMER], "Day Labor", "Take a card that matches your clearing from the discard pile."),
    ("Ranger", [BOOT, TORCH, CROSSBOW, SWORD], "Hideout", "Repair three items, then end Daylight."),
];
/// Vagabond's relationships: aids needed in one turn to reach the next space, and its points.
pub const RELATION_STEPS: [(u8, i32); 3] = [(1, 1), (2, 2), (3, 2)];

pub const CLEARINGS: usize = 12;
pub const FORESTS: usize = 8;
pub struct Map {
    pub name: &'static str,
    /// Suits are dealt at random (from four of each).
    pub deals_suits: bool,
    pub suits: [u8; CLEARINGS],
    /// Building slots, one of which starts with a ruin in ``ruins``.
    pub slots: [u8; CLEARINGS],
    pub ruins: [bool; CLEARINGS],
    pub paths: &'static [(usize, usize)],
    /// Rivers that divide forests, as a path does.
    pub dividing: &'static [(usize, usize)],
    pub rivers: &'static [(usize, usize)],
    pub forests: &'static [&'static [usize]],
    /// Each corner and the one opposite.
    pub corners: [(usize, usize); 4],
}
const T: bool = true;
const F: bool = false;
/// The numbering is ours: clearings from left to right and from top to bottom.
pub static MAPS: [Map; 2] = [
    Map {
        name: "Autumn",
        deals_suits: false,
        suits: [0, 1, 2, 1, 2, 0, 2, 0, 1, 0, 2, 1],
        slots: [1, 2, 2, 2, 2, 2, 3, 2, 1, 2, 2, 1],
        ruins: [F, F, F, T, F, T, T, T, F, F, F, F],
        paths: &[(0, 1), (0, 3), (0, 4), (1, 2), (2, 3), (2, 7), (3, 5), (4, 5), (4, 8), (5, 6), (5, 8), (5, 10), (6, 7), (6, 11), (7, 11), (8, 9), (9, 10), (10, 11)],
        dividing: &[],
        rivers: &[(1, 3), (3, 6), (6, 10), (10, 8)],
        forests: &[&[0, 1, 2, 3], &[0, 3, 4, 5], &[2, 3, 5, 6, 7], &[4, 5, 8], &[5, 6, 10, 11], &[6, 7, 11], &[5, 8, 9, 10]],
        corners: [(0, 11), (2, 8), (8, 2), (11, 0)],
    },
    Map {
        name: "Winter",
        deals_suits: true,
        suits: [0, 1, 2, 0, 2, 0, 1, 2, 1, 2, 0, 1],
        slots: [1, 2, 2, 1, 1, 3, 3, 1, 2, 2, 2, 2],
        ruins: [F, F, F, F, F, T, T, F, F, T, T, F],
        paths: &[(0, 1), (0, 4), (0, 5), (1, 2), (2, 3), (3, 6), (3, 7), (4, 8), (5, 8), (5, 9), (6, 10), (6, 11), (7, 11), (8, 9), (9, 10), (10, 11)],
        dividing: &[(4, 5), (5, 6), (6, 7)],
        rivers: &[(4, 5), (5, 6), (6, 7)],
        forests: &[&[0, 1, 2, 3, 6, 5], &[0, 5, 4], &[3, 7, 6], &[4, 5, 8], &[5, 6, 10, 9], &[6, 7, 11], &[5, 9, 8], &[6, 11, 10]],
        corners: [(0, 11), (3, 8), (8, 3), (11, 0)],
    },
];

/// What follows from a map: neighbours as bit sets.
pub struct Near {
    pub adj: [u16; CLEARINGS],
    /// Of each clearing: the forests that touch it.
    pub woods: [u8; CLEARINGS],
    /// Of each forest: the clearings and forests next to it.
    pub around: [u16; FORESTS],
    pub beside: [u8; FORESTS],
}
const fn near(m: &Map) -> Near {
    let mut n = Near { adj: [0; CLEARINGS], woods: [0; CLEARINGS], around: [0; FORESTS], beside: [0; FORESTS] };
    let mut i = 0;
    while i < m.paths.len() {
        let (a, b) = m.paths[i];
        n.adj[a] |= 1 << b;
        n.adj[b] |= 1 << a;
        i += 1;
    }
    let mut f = 0;
    while f < m.forests.len() {
        let mut j = 0;
        while j < m.forests[f].len() {
            n.around[f] |= 1 << m.forests[f][j];
            n.woods[m.forests[f][j]] |= 1 << f;
            j += 1;
        }
        f += 1;
    }
    let mut k = 0;
    while k < m.paths.len() + m.dividing.len() {
        let (a, b) = if k < m.paths.len() { m.paths[k] } else { m.dividing[k - m.paths.len()] };
        let both = 1u16 << a | 1 << b;
        let mut x = 0;
        while x < m.forests.len() {
            let mut y = 0;
            while y < m.forests.len() {
                if x != y && n.around[x] & both == both && n.around[y] & both == both {
                    n.beside[x] |= 1 << y;
                }
                y += 1;
            }
            x += 1;
        }
        k += 1;
    }
    n
}
pub static NEAR: [Near; 2] = [near(&MAPS[0]), near(&MAPS[1])];

pub fn bits(mut x: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if x == 0 {
            return None;
        }
        let i = x.trailing_zeros() as usize;
        x &= x - 1;
        Some(i)
    })
}
