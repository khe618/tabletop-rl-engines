//! The contents against the rulebook's list, its examples, and random games that must keep the books.

use crate::data::*;
use crate::rng::Rng;
use crate::state::*;

fn sum(x: &[u8]) -> usize {
    x.iter().map(|&n| n as usize).sum()
}
fn has(s: &State, a: usize) -> bool {
    s.is_legal(a)
}
fn play(s: &mut State, a: usize) {
    s.step(a).unwrap();
}
fn e(fx: Fx) -> usize {
    EFFECT + fx.id()
}
/// Two players or more, first-game setup, nothing on the trail but the neutral buildings, no hands: seat 0 stands at `node`.
fn at(n: usize, node: usize) -> State {
    let mut s = State::deal(1, n, true);
    for x in 0..NODES {
        if matches!(s.on(x), On::Tile(_)) {
            s.board[x] = 0;
        }
    }
    for q in &mut s.seats {
        q.hand = [0; KINDS];
        q.draw = [0; KINDS];
        q.area = [0; OBJECTIVES];
        q.turns = 1;
        q.tokens = 0;
        q.money = 100;
    }
    s.seats[0].herder = node as u8;
    s.masters = [NONE; MASTER_SPOTS];
    s.resume(vec![Job::EndTurn, Job::Walk { max: 9, how: How::Turn }]);
    s
}
fn build(s: &mut State, p: usize, b: usize, node: usize) {
    s.board[node] = On::Private(p as u8, b as u8).byte();
    s.seats[p].built[b] = node as u8;
}
/// Seat 0 uses the building at `node`.
fn using(n: usize, node: usize, f: impl Fn(&mut State)) -> State {
    let mut s = at(n, node);
    f(&mut s);
    let tile = match s.on(node) {
        On::Neutral(i) => i,
        On::Private(0, b) => 7 + b,
        _ => NONE,
    };
    s.resume(vec![Job::EndTurn, Job::Local { tile, node: node as u8, used: 0, acted: false }]);
    s
}

#[test]
fn contents() {
    // the component list on page 3 of the rulebook
    assert_eq!(COW.iter().map(|x| x.2 as usize).sum::<usize>(), 14);
    let by_color = |c| COW.iter().filter(|x| x.0 == c).map(|x| x.2 + x.3).sum::<u8>();
    assert_eq!((0..COLORS).map(by_color).collect::<Vec<_>>(), [5, 3, 3, 3, 7, 7, 7, 9, 6]);
    assert_eq!(OBJECTIVE.iter().map(|x| x.copies as usize).sum::<usize>(), 24);
    let supply = |k| (0..3).map(|b| supply(b, k) as usize).sum::<usize>();
    assert_eq!([supply(0), supply(1), supply(2), supply(3), supply(4)], [18, 18, 18, 11, 11]);
    assert_eq!((5..TILES).map(supply).sum::<usize>(), 18);
    assert_eq!(DISC.iter().sum::<u8>(), 14);
    assert_eq!((0..NODES).filter(|&x| is_building_space(x)).count(), BUILDING_SPACES);
    assert_eq!((0..EFFECTS).map(|i| Fx::of(i).id()).collect::<Vec<_>>(), (0..EFFECTS).collect::<Vec<_>>());
    // everything a tile, worker or card does has a number
    let tiles = NEUTRAL.iter().chain(PRIVATE.iter().flatten()).flat_map(|b| b.does.iter().flat_map(|x| x.iter()));
    let cards = OBJECTIVE.iter().filter_map(|x| x.fx.as_ref());
    let all = tiles.chain(cards).chain(WORKER_FX.iter().flatten().flatten());
    assert!(all.clone().all(|x| x.id() < EFFECTS));
    // every space leads to Kansas City
    for x in 0..KANSAS_CITY {
        assert!(!next(x).is_empty() && next(x).iter().all(|&y| y > x && y <= KANSAS_CITY));
    }
}

