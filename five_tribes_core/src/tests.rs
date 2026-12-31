use crate::bots::{self, Bot};
use crate::data::*;
use crate::rng::Rng;
use crate::state::*;

/// A game with an empty board and nothing in the row, where seat 0 is about to move.
fn blank(n: usize) -> State {
    let mut s = State::new(n, 5);
    while s.phase == Phase::Bid {
        s.step(s.legal()[0], &mut quiet);
    }
    for t in s.tiles.iter_mut() {
        (0..COLOURS).for_each(|c| s.bag[c] += std::mem::take(&mut t.meeples[c]));
        (t.kind, t.points) = (Kind::SmallMarket, 6);
    }
    s
}

fn put(s: &mut State, t: usize, meeples: [u8; COLOURS]) {
    s.tiles[t].meeples = meeples;
    (0..COLOURS).for_each(|c| s.bag[c] -= meeples[c]);
}

fn give(s: &mut State, p: usize, d: usize) {
    s.seats[p].djinns |= 1 << d;
    s.djinn_pile &= !(1 << d);
    s.djinns.iter_mut().filter(|x| **x as usize == d).for_each(|x| *x = NONE);
}

fn fakirs(s: &mut State, p: usize, n: u8) {
    s.seats[p].cards[FAKIR] += n;
}

fn goal(a: usize, b: usize, c: usize) -> usize {
    GOAL + (a * TILES + b) * COLOURS + c
}

/// Seat to act moves `n` meeples of `c` and one of them collects those on tile 1 (`more` there before).
fn collect(s: &mut State, c: usize, more: u8) {
    let mut m = [0; COLOURS];
    m[c] = 1;
    put(s, 0, m);
    m[c] = more;
    put(s, 1, m);
    s.step(goal(0, 1, c), &mut quiet);
}

fn check(s: &State) {
    for c in 0..COLOURS {
        let out: u8 = s.tiles.iter().map(|t| t.meeples[c]).sum();
        let kept: u8 = s.seats[..s.n].iter().map(|p| if c == VIZIER { p.viziers } else if c == ELDER { p.elders } else { 0 }).sum();
        assert_eq!(out + kept + s.bag[c] + s.hand[c], MEEPLES[c]);
    }
    for c in 0..CARDS {
        let up = s.row[..s.row_n as usize].iter().filter(|&&x| x as usize == c).count() as u8;
        let held: u8 = s.seats[..s.n].iter().map(|p| p.cards[c]).sum();
        assert_eq!(up + held + s.pile[c] + s.discard[c], CARD_COUNTS[c]);
        assert!(s.seats.iter().all(|p| p.secret[c] <= p.cards[c]));
    }
    let mut all = s.djinn_pile | s.djinn_discard;
    let mut n = all.count_ones();
    for d in s.djinns.iter().chain(&s.offer).filter(|&&d| d != NONE) {
        all |= 1 << d;
        n += 1;
    }
    for p in &s.seats[..s.n] {
        all |= p.djinns;
        n += p.djinns.count_ones();
    }
    assert_eq!((all, n), ((1 << DJINNS) - 1, DJINNS as u32));
    for p in 0..s.n {
        let out = s.tiles.iter().filter(|t| t.camel as usize == p).count() as u8;
        assert_eq!(out + s.seats[p].camels, if s.n == 2 { 11 } else { 8 });
    }
}

#[test]
fn the_box() {
    assert_eq!(TILE_SET.iter().map(|t| t.2).sum::<usize>(), 30);
    assert_eq!(TILE_SET.iter().filter(|t| t.0.is_blue()).map(|t| t.2).sum::<usize>(), 12);
    assert_eq!(MEEPLES.iter().sum::<u8>(), 90);
    assert_eq!(CARD_COUNTS.iter().sum::<u8>(), 54);
    assert_eq!(DJINN.iter().map(|d| u32::from(d.1)).sum::<u32>(), 4 * 4 + 5 + 10 * 6 + 5 * 8 + 2 * 10);
}

