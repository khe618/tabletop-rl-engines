use crate::data::*;
use crate::rng::Rng;
use crate::state::*;

fn id(name: &str) -> u8 {
    CARDS.iter().position(|c| c.name == name).unwrap_or_else(|| panic!("no {name}")) as u8
}

fn wonder(name: &str) -> u8 {
    WONDERS.iter().position(|w| w.name == name).unwrap() as u8
}

/// Age I with these cards in the front row, seat 0 to play.
fn front(cards: &[&str]) -> State {
    let mut s = drafted(1);
    for (i, name) in cards.iter().enumerate() {
        let (c, to) = (id(name), 14 + i);
        if let Some(j) = s.slots.iter().position(|&x| x == c) {
            s.slots.swap(j, to);
        } else {
            s.slots[to] = c;
        }
    }
    s.seen = bits(s.up.into()).fold(0, |m, i| m | 1 << s.slots[i as usize]);
    s
}

fn drafted(seed: u64) -> State {
    let mut s = State::new(seed);
    while s.phase == Phase::Draft {
        s.step(s.legal()[0], &mut |_| ());
    }
    s
}

/// Give a card without its effects on coins and shields.
fn give(s: &mut State, p: usize, names: &[&str]) {
    for n in names {
        let turn = s.turn;
        s.turn = p as u8;
        let (coins, pawn, loot) = ([s.cities[0].coins, s.cities[1].coins], s.pawn, s.loot);
        let mut other = *s;
        other.phase = Phase::Mausoleum;
        other.discard = 1 << id(n);
        other.board = 0;
        other.left = 0b11 << 14; // so that the age goes on
        other.up = other.left;
        other.step(CARD + id(n) as usize, &mut |_| ());
        s.cities = other.cities;
        (s.cities[0].coins, s.cities[1].coins, s.pawn, s.loot, s.turn) = (coins[0], coins[1], pawn, loot, turn);
    }
}

fn play(s: &mut State, a: usize) -> Vec<Event> {
    assert!(s.is_legal(a), "{a} in {:?}", s.phase);
    let mut log = Vec::new();
    s.step(a, &mut |e| log.push(e));
    log
}

#[test]
fn the_box() {
    let n = |k: Kind| CARDS.iter().filter(|c| c.kind == k).count();
    let all = [Kind::Brown, Kind::Grey, Kind::Blue, Kind::Green, Kind::Yellow, Kind::Red, Kind::Purple].map(n);
    assert_eq!(all, [9, 4, 14, 12, 13, 14, 7]);
    for (i, c) in CARDS.iter().enumerate() {
        assert!((AGE_AT[c.age as usize - 1]..AGE_AT[c.age as usize]).contains(&i), "{}", c.name);
    }
    assert_eq!(FREE_AFTER.iter().filter(|&&x| x != NONE).count(), 17);
    assert_eq!(WONDERS.iter().filter(|w| w.again).count(), 5);
    // each symbol twice, but the one that only the Law token has
    (0..6).for_each(|x| assert_eq!(CARDS.iter().filter(|c| c.symbol == Some(x)).count(), 2));
}

#[test]
fn structures() {
    let open = |a: usize| (0..SLOTS).filter(|&i| LAYOUTS[a].covers[i] == 0).count();
    assert_eq!([open(0), open(1), open(2)], [6, 2, 2]);
    let down = |a: usize| SLOTS as u32 - LAYOUTS[a].up.count_ones();
    assert_eq!([down(0), down(1), down(2)], [8, 8, 8]);
    // Age III: the two cards in the middle each hold two of the row above, and lie under two
    for i in [9, 10] {
        assert_eq!((LAYOUTS[2].covers[i].count_ones(), LAYOUTS[2].under[i].count_ones()), (2, 2));
    }
}

#[test]
fn draft() {
    let mut s = State::new(3);
    let mut order = Vec::new();
    while s.phase == Phase::Draft {
        order.push(s.turn);
        assert_eq!(s.legal().len(), 4 - s.drafted as usize % 4);
        let a = s.legal()[0];
        play(&mut s, a);
    }
    assert_eq!(order, [0, 1, 1, 0, 1, 0, 0, 1]);
    assert_eq!((s.turn, s.age, s.cities[0].coins), (0, 1, 7));
}