/// Page 12 of the rulebook: from space 1 with three engineers past an engine on 3, to 5 or the turnout after 4.
#[test]
fn engine_example() {
    let mut s = at(2, 1);
    s.seats[0].engine = 1;
    s.seats[1].engine = 3;
    let reach = |s: &State, a, b, back| (0..TRACK).filter(|t| s.track_reach(a, b, back) >> t & 1 == 1).collect::<Vec<_>>();
    assert_eq!(reach(&s, 1, 3, false), [2, 4, 5, 40]);
    // backwards: exactly so far, and through a turnout or past it
    s.seats[0].engine = 5;
    assert_eq!(reach(&s, 1, 1, true), [4, 40]);
    assert_eq!(reach(&s, 2, 2, true), [2, 4]);
    s.seats[0].engine = 1;
    assert_eq!(reach(&s, 1, 1, true), [0]);
    assert_eq!(reach(&s, 2, 2, true), [0; 0]);
    s.seats[0].engine = 0;
    assert_eq!(reach(&s, 1, 1, true), [0; 0]);
    s.seats[0].engine = 38;
    assert_eq!(reach(&s, 1, 6, false), [39]);
}

/// Pages 10 and 11: Mary's hand is worth 8, with two certificates 10, and Chicago costs her $3, Peoria $2, St. Louis nothing.
#[test]
fn delivery_example() {
    let mut s = at(4, 45);
    let q = &mut s.seats[0];
    q.hand[1] = 2;
    q.hand[4] = 1;
    q.hand[5] = 1;
    q.certs = 3;
    q.money = 0;
    q.engine = 5;
    q.cities[1] = 1;
    q.cities[3] = 1;
    assert_eq!(s.herd_value(0), 8);
    s.resume(vec![Job::EndTurn, Job::Home, Job::Income]);
    assert_eq!(s.legal(), [NUMBER, NUMBER + 1, NUMBER + 2, NUMBER + 3]);
    play(&mut s, NUMBER + 2);
    assert_eq!((s.seats[0].money, s.seats[0].certs, sum(&s.seats[0].hand)), (10, 1, 0));
    assert_eq!(s.legal(), [0, 2, 4, 5].map(|c| CITY_A + c));
    assert_eq!([5, 4, 2, 0].map(|c| s.transport(0, c)), [3, 2, 0, 0]);
    play(&mut s, CITY_A + 4);
    // Peoria has white corners
    assert!(has(&s, DISC_A) && !has(&s, DISC_A + D_HAND) && !has(&s, DISC_A + D_STEP));
    play(&mut s, DISC_A + D_CERT4);
    // an objective card from the display, between Bloomington and Peoria
    assert_eq!((s.seats[0].money, s.cert_limit(0)), (8, 4));
    let k = (0..OBJECTIVES).find(|&k| s.display[k] > 0).unwrap();
    assert!(!has(&s, OBJECTIVE_STACK));
    play(&mut s, GAIN + k);
    assert_eq!((s.seats[0].herder as usize, s.turn), (START, 1));
    assert_eq!(sum(&s.display), 4);
    // the hand is filled again from the shuffled discards: all five cards but one
    assert_eq!((sum(&s.seats[0].hand), sum(&s.seats[0].draw), sum(&s.seats[0].discard)), (4, 1, 0));
}