#[test]
fn whole_games() {
    for seed in 0..240 {
        let n = 2 + seed as usize % 3;
        let mut s = State::new(n, seed);
        let mut rng = Rng(seed);
        let mut steps = 0;
        while !s.is_over() {
            check(&s);
            let legal = s.legal();
            assert!(!legal.is_empty() && legal.iter().all(|&a| a < N_ACTIONS), "{:?}", s.phase);
            let mut sorted = legal.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), legal.len());
            assert_eq!(State::from_bytes(&s.to_bytes()), Some(s));
            let who = [Bot::Random, Bot::Planner, Bot::Grabber][(seed as usize / 3 + s.turn) % 3];
            s.step(bots::act(who, &s, &mut rng), &mut quiet);
            steps += 1;
            assert!(steps < 5000);
        }
        check(&s);
        assert!(s.last || s.stuck);
    }
}

#[test]
fn steps_far_away() {
    // brute force against the table, and the table repeats itself at its end
    fn walk(t: usize, ban: usize, k: usize) -> u32 {
        if k == 0 { return 1 << t }
        (0..4).filter(|&d| d != ban && BESIDE[t][d] != NOWHERE).map(|d| walk(BESIDE[t][d] as usize, (d + 2) % 4, k - 1)).fold(0, |a, b| a | b)
    }
    for t in 0..TILES {
        for ban in 0..5 {
            (0..9).for_each(|k| assert_eq!(reach(t, ban, k), walk(t, ban, k)));
            assert_eq!(reach(t, ban, 20), reach(t, ban, 22));
            assert_eq!(reach(t, ban, 21), reach(t, ban, 23));
            assert_eq!(reach(t, ban, 24), reach(t, ban, 22));
        }
    }
}

#[test]
fn moves_match_brute_force() {
    // every way to drop meeples, tried out, leads to the same ends as the rules in `each_goal` say
    fn walk(s: &State, hand: &mut [u8; COLOURS], at: usize, ban: usize, start: usize, out: &mut Vec<usize>) {
        let left: u8 = hand.iter().sum();
        for d in (0..4).filter(|&d| d != ban && BESIDE[at][d] != NOWHERE) {
            let t = BESIDE[at][d] as usize;
            for c in 0..COLOURS {
                if hand[c] == 0 { continue }
                if left == 1 {
                    if s.tiles[t].meeples[c] > 0 && t != start { out.push(goal(start, t, c)) }
                } else {
                    hand[c] -= 1;
                    walk(s, hand, t, (d + 2) % 4, start, out);
                    hand[c] += 1;
                }
            }
        }
    }
    let mut rng = Rng(3);
    for seed in 0..12 {
        let mut s = State::new(3, seed);
        for _ in 0..40 {
            if s.is_over() { break }
            if s.phase == Phase::Move && s.tiles.iter().all(|t| t.count() < 7) {
                let mut want = Vec::new();
                (0..TILES).filter(|&t| s.tiles[t].count() > 0).for_each(|t| walk(&s, &mut s.tiles[t].meeples.clone(), t, 4, t, &mut want));
                want.sort();
                want.dedup();
                let mut got: Vec<usize> = s.legal().into_iter().filter(|&a| a < DROP).collect();
                got.sort();
                assert_eq!(got, want);
            }
            s.step(bots::act(Bot::Random, &s, &mut rng), &mut quiet);
        }
    }
}

#[test]
fn bids() {
    let mut s = State::new(4, 1);
    let order = s.order;
    assert!(s.legal().contains(&BID) && s.legal().contains(&(BID + 8)));
    s.step(BID, &mut quiet);
    s.step(BID, &mut quiet);
    s.step(BID, &mut quiet);
    // no more room for nothing, so the fourth pays; the last to bid 0 is the first of those
    assert_eq!(s.legal(), (3..9).map(|i| BID + i).collect::<Vec<_>>());
    s.step(BID + 4, &mut quiet);
    assert_eq!(s.seats[order[3] as usize].gold, 47);
    let mut played = vec![s.turn];
    s.each_goal(|_, _, _| ());
    while s.round == 1 && !s.is_over() {
        s.step(s.legal()[0], &mut quiet);
        if s.phase == Phase::Move && s.round == 1 { played.push(s.turn) }
    }
    assert_eq!(played, [order[3], order[2], order[1], order[0]].map(usize::from));
    assert_eq!(s.order.map(usize::from).to_vec(), played);
}