#[test]
fn trading() {
    let mut s = drafted(1);
    // nothing of their own: 2 a piece, and 1 more for each that the other makes
    assert_eq!(s.card_cost(0, id("Baths")).total, 2);
    give(&mut s, 1, &["Shelf Quarry"]);
    assert_eq!(s.card_cost(0, id("Baths")).total, 4);
    assert_eq!(s.card_cost(0, id("Aqueduct")).total, 12);
    // yellow cards don't raise the other's price, but set one's own
    give(&mut s, 0, &["Stone Reserve"]);
    assert_eq!(s.card_cost(0, id("Aqueduct")).total, 3);
    // Palace: C S W G G. Clay and wood cost 2, stone 1, glass 2 each
    assert_eq!(s.card_cost(0, id("Palace")), Cost { total: 9, trade: 9, free: false });
    give(&mut s, 1, &["Clay Pool"]);
    assert_eq!(s.card_cost(0, id("Palace")).total, 10);
    give(&mut s, 0, &["Caravansery"]); // saves the clay, the dearest
    assert_eq!(s.card_cost(0, id("Palace")).total, 7);
    give(&mut s, 0, &["Forum"]);
    assert_eq!(s.card_cost(0, id("Palace")).total, 5);
    s.cities[0].tokens |= 1 << MASONRY;
    assert_eq!(s.card_cost(0, id("Palace")).total, 1);
    assert_eq!(s.card_cost(0, id("Circus")).total, 5); // red: Masonry is no help. One clay is saved, the other costs 3, the stones 1 each
}

#[test]
fn chains() {
    let mut s = drafted(1);
    give(&mut s, 0, &["Stable"]);
    assert!(s.card_cost(0, id("Horse Breeders")).free);
    assert!(!s.card_cost(1, id("Horse Breeders")).free);
}

#[test]
fn discarding() {
    let mut s = front(&["Tavern", "Theater"]);
    give(&mut s, 0, &["Clay Reserve", "Wood Reserve"]);
    let log = play(&mut s, DISCARD + 15);
    assert_eq!(s.cities[0].coins, 11);
    assert_eq!(s.discard, 1 << id("Theater"));
    assert_eq!(log[0], Event::Discard { seat: 0, card: id("Theater"), slot: 15, coins: 4 });
    assert_eq!(s.turn, 1);
}

#[test]
fn turning_up() {
    let mut s = front(&["Theater", "Altar", "Tavern"]);
    assert!(s.is_chance(BUILD + 14) == false && s.up >> 9 & 1 == 0);
    play(&mut s, BUILD + 14);
    assert!(s.is_chance(BUILD + 15));
    let log = play(&mut s, BUILD + 15);
    assert!(matches!(log.last(), Some(Event::Reveal { slot: 9, .. })));
    assert!(s.is_open(9));
}

#[test]
fn war() {
    let mut s = front(&["Guard Tower", "Palisade"]);
    s.pawn = 2;
    s.cities[1].coins = 1;
    play(&mut s, BUILD + 14);
    assert_eq!((s.pawn, s.cities[1].coins, s.loot), (3, 0, [[true, true], [false, true]]));
    assert_eq!((s.points(0).military, s.points(1).military), (5, 0));
    (s.pawn, s.cities[1].coins) = (-8, 2);
    let log = play(&mut s, BUILD + 15);
    assert!(s.is_over() && s.winner == 1 && s.how == How::Military);
    assert_eq!(log.last(), Some(&Event::End { winner: 1, how: How::Military }));
    // Strategy is for red cards only
    let mut s = front(&["Guard Tower"]);
    s.cities[0].tokens |= 1 << STRATEGY;
    play(&mut s, BUILD + 14);
    assert_eq!(s.pawn, 2);
}

#[test]
fn science() {
    let mut s = front(&["Workshop"]);
    s.cities[0].coins = 20;
    give(&mut s, 0, &["Laboratory"]);
    s.board = 1 << LAW | 1 << AGRICULTURE;
    let log = play(&mut s, BUILD + 14);
    assert_eq!((s.phase, s.turn), (Phase::Token, 0));
    assert_eq!(log.last(), Some(&Event::Pair { seat: 0 }));
    let coins = s.cities[0].coins;
    play(&mut s, TOKEN + AGRICULTURE);
    assert_eq!((s.cities[0].coins, s.turn, s.points(0).progress), (coins + 6, 1, 4));
    // the sixth symbol wins, also from the Law token
    let mut s = front(&["Workshop"]);
    s.cities[0].coins = 20;
    give(&mut s, 0, &["Laboratory", "School", "Library", "Dispensary", "Academy"]);
    s.board = 1 << LAW;
    play(&mut s, BUILD + 14);
    play(&mut s, TOKEN + LAW);
    assert!(s.is_over() && s.how == How::Scientific && s.winner == 0);
}