/// Dark-cornered spaces take any disc, and a hand limit costs $5 on top of transport.
#[test]
fn discs() {
    let mut s = at(3, 45);
    s.seats[0].money = 7;
    s.resume(vec![Job::EndTurn, Job::Home, Job::Deliver { budget: 18, extra: false }]);
    play(&mut s, CITY_A + NEW_YORK);
    // nothing left on the way: 11 crosses cost more than there is
    assert!(!has(&s, DISC_A + D_HAND));
    let mut s = at(3, 45);
    s.seats[0].engine = 18;
    s.resume(vec![Job::EndTurn, Job::Home, Job::Deliver { budget: 18, extra: false }]);
    play(&mut s, CITY_A + NEW_YORK);
    play(&mut s, DISC_A + D_HAND);
    assert_eq!((s.seats[0].money, s.hand_limit(0), s.city_points(0)), (95, 5, 9));
    // with only dark discs left, one may go to a white corner; with none, one comes from a station
    let mut s = at(3, 45);
    s.seats[0].discs = [0, 0, 0, 0, 0, 0, 0, 1, 0, 0];
    s.resume(vec![Job::EndTurn, Job::Home, Job::Deliver { budget: 0, extra: false }]);
    // only Kansas City and only that disc: both happen by themselves
    assert_eq!((s.seats[0].money, s.step_limit(0), s.city_points(0)), (107, 6, -6));
    let mut s = at(3, 45);
    s.seats[0].discs = [0; DISCS];
    s.seats[0].stations = 0b11;
    s.resume(vec![Job::EndTurn, Job::Home, Job::Deliver { budget: 0, extra: false }]);
    assert_eq!(s.legal(), [STATION_A, STATION_A + 1]);
    play(&mut s, STATION_A + 1);
    assert_eq!((s.seats[0].stations, s.seats[0].cities[0]), (1, 1));
}

/// Step limits: 3 or 4, and up to 5, 6 or 7.
#[test]
fn limits() {
    for (n, start, one, both) in [(2, 3, 4, 5), (3, 3, 5, 6), (4, 4, 6, 7)] {
        let mut s = at(n, 1);
        assert_eq!(s.step_limit(0), start);
        s.seats[0].discs[D_STEP] = 0;
        assert_eq!(s.step_limit(0), one);
        s.seats[0].discs[D_STEP3] = 0;
        assert_eq!(s.step_limit(0), both);
    }
    let mut s = at(2, 1);
    s.seats[0].discs[D_CERT6] = 0;
    assert_eq!(s.cert_limit(0), 3);
    s.seats[0].discs[D_CERT4] = 0;
    assert_eq!(s.cert_limit(0), 6);
    s.seats[0].certs = 4;
    s.resume(vec![Job::EndTurn, Job::Income]);
    assert_eq!(s.legal(), [0, 1, 2, 3, 4].map(|c| NUMBER + c));
    s.seats[0].certs = 6;
    s.resume(vec![Job::EndTurn, Job::Income]);
    assert_eq!(s.legal(), [0, 2, 3, 4, 5, 6].map(|c| NUMBER + c));
}

/// Page 7: two ways with different fees are a choice; empty spaces are no locations.
#[test]
fn moving() {
    let mut s = at(4, 1);
    build(&mut s, 1, 0, 2);          // green hand of another player
    build(&mut s, 2, 3, 4);          // black
    s.board[5] = On::Tile(7).byte();          // flood, green
    s.board[6] = On::Tile(5).byte();          // black
    s.seats[0].money = 2;
    s.resume(vec![Job::EndTurn, Job::Walk { max: 4, how: How::Turn }]);
    assert_eq!(s.legal()[..4], [2, 4, 5, 6].map(|x| NODE + x));
    assert!(has(&s, NODE + 11) && has(&s, NODE + 20) && !has(&s, NODE + 3));
    play(&mut s, NODE + 11);
    // $1 to each of two players, or $2 to the bank
    assert_eq!(s.legal(), [NODE + 2, NODE + 5]);
    let mut other = s.clone();
    play(&mut s, NODE + 5);
    assert_eq!((s.seats[0].money, s.seats[1].money, s.seats[2].money, s.seats[0].herder), (0, 100, 100, 11));
    play(&mut other, NODE + 2);
    assert_eq!((other.seats[0].money, other.seats[1].money, other.seats[2].money), (0, 101, 101));
    // a way without fees needs no question; one's own buildings are free
    let mut s = at(2, 1);
    build(&mut s, 0, 0, 2);
    s.board[5] = On::Tile(7).byte();
    s.resume(vec![Job::EndTurn, Job::Walk { max: 2, how: How::Turn }]);
    play(&mut s, NODE + 11);
    assert_eq!(s.seats[0].money, 100);
}