#[test]
fn no_gold_for_a_bid() {
    let mut s = State::new(4, 1);
    (0..3).for_each(|_| s.step(BID, &mut quiet));
    let p = s.turn;
    s.seats[p].gold = 0;
    s.pile[6] -= 1;
    s.pile[7] -= 1;
    s.seats[p].cards[6] = 1;
    s.seats[p].cards[7] = 1;
    assert_eq!(s.legal(), [SELL + 6, SELL + 7]);
    let mut t = s;
    s.step(SELL + 6, &mut quiet);
    assert_eq!(s.legal(), [SELL + 7, DONE]);
    s.step(SELL + 7, &mut quiet);
    s.step(DONE, &mut quiet);
    assert_eq!(s.seats[p].gold, 3);
    assert_eq!(s.legal(), [BID + 3, BID + 4]);
    t.seats[p].cards = [0; CARDS];
    assert_eq!(t.legal(), [BID + 3]);
    t.step(BID + 3, &mut quiet);
    assert_eq!(t.seats[p].gold, 0);
}

#[test]
fn kumarbi() {
    let mut s = State::new(3, 1);
    let p = s.turn;
    give(&mut s, p, KUMARBI);
    fakirs(&mut s, p, 2);
    let power = POWER + 2 * KUMARBI + 1;
    s.step(power, &mut quiet);
    assert!(!s.legal().contains(&BID) && s.legal().contains(&(BID + 3)));
    s.step(power, &mut quiet);
    assert!(!s.legal().contains(&(BID + 3)) && s.legal().contains(&(BID + 4)));
    s.step(BID + 8, &mut quiet);
    assert_eq!(s.seats[p].gold, 50 - 8);
    assert_eq!((s.cut, s.seats[p].cards[FAKIR]), (0, 0));
}

#[test]
fn a_tile_is_claimed_only_when_empty() {
    let mut s = blank(3);
    let p = s.turn;
    collect(&mut s, VIZIER, 2);
    assert_eq!((s.seats[p].viziers, s.tiles[1].camel, s.seats[p].camels), (3, p as u8, 7));
    let mut s = blank(3);
    let p = s.turn;
    put(&mut s, 0, [1, 0, 0, 0, 0]);
    put(&mut s, 1, [1, 1, 0, 0, 0]);
    s.step(goal(0, 1, VIZIER), &mut quiet);
    assert_eq!((s.seats[p].viziers, s.tiles[1].camel, s.seats[p].camels), (2, NONE, 8));
}

#[test]
fn one_may_not_end_on_what_one_dropped() {
    let mut s = blank(3);
    put(&mut s, 7, [6, 0, 0, 0, 0]);
    assert!(!s.can_move());
}

#[test]
fn merchants_and_markets() {
    let mut s = blank(3);
    let p = s.turn;
    let row = s.row;
    s.tiles[1].kind = Kind::LargeMarket;
    collect(&mut s, MERCHANT, 1);
    let mut want = [0; CARDS];
    want[row[0] as usize] += 1;
    want[row[1] as usize] += 1;
    assert_eq!((s.seats[p].cards, s.row_n, s.phase), (want, 7, Phase::Market));
    let kinds: std::collections::BTreeSet<usize> = row[2..8].iter().map(|&c| TAKE + c as usize).collect();
    let mut legal: Vec<usize> = kinds.into_iter().collect();
    legal.push(DONE);
    assert_eq!(s.legal(), legal);
    let gold = s.seats[p].gold;
    s.step(TAKE + row[7] as usize, &mut quiet);
    assert_eq!((s.seats[p].gold, s.phase), (gold - 6, Phase::Market));
    assert!(!s.legal().contains(&DONE));
    s.step(TAKE + row[2] as usize, &mut quiet);
    assert_eq!(s.row_n, 5);
}

