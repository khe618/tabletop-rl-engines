use crate::data::*;
use crate::rng::Rng;
use crate::state::*;
use crate::state::{A, E, M, V};

fn check(g: &State) {
    if g.plays(M) {
        assert_eq!(g.supply[M] + g.warriors.iter().map(|x| x[M]).sum::<u8>() + g.battle.hits.iter().map(|_| 0).sum::<u8>(), WARRIORS[M]);
        assert!((0..3).all(|b| g.count_built(b) <= 6) && g.wood.iter().sum::<u8>() <= WOOD);
    }
    assert_eq!(g.supply[E] + g.warriors.iter().map(|x| x[E]).sum::<u8>(), WARRIORS[E]);
    assert_eq!(g.supply[A] + g.officers + g.warriors.iter().map(|x| x[A]).sum::<u8>(), WARRIORS[A]);
    for c in 0..CLEARINGS {
        let n: u8 = (0..3).map(|f| g.buildings(c, f)).sum::<u8>() + (g.ruin[c] != NONE) as u8;
        assert!(n <= MAPS[g.map as usize].slots[c], "{n} buildings in {c}");
    }
    assert_eq!(g.held(PILE), g.pile_n as usize);
    let hidden = |c: usize| (HAND..PLAY).contains(&g.loc[c]) || g.loc[c] == SUPPORT;
    assert!(g.known.iter().all(|k| (0..DECK).all(|c| k >> c & 1 == 0 || hidden(c))));
    assert!(g.vp.iter().all(|&v| v >= 0));
    // the choice shown is the same whether or not it is entered anew
    assert!(g.over || (g.legal.len() > 1 && g.plays(g.who as usize)));
}

#[test]
fn random_games() {
    let mut rng = Rng(5);
    let mut seen = vec![0u32; N_ACTIONS];
    let (mut n, mut moves, mut turns, mut wins, mut draws) = (0, 0, 0, [0; 4], 0);
    for i in 0..500u64 {
        for table in tables(2 + (i % 3) as usize) {
            let mut table = table.to_vec();
            shuffle(&mut table, &mut rng);
            let mut g = State::deal(i, (i % 2) as usize, table.len(), &table.iter().map(|&f| f as u8).collect::<Vec<_>>(), 400);
            while !g.over {
                check(&g);
                let a = g.legal[rng.below(g.legal.len())] as usize;
                seen[a] += 1;
                moves += 1;
                g.step(a).unwrap();
            }
            n += 1;
            turns += g.turns as u32;
            draws += (g.winners == 0) as u32;
            (0..4).for_each(|f| wins[f] += (g.winners >> f & 1) as u32);
        }
    }
    println!("{n} games, {} choices and {} turns each, wins {wins:?}, draws {draws}", moves / n, turns / n);
    println!("never chosen: {:?}", (0..N_ACTIONS).filter(|&a| seen[a] == 0).collect::<Vec<_>>());
}

#[test]
fn planners() {
    let mut rng = Rng(9);
    for (k, table) in [vec![M, E], vec![M, E, A], vec![E, M, 3], vec![A, M, 3], vec![M, E, A, 3]].iter().enumerate() {
        for mix in 0..=table.len() {
            // `mix`: the only seat that plans, or all of them
            let (mut wins, mut turns, mut vp) = ([0; 4], 0, [0; 4]);
            for i in 0..12 {
                let mut t = table.clone();
                shuffle(&mut t, &mut rng);
                let mut g = State::deal(1000 * k as u64 + i, 0, t.len(), &t.iter().map(|&f| f as u8).collect::<Vec<_>>(), 400);
                while !g.over {
                    let bot = mix == table.len() || table[mix] == g.who as usize;
                    let a = crate::bots::act(bot as usize, &g, &mut rng);
                    g.step(a).unwrap();
                }
                turns += g.turns as i32;
                (0..4).for_each(|f| { wins[f] += (g.winners >> f & 1) as i32; vp[f] += g.vp[f]; });
            }
            println!("{table:?} planner {:?}: wins {wins:?}, points {:?}, {} turns", table.get(mix), vp.map(|v| v / 12), turns / 12);
        }
    }
}

// ---- single rules, on an emptied map