/// Local actions: each once, in any order, or else one single auxiliary action.
#[test]
fn locations() {
    // neutral building A
    let mut s = using(2, 1, |s| s.seats[0].hand[3] = 1);
    s.jobs = [[0; 4]; JOB_ROWS];
    s.jobs[2][0] = 3;       // $7
    s.jobs[5][0] = 3;       // $9
    s.jobs[6][0] = 1;       // beside the token
    s.job_row = 6;
    let s0 = s.clone();
    s.resume(s0.todo.clone());
    assert!(has(&s, AUX) && has(&s, AUX + 1) == (sum(&s.seats[0].draw) > 0) && !has(&s, AUX + 2));
    play(&mut s, e(Fx::Hire(2)));       // the only kind there: hired at once
    assert_eq!((s.seats[0].money, s.seats[0].workers), (100 - 9, [1, 1, 2]));
    assert!(!has(&s, AUX));
    play(&mut s, e(Fx::Hire(0)));
    assert_eq!(s.seats[0].money, 100 - 9 - 9);
    play(&mut s, e(Fx::Sell(3, 2)));
    assert_eq!((s.seats[0].money, s.turn), (84, 1));
    // a hazard, or somebody else's building: only a single auxiliary action
    let mut s = using(2, 2, |s| {
        build(s, 1, 1, 2);
        s.seats[0].discs[0] = 0;
    });
    assert_eq!(s.legal(), [AUX, DONE]);
    play(&mut s, AUX);
    assert_eq!((s.seats[0].money, s.turn), (101, 1));
    // the same by the neutral building D may be doubled, and leaves the rest open
    let mut s = using(2, 23, |s| s.seats[0].discs[0] = 0);
    assert!(has(&s, AUX) && has(&s, AUX + AUXES));
    play(&mut s, AUX + AUXES);
    assert_eq!(s.seats[0].money, 102);
    assert_eq!(s.legal(), [e(Fx::Ticket), DONE]);
}

#[test]
fn risk_actions() {
    let mut s = using(2, 10, |s| {
        build(s, 0, 0, 10);
        s.seats[0].hand[0] = 1;
    });
    play(&mut s, e(Fx::Certify(0, 1, 2)));
    assert_eq!((s.seats[0].money, s.seats[0].certs), (102, 1));
    // 1a: $2 for itself, in the woods
    play(&mut s, e(Fx::MoneyPerWoods));
    assert_eq!((s.seats[0].money, s.turn), (104, 1));
}

/// Buying: page 13.
#[test]
fn buying() {
    let mut s = using(2, 33, |s| {
        s.seats[0].workers[COWBOY] = 5;
        s.market = [0, 0, 0, 0, 2, 1, 0, 1, 0, 1, 1, 0, 1];
    });
    play(&mut s, e(Fx::Buy));
    let open = |s: &State| s.legal().into_iter().filter(|a| (BUY..DRAW_TWO).contains(a)).map(|a| a - BUY).collect::<Vec<_>>();
    assert_eq!(open(&s), [0, 1, 3, 4, 6, 9, 12, 13, 14, 15, 16]);
    play(&mut s, BUY + 13);         // a Shorthorn for three cowboys: the best one
    assert_eq!((s.seats[0].money, s.seats[0].discard[9]), (94, 1));
    assert_eq!(open(&s), [0, 1, 3, 4, 12, 15]);
    let before = sum(&s.market);
    play(&mut s, DRAW_TWO);
    assert_eq!(sum(&s.market), before + 2);
    play(&mut s, BUY);
    // the turn is over, and the hand has been filled from what was bought
    assert_eq!((s.seats[0].money, s.seats[0].hand[4], s.turn), (88, 1, 1));
}