#[test]
fn builders() {
    let mut s = blank(3);
    let p = s.turn;
    fakirs(&mut s, p, 2);
    // the rulebook's example: four blue tiles around, 3 Builders and 2 Fakirs; 25 if the tile is blue too
    for t in [0, 2, 6, 7] { s.tiles[t].kind = Kind::Village }
    let gold = s.seats[p].gold;
    collect(&mut s, BUILDER, 2);
    let mut t = s;
    s.step(FAKIRS + 2, &mut quiet);
    assert_eq!(s.seats[p].gold, gold + 20);
    t.tiles[1].kind = Kind::SacredPlace;
    give(&mut t, p, ECHIDNA);
    t.seats[p].elders = 2;
    t.step(POWER + 2 * ECHIDNA, &mut quiet);
    t.step(FAKIRS + 2, &mut quiet);
    assert_eq!((t.seats[p].gold, t.seats[p].elders), (gold + 50, 0));
}

#[test]
fn assassins() {
    let mut s = blank(3);
    let p = s.turn;
    let q = (p + 1) % 3;
    s.seats[q].elders = 1;
    s.bag[ELDER] -= 1;
    put(&mut s, 3, [0, 0, 1, 0, 0]);
    put(&mut s, 4, [0, 0, 1, 0, 0]);
    let mut far = s;
    collect(&mut s, ASSASSIN, 1); // two Assassins reach tile 3, not tile 4
    assert_eq!(s.legal(), [TARGET + 3 * COLOURS + MERCHANT, RIVAL + 1]);
    let mut t = s;
    s.step(TARGET + 3 * COLOURS + MERCHANT, &mut quiet);
    assert_eq!((s.tiles[3].camel, s.tiles[1].camel, s.seats[p].camels), (p as u8, p as u8, 6));
    t.step(RIVAL + 1, &mut quiet);
    assert_eq!((t.seats[q].elders, t.seats[p].elders), (0, 0));
    // with a Fakir tile 4 is in reach; Boaz protects the Elder
    fakirs(&mut far, p, 1);
    give(&mut far, q, BOAZ);
    collect(&mut far, ASSASSIN, 1);
    assert_eq!(far.legal(), [TARGET + 3 * COLOURS + MERCHANT, TARGET + 4 * COLOURS + MERCHANT]);
    far.step(TARGET + 4 * COLOURS + MERCHANT, &mut quiet);
    assert_eq!((far.seats[p].cards[FAKIR], far.tiles[4].camel), (0, p as u8));
}

#[test]
fn a_kill_that_costs_a_fakir_is_free_to_decline() {
    let mut s = blank(3);
    let p = s.turn;
    fakirs(&mut s, p, 1);
    put(&mut s, 4, [0, 0, 1, 0, 0]);
    collect(&mut s, ASSASSIN, 1);
    assert_eq!(s.legal(), [TARGET + 4 * COLOURS + MERCHANT, DONE]);
}

#[test]
fn the_last_camel_goes_to_the_end_of_the_move() {
    let mut s = blank(3);
    let p = s.turn;
    s.seats[p].camels = 1;
    put(&mut s, 2, [0, 0, 1, 0, 0]);
    collect(&mut s, ASSASSIN, 1);
    s.step(TARGET + 2 * COLOURS + MERCHANT, &mut quiet);
    assert_eq!((s.tiles[1].camel, s.tiles[2].camel, s.last), (p as u8, NONE, true));
    assert!(!s.is_over());
}

#[test]
fn iblis_kandicha_and_nekir() {
    let mut s = blank(3);
    let p = s.turn;
    let q = (p + 1) % 3;
    give(&mut s, p, IBLIS);
    give(&mut s, p, KANDICHA);
    give(&mut s, q, NEKIR);
    fakirs(&mut s, p, 1);
    put(&mut s, 2, [1, 0, 0, 1, 0]);
    s.tiles[8].kind = Kind::Village;
    s.tiles[3].kind = Kind::Village;
    let (gold, other) = (s.seats[p].gold, s.seats[q].gold);
    collect(&mut s, ASSASSIN, 1);
    s.step(POWER + 2 * IBLIS + 1, &mut quiet);
    s.step(TARGET + 2 * COLOURS + VIZIER, &mut quiet);
    assert_eq!(s.legal(), [TARGET + 2 * COLOURS + BUILDER]);
    s.step(TARGET + 2 * COLOURS + BUILDER, &mut quiet);
    // the Vizier is kept, the Builder brings what the two blue tiles around it are worth, Nekir sees one killing
    assert_eq!((s.seats[p].viziers, s.seats[p].gold, s.seats[q].gold), (1, gold + 2, other + 2));
    assert_eq!(s.tiles[2].camel, p as u8);
}