/// All four factions with nothing on the map and no cards, and `turn` to act in this stage.
fn bare(turn: usize, stage: Stage) -> State {
    let mut rng = Rng(1);
    let mut g = State::deal(3, 0, 4, &[0, 1, 2, 3], 1000);
    while !g.frames.is_empty() || g.stage != Stage::Daylight {
        let a = g.legal[rng.below(g.legal.len())] as usize;
        g.step(a).unwrap();
    }
    (g.warriors, g.built, g.wood) = ([[0; 4]; 12], [[0; 3]; 12], [0; 12]);
    (g.keep, g.roost, g.base, g.sympathy, g.ruin) = (NONE, [false; 12], [NONE; 12], [false; 12], [NONE; 12]);
    (g.supply, g.officers, g.vp) = (WARRIORS, 0, [0; 4]);
    g.items = [[0; 4]; 8];
    g.pawn = 12;
    for c in 0..DECK {
        g.loc[c] = PILE;
        g.pile[c] = c as u8;
    }
    g.pile_n = DECK as u8;
    (g.known, g.turn, g.stage, g.step, g.actions, g.acted) = ([0; 4], turn as u8, stage, 0, 3, false);
    (g.activated, g.used, g.leader) = ([0; 3], 0, 0);
    g
}
fn put(g: &mut State, f: usize, c: usize, n: u8) {
    g.warriors[c][f] += n;
    g.supply[f] -= n;
}
/// Give one card of this kind to a place; returns it.
fn give(g: &mut State, kind: usize, to: u8) -> usize {
    let c = (0..DECK).find(|&c| KIND[c] as usize == kind && g.loc[c] == PILE).unwrap();
    g.loc[c] = to;
    let i = (0..g.pile_n as usize).find(|&i| g.pile[i] == c as u8).unwrap();
    g.pile_n -= 1;
    g.pile.swap(i, g.pile_n as usize);
    c
}
fn is(g: &State, a: usize) -> bool {
    g.legal.contains(&(a as u16))
}
fn kind(name: &str, suit: usize) -> usize {
    CARDS.iter().position(|c| c.name == name && c.suit == suit).unwrap()
}
/// Start again from here with these dice.
fn dice(g: &mut State, a: u64, b: u64) {
    let fits = |s: u64| { let mut r = Rng(s); r.below(4) as u64 == a && r.below(4) as u64 == b };
    g.rng = Rng((0..).find(|&s| fits(s)).unwrap());
}

#[test]
fn contents() {
    assert_eq!(CARDS.iter().map(|c| c.copies as usize).sum::<usize>(), DECK);
    assert_eq!([0, 1, 2, 3].map(|s| (0..DECK).filter(|&c| suit_of(c) == s).count()), [14, 13, 13, 14]);
    for (m, near) in MAPS.iter().zip(&NEAR) {
        assert!((0..4).all(|i| (0..12).filter(|&c| m.suits[c] == i as u8).count() == if i < 3 { 4 } else { 0 }));
        assert!((0..12).all(|c| near.adj[c].count_ones() >= 2 && near.woods[c] != 0));
        assert_eq!(m.ruins.iter().filter(|&&x| x).count(), 4);
        assert_eq!(m.forests.len(), near.beside.iter().filter(|&&x| x != 0).count());
        assert!(m.corners.iter().all(|&(a, b)| m.corners.contains(&(b, a))));
    }
}

#[test]
fn who_rules_and_who_may_move() {
    let mut g = bare(M, Stage::Daylight);
    put(&mut g, M, 0, 2);
    put(&mut g, E, 0, 2);
    assert_eq!(g.ruler(0), Some(E)); // ties go to the Eyrie
    put(&mut g, A, 1, 2);
    put(&mut g, M, 1, 1);
    g.built[1][0] = 1;
    assert_eq!(g.ruler(1), None); // and to nobody else
    g.wood[1] = 3;
    assert_eq!(g.ruler(1), None); // tokens don't count
    // from 0, which the Eyrie rules, only to a clearing that the Marquise rules
    put(&mut g, M, 3, 1);
    g.settle();
    assert!(is(&g, FROM) && is(&g, FROM + 3));
    g.step(FROM).unwrap();
    assert!(matches!(g.frames[..], [Frame::March, Frame::Many(0, 0, 3)]), "{:?}", g.frames);
}