/// Page 16: two builders for $4, or the difference when replacing.
#[test]
fn building() {
    let mut s = using(2, 11, |s| s.seats[0].workers[BUILDER] = 2);
    play(&mut s, e(Fx::Build(2)));
    assert_eq!(s.legal(), [0, 1, 2, 3].map(|b| BUILD + b));
    play(&mut s, BUILD + 3);
    play(&mut s, NODE + 40);
    assert_eq!((s.seats[0].money, s.points(0).buildings, s.turn), (96, 3, 1));
    // 7a (5 builders) in place of 4a (2) needs 3 builders and $6; the old tile is gone
    let mut s = using(2, 11, |s| {
        s.seats[0].workers[BUILDER] = 3;
        build(s, 0, 3, 40);
    });
    play(&mut s, e(Fx::Build(2)));
    play(&mut s, BUILD + 6);        // only there: placed at once
    assert_eq!((s.seats[0].money, s.seats[0].built[3], s.seats[0].built[6], s.points(0).buildings), (94, NONE, 40, 6));
}

/// Moving on by a building's action starts phase B again, but never the same action of the same building.
#[test]
fn herder_and_copy() {
    let mut s = using(2, 2, |s| {
        s.sides = [0; 12];
        s.sides[5] = 1;             // 6b copies
        build(s, 0, 2, 2);          // 3a: pair, herder 1
        build(s, 0, 5, 3);          // 6b beside it
        s.seats[0].hand[0] = 4;
    });
    play(&mut s, e(Fx::Pair(3)));
    assert_eq!(s.seats[0].money, 103);
    play(&mut s, e(Fx::Herder(1)));
    assert_eq!(s.seats[0].herder, 3);
    // both actions of 3a have been used: nothing to copy but still an auxiliary action
    if has(&s, NODE + 2) {
        play(&mut s, NODE + 2);
        assert!(!has(&s, e(Fx::Pair(3))) && !has(&s, e(Fx::Herder(1))));
    }
    // copying from the start of a turn
    let mut s = using(2, 3, |s| {
        s.sides = [0; 12];
        s.sides[5] = 1;
        build(s, 1, 2, 4);
        build(s, 0, 5, 3);
        s.seats[0].hand[0] = 4;
    });
    play(&mut s, NODE + 4);
    play(&mut s, e(Fx::Pair(3)));
    assert_eq!(s.seats[0].money, 103);
    play(&mut s, e(Fx::Herder(1)));
    assert_eq!((s.seats[0].herder, s.seats[1].money), (4, 100));
}

/// An objective card: its action is optional, and it then counts at the end.
#[test]
fn objective_cards() {
    let mut s = at(2, 1);
    s.seats[0].hand[COWS] = 1;
    s.seats[0].hand[COWS + 16] = 1;         // herder up to 3
    s.board[5] = On::Tile(5).byte();
    s.resume(vec![Job::EndTurn, Job::Walk { max: 3, how: How::Turn }]);
    play(&mut s, PLAY);
    assert_eq!(s.seats[0].money, 102);
    play(&mut s, PLAY + 16);
    play(&mut s, NODE + 5);                 // no fee, and then the usual move
    assert_eq!((s.seats[0].money, s.seats[0].herder, s.turn), (102, 5, 0));
    play(&mut s, NODE + 11);
    // in phase B it ends the turn there, and never reaches Kansas City
    s.seats[0].hand[COWS + 17] = 1;
    s.resume(s.todo.clone());
    play(&mut s, PLAY + 17);
    assert!(!has(&s, NODE + KANSAS_CITY));
    play(&mut s, NODE + 33);
    assert_eq!((s.seats[0].herder, s.turn), (33, 1));
    assert_eq!(s.points(0).objectives, -6);
}