#[test]
fn palms_palaces_and_their_djinns() {
    let mut s = blank(3);
    let p = s.turn;
    let q = (p + 1) % 3;
    s.tiles[1].kind = Kind::Village;
    give(&mut s, p, HAGIS);
    give(&mut s, q, MONKIR);
    let other = s.seats[q].gold;
    s.seats[p].elders = 1;
    s.bag[ELDER] -= 1;
    let mut plain = s;
    collect(&mut s, VIZIER, 1);
    assert_eq!(s.legal(), [POWER + 2 * HAGIS, DONE]);
    s.step(POWER + 2 * HAGIS, &mut quiet);
    assert_eq!(s.legal(), [0, 2, 6, 7, 8].map(|t| PICK + t));
    s.step(PICK + 8, &mut quiet);
    assert_eq!((s.tiles[8].palaces, s.tiles[1].palaces, s.seats[p].elders, s.seats[q].gold), (1, 0, 0, other + 2));
    plain.seats[p].djinns = 0;
    collect(&mut plain, VIZIER, 1);
    assert_eq!(plain.tiles[1].palaces, 1); // no choice, so it is simply placed
}

#[test]
fn sacred_places_and_baal() {
    let mut s = blank(3);
    let p = s.turn;
    let q = (p + 1) % 3;
    s.tiles[1].kind = Kind::SacredPlace;
    if let Some(i) = s.djinns.iter().position(|&d| d as usize == BAAL) {
        s.djinns[i] = NONE;
    }
    give(&mut s, q, BAAL);
    fakirs(&mut s, p, 1);
    let gold = s.seats[q].gold;
    collect(&mut s, ELDER, 1);
    let i = s.djinns.iter().position(|&d| d != NONE).unwrap();
    assert!(s.legal().contains(&(BUY + 2 * i)) && s.legal().contains(&(BUY + 2 * i + 1)));
    let d = s.djinns[i] as usize;
    s.step(BUY + 2 * i + 1, &mut quiet);
    assert!(s.seats[p].has(d));
    assert_eq!((s.seats[p].elders, s.seats[p].cards[FAKIR], s.seats[q].gold), (1, 0, gold + 2));
}

#[test]
fn marid_leta_utug_and_anun_nak() {
    let mut s = blank(3);
    let p = s.turn;
    let q = (p + 1) % 3;
    for d in [LETA, UTUG, ANUN_NAK] { give(&mut s, p, d) }
    give(&mut s, q, MARID);
    s.tiles[1].camel = q as u8;
    s.seats[q].camels -= 1;
    s.seats[p].elders = 5;
    s.bag[ELDER] -= 5;
    put(&mut s, 20, [0, 0, 1, 0, 1]);
    put(&mut s, 0, [1, 0, 1, 0, 0]);
    put(&mut s, 2, [1, 0, 0, 0, 0]);
    let gold = s.seats[q].gold;
    s.step(POWER + 2 * UTUG, &mut quiet);
    assert_eq!(s.legal(), [0, 2, 20].map(|t| PICK + t));
    s.step(PICK + 20, &mut quiet);
    assert_eq!((s.tiles[20].camel, s.seats[p].elders, s.phase), (p as u8, 3, Phase::Move));
    assert!(!s.legal().contains(&(POWER + 2 * UTUG)));
    s.step(POWER + 2 * ANUN_NAK, &mut quiet);
    assert!(!s.legal().contains(&(PICK + 1)));
    s.step(PICK + 29, &mut quiet);
    assert_eq!(s.tiles[29].count(), 3);
    s.step(goal(0, 2, VIZIER), &mut quiet);
    s.step(s.legal()[0], &mut quiet);
    assert_eq!(s.seats[q].gold, gold + 2);
}