#[test]
fn battles() {
    // three against one: the higher die is capped by the warriors, a clearing without warriors costs one more
    let mut g = bare(M, Stage::Daylight);
    put(&mut g, M, 3, 2);
    put(&mut g, E, 3, 1);
    g.roost[3] = true;
    dice(&mut g, 1, 3);
    g.settle();
    g.step(BATTLE + 3).unwrap();
    // both hits of the Marquise's two warriors land: the warrior and the roost; the Eyrie's one warrior deals one
    assert_eq!((g.warriors[3][E], g.roost[3], g.warriors[3][M], g.vp[M]), (0, false, 1, 1));

    // the Alliance takes the higher die when attacked
    let mut g = bare(M, Stage::Daylight);
    put(&mut g, M, 3, 5);
    put(&mut g, A, 3, 5);
    dice(&mut g, 0, 3);
    g.settle();
    g.step(BATTLE + 3).unwrap();
    assert_eq!((g.warriors[3][A], g.warriors[3][M]), (5, 2));

    // an ambush: two hits before anything is rolled, and no battle if nobody is left
    let mut g = bare(M, Stage::Daylight);
    put(&mut g, M, 3, 2);
    put(&mut g, E, 3, 1);
    give(&mut g, 0, HAND + E as u8);
    g.settle();
    g.step(BATTLE + 3).unwrap();
    assert!(g.who == E as u8 && is(&g, PICK) && is(&g, DONE));
    let mut other = g.clone();
    g.step(PICK).unwrap();
    assert_eq!((g.warriors[3][M], g.warriors[3][E]), (0, 1));
    // unless it is foiled
    give(&mut other, 0, HAND + M as u8);
    dice(&mut other, 0, 0);
    other.step(PICK).unwrap();
    assert!(other.who == M as u8);
    other.step(PICK).unwrap();
    assert_eq!((other.warriors[3][M], other.warriors[3][E]), (2, 1));
    // or the attacker has a Scouting Party
    let mut g = bare(M, Stage::Daylight);
    put(&mut g, M, 3, 2);
    put(&mut g, E, 3, 1);
    give(&mut g, 0, HAND + E as u8);
    give(&mut g, SCOUTING, PLAY + M as u8);
    dice(&mut g, 0, 0);
    g.settle();
    g.step(BATTLE + 3).unwrap();
    assert_eq!((g.warriors[3][M], g.warriors[3][E]), (2, 1));

    // Brutal Tactics, Armorers and Sappers
    let mut g = bare(M, Stage::Daylight);
    put(&mut g, M, 3, 4);
    put(&mut g, E, 3, 4);
    give(&mut g, BRUTAL, PLAY + M as u8);
    give(&mut g, ARMORERS, PLAY + E as u8);
    let s = give(&mut g, SAPPERS, PLAY + E as u8);
    dice(&mut g, 2, 1);
    g.settle();
    g.step(BATTLE + 3).unwrap();
    g.step(USE + BRUTAL).unwrap();
    assert_eq!(g.vp[E], 1);
    while g.who == M as u8 && !g.frames.is_empty() {
        g.step(DONE).unwrap();
    }
    g.step(USE + SAPPERS).unwrap();
    g.step(USE + ARMORERS).unwrap();
    assert_eq!((g.warriors[3][M], g.warriors[3][E], g.loc[s]), (2, 3, DISCARD), "{:?}", g.battle);
}

#[test]
fn field_hospitals_and_outrage() {
    let mut g = bare(E, Stage::Decree(2));
    g.keep = 0;
    g.obeyed = 0;
    g.leader = COMMANDER as u8;
    g.viziers = 1;
    put(&mut g, E, 3, 6);
    put(&mut g, M, 3, 3);
    give(&mut g, kind("Bake Sale", RABBIT), HAND + M as u8); // clearing 3 is a rabbit's
    dice(&mut g, 2, 0);
    g.settle(); // the only battle there is, against the only enemy: it goes ahead by itself
    assert!(matches!(g.frames[..], [Frame::Battle, Frame::Hospital(3, 3)]), "{:?}", g.frames);
    g.step(PICK + kind("Bake Sale", RABBIT)).unwrap();
    assert_eq!((g.warriors[3][M], g.warriors[0][M]), (0, 3));

    // moving into sympathy costs a matching card; without one, a card is drawn for the supporters
    let mut g = bare(M, Stage::Daylight);
    put(&mut g, M, 0, 1);
    put(&mut g, M, 2, 1);
    g.sympathy[1] = true;
    let c = give(&mut g, kind("Bake Sale", RABBIT), HAND + M as u8);
    g.settle();
    g.step(FROM).unwrap();
    g.step(TO + 1).unwrap();
    assert_eq!((g.loc[c], g.hand(M), g.held(SUPPORT)), (SUPPORT, 0, 1));
    // the Alliance and the Marquise know that card, nobody else does
    assert_eq!([M, E, A, V].map(|f| g.known[f] >> c & 1), [1, 0, 1, 0]);
}