/// The example on page 15: tasks fulfilled once count for one card only.
#[test]
fn objective_points() {
    let mut s = at(2, 1);
    let q = &mut s.seats[0];
    q.area[5] = 2;          // New York twice
    q.area[14] = 1;         // building, orange outlaw, two hazards
    q.area[6] = 1;          // two buildings, a hazard
    q.hazards = [1, 1, 1];
    q.outlaws = [0, 1];
    q.cities[NEW_YORK] = 2;
    for (b, x) in [(0, 2), (1, 3), (2, 4)] {
        build(&mut s, 0, b, x);
    }
    assert_eq!(s.objectives(0, false), (18, 4));
    s.seats[0].cities[NEW_YORK] = 1;
    assert_eq!(s.objectives(0, false), (10, 4));
    // cards in the deck count only if that helps
    s.seats[0].discard[COWS + 5] = 1;
    assert_eq!(s.objectives(0, false).0, 10);
    // with the station master for pairs of cards it does: four cards are 6, five no more, six 9
    assert_eq!(s.objectives(0, true), (10, 4));
    s.seats[0].discard[COWS + 0] = 1;
    s.seats[0].discard[COWS + 5] = 0;
    s.seats[0].area[21] = 1;            // a starting card costs nothing: with it and one more there are six
    assert_eq!(s.objectives(0, true), (8, 6));
}

/// The job market fills row by row; two arrows fill up the cattle market; the last space ends the game.
#[test]
fn job_market() {
    let mut s = at(3, 45);
    s.market = [0; COWS];
    s.job_row = 5;
    s.job_at = 2;
    s.foresight = [[0, 1], [2, 2], [4, 4]];
    s.resume(vec![Job::EndTurn, Job::Home, Job::Foresee(2), Job::Foresee(1), Job::Foresee(0)]);
    play(&mut s, TILE);             // the other two are no choice
    assert_eq!((s.job_row, s.job_at, sum(&s.market)), (6, 1, 10));
    assert_eq!(s.board[OUTLAW[0]], On::Tile(4).byte());
    let mut s = at(3, 45);
    s.job_row = 11;
    s.job_at = 2;
    s.foresight = [[0, 1], [2, 2], [4, 1]];
    s.resume(vec![Job::EndTurn, Job::Home, Job::Foresee(2), Job::Foresee(1), Job::Foresee(0)]);
    play(&mut s, TILE + 1);
    assert_eq!((s.last, s.points(0).market), (Some(0), 2));
    // no more workers: column 2 is skipped, column 3 had only one other tile
    assert_eq!((s.turn, s.over), (1, false));
    for p in 1..3 {
        s.resume(vec![Job::EndTurn]);
        assert_eq!((s.turn, s.over), ((p + 1) % 3, p == 2));
    }
}

/// The last space of the railroad: its station, then back with $3, and another station.
#[test]
fn end_of_the_line() {
    let mut s = using(2, 45, |s| {
        s.seats[0].engine = 38;
        s.seats[1].engine = 37;
    });
    play(&mut s, e(Fx::EnginePerEngineer));
    play(&mut s, DISC_A + D_STEP);
    assert_eq!((s.seats[0].money, s.points(0).stations), (100, 9));       // -3 + 3
    assert!(has(&s, ENGINE) && has(&s, ENGINE + 38) && !has(&s, ENGINE + 37) && !has(&s, ENGINE + 39));
    play(&mut s, ENGINE + 48);
    assert_eq!(s.seats[0].money, 103);
    play(&mut s, DISC_A + 4);
    assert_eq!((s.seats[0].money, s.points(0).stations), (98, 17));
}

/// Station master: the rightmost hired worker leaves, and its action can come again.
#[test]
fn station_masters() {
    let mut s = using(2, 45, |s| {
        s.seats[0].engine = 4;
        s.seats[0].workers = [1, 1, 4];
        s.masters = [6, 1, 2, 3, 4];
    });
    play(&mut s, e(Fx::EnginePerEngineer));
    play(&mut s, ENGINE + 40);
    play(&mut s, DISC_A + D_CERT4);
    assert_eq!(s.legal(), [WORKER + 2, DONE]);
    play(&mut s, WORKER + 2);
    assert_eq!((s.seats[0].workers, s.seats[0].certs, s.masters[0], s.posted[0]), ([1, 1, 3], 2, NONE, 3));
    assert_eq!(s.permanent(0), 0);
    s.seats[0].masters |= 1 << 7 | 1 << 1;
    assert_eq!((s.permanent(0), s.points(0).masters), (3, 6));       // five certificates: 3 for every two
}