fn with_wonder(name: &str, cards: &[&str]) -> State {
    let mut s = front(cards);
    for c in &mut s.cities {
        c.coins = 40;
        if let Some(k) = c.wonders.iter().position(|&w| w == wonder(name)) {
            c.wonders[k] = c.wonders[0];
        }
    }
    s.cities[0].wonders[0] = wonder(name);
    s
}

#[test]
fn wonders() {
    let mut s = with_wonder("The Appian Way", &["Theater"]);
    let cost = s.wonder_cost(0, wonder("The Appian Way")).total;
    assert_eq!(cost, 10);
    play(&mut s, WONDER + 4 * 14);
    assert_eq!((s.cities[0].coins, s.cities[1].coins, s.turn), (33, 37, 0));
    assert_eq!((s.points(0).wonders, s.discard), (3, 0));

    let mut s = with_wonder("The Statue of Zeus", &["Theater"]);
    s.cities[0].tokens |= 1 << STRATEGY; // not for Wonders
    give(&mut s, 1, &["Quarry", "Press"]);
    play(&mut s, WONDER + 4 * 14);
    assert_eq!((s.phase, s.pawn), (Phase::DestroyBrown, 1));
    assert_eq!(s.legal(), [CARD + id("Quarry") as usize]);
    play(&mut s, CARD + id("Quarry") as usize);
    assert_eq!((s.cities[1].makes[STONE], s.discard, s.turn), (0, 1 << id("Quarry"), 1));

    // nothing to destroy: the turn just ends
    let mut s = with_wonder("Circus Maximus", &["Theater"]);
    play(&mut s, WONDER + 4 * 14);
    assert_eq!((s.phase, s.turn), (Phase::Turn, 1));

    let mut s = with_wonder("The Mausoleum", &["Theater"]);
    s.discard = 1 << id("Pretorium") | 1 << id("Altar");
    let coins = s.cities[0].coins - s.wonder_cost(0, wonder("The Mausoleum")).total;
    play(&mut s, WONDER + 4 * 14);
    play(&mut s, CARD + id("Pretorium") as usize);
    assert_eq!((s.pawn, s.cities[0].coins, s.discard), (3, coins, 1 << id("Altar")));

    let mut s = with_wonder("The Great Library", &["Theater"]);
    let (board, away) = (s.board, s.away);
    s.cities[0].tokens |= 1 << THEOLOGY;
    play(&mut s, WONDER + 4 * 14);
    assert_eq!((s.phase, s.legal().len(), s.drawn & !away), (Phase::Library, 3, 0));
    let a = s.legal()[1];
    play(&mut s, a);
    assert_eq!((s.board, s.away.count_ones(), s.turn), (board, 4, 0)); // Theology: play again
}

#[test]
fn seven_wonders() {
    let mut s = with_wonder("The Sphinx", &["Theater"]);
    for q in 0..2 {
        for k in 1..4 {
            s.cities[q].built[k] = 0;
        }
    }
    let log = play(&mut s, WONDER + 4 * 14);
    assert!(log.iter().any(|e| matches!(e, Event::Gone { seat: 1, .. })));
    assert_eq!((s.cities[1].wonders[0], s.wonders_built()), (NONE, 7));
    assert!(s.legal().iter().all(|&a| a < WONDER));
}

#[test]
fn economy_and_urbanism() {
    let mut s = front(&["Baths", "Theater"]);
    s.cities[1].tokens |= 1 << ECONOMY;
    play(&mut s, BUILD + 14);
    assert_eq!((s.cities[0].coins, s.cities[1].coins), (5, 9));
    let mut s = front(&["Theater"]);
    s.slots[14] = id("Statue");
    s.cities[0].tokens |= 1 << URBANISM;
    give(&mut s, 0, &["Theater"]);
    play(&mut s, BUILD + 14);
    assert_eq!(s.cities[0].coins, 11);
}