#[test]
fn eyrie_turmoil() {
    let mut g = bare(E, Stage::Decree(0));
    g.vp[E] = 9;
    g.leader = BUILDER as u8;
    g.leaders = 14;
    give(&mut g, ARMORERS, DECREE); // a bird, to recruit: no roost, so it can't be done
    g.settle();
    assert_eq!(g.vp[E], 9 - 3); // two viziers and that card
    assert!(g.frames == [Frame::Leader] && !is(&g, LEADER) && g.legal.len() == 3);
    assert!(g.cards(DECREE).next().is_none());
    // a card of a suit counts for its own clearings only
    let mut g = bare(E, Stage::Decree(3));
    give(&mut g, kind("Anvil", FOX), DECREE + 3);
    put(&mut g, E, 1, 3); // a rabbit clearing
    g.settle();
    assert_eq!(g.frames, [Frame::Leader]);
}

#[test]
fn alliance_revolts() {
    let mut g = bare(A, Stage::Birdsong);
    put(&mut g, M, 3, 4);
    g.built[3][2] = 1;
    g.sympathy[3] = true;
    g.sympathy[1] = true;
    for k in ["Bake Sale", "Cobbler"] {
        give(&mut g, kind(k, RABBIT), SUPPORT);
    }
    g.settle();
    assert!(is(&g, REVOLT + 3) && is(&g, REVOLT + 1));
    g.step(REVOLT + 3).unwrap();
    assert_eq!((g.base[3], g.warriors[3][A], g.officers, g.warriors[3][M], g.vp[A]), (RABBIT as u8, 2, 1, 0, 1));
    // with nothing left to spend, what it rules now can still be claimed
    let mut g = bare(A, Stage::Birdsong);
    g.sympathy[3] = true;
    for k in ["Bake Sale", "Cobbler"] {
        give(&mut g, kind(k, RABBIT), SUPPORT);
    }
    give(&mut g, CLAIM, PLAY + A as u8);
    g.settle();
    g.step(REVOLT + 3).unwrap();
    assert!(is(&g, USE + CLAIM));
    g.step(USE + CLAIM).unwrap();
    assert_eq!(g.vp[A], 1);
    // losing the base: supporters of its suit, and half of the officers
    let mut g = bare(M, Stage::Daylight);
    put(&mut g, M, 3, 5);
    g.base[3] = RABBIT as u8;
    g.officers = 3;
    g.supply[A] -= 3;
    for (k, s) in [("Bake Sale", RABBIT), ("Anvil", FOX), ("Armorers", BIRD)] {
        give(&mut g, kind(k, s), SUPPORT);
    }
    dice(&mut g, 1, 1);
    g.settle();
    g.step(BATTLE + 3).unwrap();
    assert_eq!((g.base[3], g.officers, g.held(SUPPORT), g.vp[M]), (NONE, 1, 1, 1));
}

#[test]
fn vagabond() {
    let mut g = bare(V, Stage::Daylight);
    g.pawn = 3;
    g.items[SWORD][0] = 2;
    g.items[TORCH][0] = 1;
    g.items[HAMMER] = [1, 0, 0, 0];
    g.items[BOOT] = [1, 0, 1, 0];
    put(&mut g, E, 3, 2);
    put(&mut g, E, 1, 1);
    g.ruin[3] = BAG as u8;
    dice(&mut g, 2, 0);
    g.settle();
    assert!(is(&g, EXPLORE) && is(&g, BATTLE + 3) && is(&g, REPAIR) && is(&g, TO));
    let mut other = g.clone();
    g.step(BATTLE + 3).unwrap();
    // two warriors of a faction that wasn't hostile: the first makes it so, the second is Infamy
    assert_eq!((g.warriors[3][E], g.relation[E], g.vp[V]), (0, 4, 1));
    // now it costs two boots to go where its warriors are
    assert!(is(&g, TO) && !is(&g, TO + 5 - 5 + 1) && g.up(BOOT) == 1);
    other.step(EXPLORE).unwrap();
    assert_eq!((other.up(BAG), other.vp[V], other.ruin[3]), (1, 1, NONE));

    // aid: one step, then two more, in one turn
    let mut g = bare(V, Stage::Daylight);
    g.pawn = 3;
    g.items[SWORD][0] = 4;
    g.crafted[E][TEA] = 1;
    put(&mut g, E, 3, 1);
    for k in ["Bake Sale", "Cobbler", "Command Warren"] {
        give(&mut g, kind(k, RABBIT), HAND + V as u8);
    }
    g.settle();
    g.step(AID + kind("Bake Sale", RABBIT)).unwrap();
    assert!(is(&g, ITEM + 4 * TEA) && is(&g, DONE));
    g.step(ITEM + 4 * TEA).unwrap();
    assert_eq!((g.relation[E], g.vp[V], g.up(TEA)), (1, 1, 1));
    g.step(AID + kind("Cobbler", RABBIT)).unwrap();
    g.step(ITEM + 4 * SWORD).unwrap();
    assert_eq!((g.relation[E], g.vp[V]), (1, 1));
    g.step(AID + kind("Command Warren", RABBIT)).unwrap();
    g.step(ITEM + 4 * SWORD).unwrap();
    assert_eq!((g.relation[E], g.vp[V], g.hand(E)), (2, 3, 3));
}