#[test]
fn the_end_when_nobody_can_move() {
    let mut s = blank(4);
    let p = s.turn;
    collect(&mut s, VIZIER, 1);
    while s.turn == p && !s.is_over() { s.step(DONE, &mut quiet) }
    assert!(s.is_over() && s.stuck);
}

#[test]
fn two_players_have_two_markers() {
    let s = State::new(2, 4);
    assert_eq!((s.markers(), s.order.iter().filter(|&&x| x == 0).count(), s.seats[0].camels), (4, 2, 11));
}

#[test]
fn points() {
    let mut s = blank(3);
    s.seats[0] = Seat { gold: 10, viziers: 3, elders: 2, ..s.seats[0] };
    s.seats[1].viziers = 3;
    s.seats[0].cards = [1, 1, 1, 0, 0, 0, 2, 0, 0, 5];
    s.tiles[4].camel = 0;
    s.tiles[4].palms = 2;
    s.tiles[4].palaces = 1;
    s.seats[0].djinns = 1 << JAFAAR | 1 << SHAMHAT | 1 << HAURVATAT | 1 << AL_AMIN;
    let x = s.points(0);
    assert_eq!((x.gold, x.viziers, x.elders, x.djinns), (10, 9 + 10, 8, 6 + 6 + 8 + 5));
    assert_eq!((x.tiles, x.palms, x.palaces), (6, 10, 5));
    assert_eq!(x.goods, 30 + 1); // four kinds and two wild ones, and a second Fish
}

#[test]
fn goods_are_sold_as_well_as_possible() {
    // against every way to deal the cards into suits
    fn best(cards: &mut [u8; CARDS], wild: usize) -> i32 {
        let mut top = 0;
        for set in 0..1u32 << 4 {
            if bits(set).any(|c| cards[c] == 0) { continue }
            for w in 0..=wild {
                if set == 0 && w == 0 { continue }
                bits(set).for_each(|c| cards[c] -= 1);
                top = top.max(i32::from(SUIT[set.count_ones() as usize + w]) + best(cards, wild - w));
                bits(set).for_each(|c| cards[c] += 1);
            }
        }
        top
    }
    for (a, wild) in [([1, 0, 0, 0], 2), ([2, 1, 1, 0], 1), ([2, 2, 1, 1], 1), ([1, 1, 0, 0], 3)] {
        let mut cards = [0; CARDS];
        cards[..4].copy_from_slice(&a);
        assert_eq!(goods_value(&cards, wild), best(&mut cards, wild), "{a:?} {wild}");
    }
}

#[test]
fn hidden_cards_are_dealt_anew() {
    let mut s = blank(3);
    give(&mut s, 1, SLOAR);
    s.pile[0] -= 1;
    s.seats[1].cards[0] += 1;
    s.seats[1].secret[0] += 1;
    s.pile[6] -= 1;
    s.seats[1].cards[6] += 1;
    let mut seen = std::collections::BTreeSet::new();
    for k in 0..60 {
        let mut t = s;
        t.redeal(0, &mut Rng(k));
        check(&t);
        assert_eq!((t.seats[1].cards.iter().sum::<u8>(), t.seats[1].cards[6] >= 1), (2, true));
        seen.insert(t.seats[1].cards);
    }
    assert!(seen.len() > 3);
    s.redeal(1, &mut Rng(1));
    assert_eq!(s.seats[1].secret[0], 1);
}

#[test]
fn hidden_cards_of_several_players_are_mixed() {
    let mut s = blank(3);
    s.pile = [0; CARDS];
    for (p, c) in [(1, 0), (2, 6)] {
        s.seats[p].cards[c] += 1;
        s.seats[p].secret[c] += 1;
    }
    let swapped = (0..200).filter(|&k| {
        let mut t = s;
        t.redeal(0, &mut Rng(k));
        assert_eq!(t.seats[1].secret[0] + t.seats[2].secret[0], 1);
        t.seats[1].secret[6] == 1
    });
    assert!((70..130).contains(&swapped.count()));      // as often as not
}