/// Going back: certificates come before the station is upgraded, so a new limit doesn't help yet.
#[test]
fn backwards() {
    let mut s = using(2, 45, |s| {
        s.seats[0].engine = 5;
        s.seats[0].discs[2] = 1;
        s.seats[0].certs = 3;
    });
    play(&mut s, AUX + 2);
    play(&mut s, ENGINE + 40);
    play(&mut s, DISC_A + D_CERT4);
    assert_eq!((s.seats[0].certs, s.seats[0].money), (3, 97));
    // exactly two back for the double one, which also removes up to two cards
    let mut s = using(2, 45, |s| {
        s.seats[0].engine = 9;
        s.seats[0].discs[4] = 0;
        s.seats[0].hand[0] = 2;
        s.seats[0].hand[1] = 1;
    });
    play(&mut s, AUX + AUXES + 4);
    play(&mut s, ENGINE + 41);
    play(&mut s, CARD);
    play(&mut s, DONE);
    assert_eq!((s.seats[0].money, s.seats[0].hand[0], s.seats[0].discard[0]), (102, 1, 0));
    assert!(has(&s, DISC_A));
}

/// 9a: the city's value is at most the spaces moved back; no transport costs.
#[test]
fn extraordinary_delivery() {
    let mut s = using(2, 45, |s| {
        s.sides[8] = 0;
        s.board[46] = 0;
        build(s, 0, 8, 46);
        s.seats[0].engine = 12;
        s.seats[1].engine = 9;
    });
    s.resume(vec![Job::EndTurn, Job::Local { tile: 15, node: 46, used: 0, acted: false }]);
    play(&mut s, e(Fx::Extra));
    play(&mut s, ENGINE + 41);          // the turnout after 7: 11, 10, 8 count
    assert_eq!(s.legal(), [CITY_A, CITY_A + 1, DONE]);
    play(&mut s, CITY_A + 1);
    play(&mut s, DISC_A + 1);
    assert_eq!((s.seats[0].money, s.seats[0].cities[1]), (100, 1));
    play(&mut s, DISC_A);               // and then the station there
    assert_eq!(s.seats[0].stations, 2);
}

/// Every count of everything, throughout random games.
#[test]
fn random_games() {
    let mut rng = Rng(5);
    let mut lengths = Vec::new();
    for seed in 0..300u64 {
        let n = 2 + seed as usize % 3;
        let mut s = State::deal(seed, n, seed % 5 == 0);
        s.quiet = seed % 2 == 0;
        let mut moves = 0;
        while !s.over {
            let all = s.legal();
            assert!(all.len() > 1 || matches!(s.job(), Job::Walk { .. }), "{:?} {all:?}", s.job());
            // passing by an action less often makes for fuller games
            let mut a = all[rng.below(all.len())];
            if a == DONE {
                a = all[rng.below(all.len())];
            }
            s.step(a).unwrap();
            moves += 1;
            assert!(moves < 20_000);
            check(&s);
        }
        lengths.push(moves);
        let r = s.rewards(0.01, 20.0);
        assert!(r[..n].iter().any(|&x| x > 0.0) || r[..n].iter().all(|&x| x == 0.0));
    }
    println!("moves: {} to {}, mean {}", lengths.iter().min().unwrap(), lengths.iter().max().unwrap(), lengths.iter().sum::<usize>() / lengths.len());
}