#[test]
fn dominance() {
    let mut g = bare(M, Stage::Daylight);
    let c = give(&mut g, kind("Dominance", RABBIT), HAND + M as u8);
    g.vp[M] = 9;
    put(&mut g, M, 0, 1);
    g.settle();
    assert!(!is(&g, CRAFT + kind("Dominance", RABBIT)));
    g.vp[M] = 10;
    g.legal.clear();
    g.settle();
    g.step(CRAFT + kind("Dominance", RABBIT)).unwrap();
    assert!(g.dominance[M] == RABBIT as u8 && g.loc[c] == PLAY && !g.scoring(M));
    g.score(M, 25);
    assert!(!g.over && g.vp[M] == 10);
    for c in [1, 3, 8] {
        put(&mut g, M, c, 1);
    }
    (g.turn, g.stage) = (V as u8, Stage::End);
    g.settle();
    assert!(g.over && g.winners == 1);

    // the Vagabond joins whoever has the fewest points, and wins with them
    let mut g = bare(V, Stage::Daylight);
    g.pawn = 3;
    g.vp = [5, 12, 4, 10];
    g.relation[A] = 4;
    let c = give(&mut g, kind("Dominance", FOX), HAND + V as u8);
    g.settle();
    g.step(CRAFT + kind("Dominance", FOX)).unwrap();
    assert!(g.coalition == A as u8 && g.relation[A] == 0 && g.loc[c] == PLAY + V as u8 && !g.enemies(A, V));
    g.score(A, 26);
    assert!(g.over && g.winners == 1 << A | 1 << V);
    let r = g.rewards(0.01, 20.0);
    assert!(r[3] > 0.5 && r[2] > 0.5 && r[0] < -0.5);
}

/// After dealing the hidden cards anew, what a player knows is the same.
#[test]
fn hidden_cards() {
    let mut rng = Rng(77);
    let mut moved = 0;
    for i in 0..400 {
        let mut g = State::deal(i, 0, 4, &[0, 1, 2, 3], 300);
        while !g.over {
            if rng.below(12) == 0 {
                let p = rng.below(4);
                let mut x = g.clone();
                x.redeal(p, Rng(rng.next()));
                check(&x);
                moved += (x.loc != g.loc) as i32;
                assert!((x.who, x.stage, &x.frames) == (g.who, g.stage, &g.frames));
                assert!(p != g.who as usize || x.legal == g.legal);
                let again = x.legal.clone();
                x.settle();
                assert_eq!(x.legal, again);
                assert!((0..DECK).all(|c| (g.known[p] >> c & 1 == 0 && g.loc[c] != HAND + p as u8) || g.loc[c] == x.loc[c]));
                for _ in 0..12 {
                    if !x.over {
                        let a = crate::bots::act(0, &x, &mut rng);
                        x.step(a).unwrap();
                        check(&x);
                    }
                }
            }
            let a = crate::bots::act((i % 2) as usize, &g, &mut rng);
            g.step(a).unwrap();
        }
    }
    assert!(moved > 300);
}

#[test]
fn seats() {
    let mut seen = std::collections::HashSet::new();
    for i in 0..300 {
        let g = State::deal(i, 0, 3, &[A as u8], 99);
        assert!(g.order[0] == A as u8 && g.plays(M) && g.plays(E) != g.plays(V));
        seen.insert((g.order, g.seat[g.turn as usize]));
    }
    assert_eq!(seen.len(), 4 * 3);
    let g = State::deal(1, 0, 4, &[NONE, V as u8, NONE, M as u8], 99);
    assert!(g.order[1] == V as u8 && g.order[3] == M as u8 && (0..4).all(|f| g.plays(f)));
}