#[test]
fn next_age() {
    for (pawn, turn) in [(0, 0), (2, 1), (-3, 0)] {
        let mut s = front(&["Theater"]);
        (s.left, s.up, s.pawn) = (1 << 14, 1 << 14, pawn);
        play(&mut s, DISCARD + 14);
        assert_eq!((s.phase, s.age, s.turn), (Phase::Starter, 2, turn));
        assert_eq!(s.left.count_ones(), 20);
        play(&mut s, START + 1);
        assert_eq!((s.phase, s.turn), (Phase::Turn, 1 - turn));
    }
    // a second turn is lost with the end of the age
    let mut s = with_wonder("The Sphinx", &["Theater"]);
    (s.left, s.up, s.pawn) = (1 << 14, 1 << 14, 1);
    play(&mut s, WONDER + 4 * 14);
    assert_eq!((s.phase, s.turn), (Phase::Starter, 1));
}

#[test]
fn points() {
    let mut s = drafted(2);
    give(&mut s, 0, &["Merchants Guild", "Palace", "Academy", "Lighthouse"]);
    give(&mut s, 1, &["Tavern", "Brewery", "Arena", "Moneylenders Guild"]);
    (s.cities[0].coins, s.cities[1].coins) = (11, 25);
    s.cities[0].tokens = 1 << MATHEMATICS | 1 << PHILOSOPHY;
    let p = s.points(0);
    assert_eq!(p, Points { blue: 7, green: 3, yellow: 3, guilds: 3, wonders: 0, progress: 13, coins: 3, military: 0 });
    assert_eq!(s.points(1).guilds, 8);
    assert_eq!(s.income(0, id("Magistrates Guild")), 1);
    assert_eq!(s.income(1, id("Armory")), 0);
    assert_eq!(s.income(0, id("Merchants Guild")), 3);
}

#[test]
fn ties() {
    // even points: those of blue cards decide; even there too: shared
    let end = |blue: bool| {
        let mut s = drafted(1);
        s.age = 3;
        (s.left, s.up) = (1 << 18, 1 << 18);
        s.slots[18] = id("Obelisk");
        (s.cities[0].coins, s.cities[1].coins) = (0, 0);
        give(&mut s, 0, &["Theater"]);
        give(&mut s, 1, if blue { &["Port"] } else { &["Altar"] });
        play(&mut s, DISCARD + 18);
        s
    };
    assert_eq!(end(true).winner, 0);
    assert_eq!((end(false).winner, end(false).result(0)), (NONE, 0.0));
}

/// Random games, checking at every step what must always hold.
#[test]
fn random_games() {
    let mut ends = [0; 3];
    for seed in 0..3000u64 {
        let mut rng = Rng(seed ^ 99);
        let mut s = State::new(seed);
        while !s.is_over() {
            let legal = s.legal();
            assert!(!legal.is_empty());
            if seed < 200 {
                let back = State::from_bytes(&s.to_bytes()).unwrap();
                assert!(back.legal() == legal && back.cities == s.cities);
                // what nobody has seen makes no difference
                let mut other = s;
                other.redeal(&mut rng);
                assert!(other.seen == s.seen && other.guild_backs() == s.guild_backs());
            }
            let a = legal[rng.below(legal.len())];
            // a move without chance leads to the same place whatever is hidden
            let (mut t, mut u) = (s, s);
            u.redeal(&mut rng);
            t.step(a, &mut |_| ());
            u.step(a, &mut |_| ());
            if !s.is_chance(a) {
                assert_eq!(t.outcome(), u.outcome());
                assert_eq!(t.seen, u.seen);
            }
            s = t;
            // every card is in one place
            let built = s.cities.iter().flat_map(|c| c.built).filter(|&c| c != NONE).fold(0u128, |m, c| m | 1 << c);
            let lying = bits(s.left.into()).fold(0u128, |m, i| m | 1 << s.slots[i as usize]);
            let places = [s.cities[0].cards, s.cities[1].cards, built, lying, s.discard];
            assert_eq!(places.iter().map(|p| p.count_ones()).sum::<u32>(), places.iter().fold(0, |a, b| a | b).count_ones());
            assert!(s.wonders_built() <= MOST_WONDERS);
        }
        ends[s.how as usize] += 1;
    }
    assert!(ends.iter().all(|&n| n > 0), "{ends:?}");
}