fn check(s: &State) {
    let mut cows = [0u8; COWS];
    let mut objectives = 0;
    for (p, q) in s.seats[..s.n].iter().enumerate() {
        assert!(q.money >= 0 && q.certs <= s.cert_limit(p) && q.workers.iter().all(|w| (1..=6).contains(w)));
        (0..COWS).for_each(|k| cows[k] += q.hand[k] + q.draw[k] + q.discard[k]);
        objectives += sum(&q.hand[COWS..]) + sum(&q.draw[COWS..]) + sum(&q.discard[COWS..]) + sum(&q.area);
        let discs = sum(&q.discs) + q.stations.count_ones() as usize + sum(&q.cities);
        // between taking a disc and placing it nothing is asked
        assert_eq!(discs, 14, "{:?}", s.job());
        for b in 0..PRIVATES {
            let x = q.built[b];
            assert!(x == 0 || x == NONE || s.on(x as usize) == On::Private(p as u8, b as u8));
        }
        assert!((0..s.n).all(|o| o == p || q.engine == 0 || s.seats[o].engine != q.engine));
        s.points(p);
    }
    (4..COWS).for_each(|k| assert!(cows[k] + s.market[k] + s.stock[k] <= COW[k].3));
    assert!(objectives + sum(&s.display) + sum(&s.stack) <= 24 + s.n);
    let hazards = HAZARD_AT.iter().flat_map(|&a| a..a + 4).filter(|&x| s.board[x] != 0).count();
    assert!(hazards <= 12);
}

/// What a seat can't know is dealt anew; all it can know stays.
#[test]
fn redealing() {
    let mut rng = Rng(9);
    let mut s = State::deal(3, 3, false);
    for _ in 0..150 {
        let all = s.legal();
        s.step(all[rng.below(all.len())]).unwrap();
    }
    let mut t = s.clone();
    t.redeal(s.turn, Rng(77));
    for p in 0..3 {
        let (a, b) = (&s.seats[p], &t.seats[p]);
        assert_eq!((sum(&a.hand), a.discard, a.money), (sum(&b.hand), b.discard, b.money));
        let kept = |q: &Seat, k: usize| q.hand[k] + q.draw[k] - if k < COWS { 0 } else { q.secret[k - COWS] };
        assert!((0..KINDS).all(|k| kept(a, k) == kept(b, k)));
        assert_eq!(sum(&a.secret), sum(&b.secret));
        assert!(p != s.turn || a.hand == b.hand);
    }
    assert_eq!(s.legal(), t.legal());
}

/// An objective card from the stack is a secret until it leaves the hand: not in what others see, and dealt anew.
#[test]
fn unseen_objective() {
    let mut s = State::deal(3, 2, false);
    let k = (0..OBJECTIVES).find(|&k| s.stack[k] > 0).unwrap();
    s.stack[k] -= 1;
    s.seats[1].hand[COWS + k] += 1;
    s.seats[1].secret[k] += 1;
    let all: u32 = s.stack.iter().map(|&x| u32::from(x)).sum();
    let mut seen = std::collections::HashSet::new();
    for i in 0..200 {
        let mut t = s.clone();
        t.redeal(0, Rng(i));
        assert_eq!(t.stack.iter().map(|&x| u32::from(x)).sum::<u32>(), all);
        assert_eq!(sum(&t.seats[1].secret), 1);
        assert_eq!(t.points_seen(1), s.points_seen(1));
        seen.insert(t.seats[1].secret);
    }
    assert!(seen.len() > 10);
}

/// Whole games between bots, and what a seat sees all along.
#[test]
fn bots_and_observations() {
    for n in 2..=N {
        let (mut wins, mut points, mut moves) = ([0.0; 3], [0; 3], 0);
        let mut parts = [0i32; 11];
        for seed in 0..120u64 {
            let (mut s, mut rng) = (State::deal(seed, n, false), Rng(seed));
            // one rancher against drovers, then drovers against random ones
            let bot = |p: usize| if p == seed as usize % n { 2 } else { (seed as usize / n) % 2 };
            while !s.over {
                let a = crate::bots::act(bot(s.turn), &s, &mut rng);
                s.step(a).unwrap();
                moves += 1;
            }
            for p in 0..n {
                points[bot(p)] += s.points(p).total();
                wins[bot(p)] += f64::from(s.rewards(0.0, 1.0)[p] > 0.0);
                if bot(p) == 2 {
                    parts.iter_mut().zip(s.points(p).list()).for_each(|(a, b)| *a += b);
                }
            }
        }
        println!("{n} players: wins {wins:?}, points {points:?}, {} moves a game, rancher {:?}", moves / 120, parts.map(|x| x / 120));
        assert!(wins[2] > 60.0);
    }
}
