//! Whole games between bots of every kind, for the engines without tests of their own: there is
//! always something to do, every game ends, and nothing gets lost on the way.
#![cfg(test)]

#[test]
fn splendor() {
    use splendor_core::{bots::{act, Bot, Rng, BOT_NAMES}, state::{has, State}};
    for seed in 0..600 {
        let n = 2 + seed as usize % 3;
        let (mut s, mut rng) = (State::deal(seed, n), Rng(seed));
        let gems = |s: &State| -> Vec<u8> {
            (0..s.bank.len()).map(|c| s.bank[c] + s.seats().iter().map(|q| q.tokens[c]).sum::<u8>()).collect()
        };
        let start = gems(&s);
        while !s.is_over() {
            let p = s.turn;
            let a = act(Bot::parse(BOT_NAMES[(seed as usize / 3 + p) % 3]).unwrap(), &s, &mut rng);
            assert!(has(s.legal(), a));
            s.step(p, a).unwrap();
            if s.paying.is_none() {
                assert_eq!(gems(&s), start);
            }
        }
        assert!(s.seats().iter().all(|q| q.total() <= 10));
    }
}

#[test]
fn ticket_to_ride() {
    use ttr_core::{bots::{act, Bot, BOT_NAMES}, data::maps, rng::Rng, state::{State, ALL_CARDS, NOBODY}};
    for map in maps() {
        let (least, most) = (map.rules.players.0 as usize, map.rules.players.1 as usize);
        for seed in 0..120u64 {
            let n = least + seed as usize % (most - least + 1);
            let (mut s, mut rng) = (State::deal(map, seed, n), Rng(seed));
            let mut choose = |s: &State, p: usize| {
                let mut m = vec![false; map.n_actions()];
                s.legal(p, &mut m);
                let legal = m.clone();
                let a = act(Bot::parse(BOT_NAMES[(seed as usize / 4 + p) % 3]).unwrap(), s, p, &mut m, &mut rng);
                assert!(legal[a]);
                a
            };
            let first: Vec<usize> = (0..n).map(|p| choose(&s, p)).collect();
            s.setup(&first);
            while !s.is_over() {
                let a = choose(&s, s.turn);
                s.play(a);
                if s.pending.is_none() {
                    let held = s.seats().iter().flat_map(|q| q.hand).chain(s.discard).map(usize::from).sum::<usize>();
                    assert_eq!(held + s.deck.iter().count() + s.market.iter().count(), ALL_CARDS);
                }
            }
            for (p, q) in s.seats().iter().enumerate() {
                let laid = map.routes.iter().zip(s.owner).filter(|(_, o)| *o != NOBODY && *o as usize == p);
                assert_eq!(laid.map(|(r, _)| r.len).sum::<u8>() + q.trains, map.rules.trains);
            }
        }
    }
}

#[test]
fn seven_wonders() {
    use wonders_core::{bots::{act, Bot, Scratch, BOT_NAMES}, game::Game, rng::Rng};
    for seed in 0..500u64 {
        let n = 3 + seed as usize % 5;
        let mut g = Game::new(seed, n, None, None).unwrap();
        let (mut rng, mut scratch) = (Rng::new(seed), Scratch::default());
        while !g.is_terminal() {
            let acts: Vec<(usize, usize)> = g.players.iter().map(|&p| {
                let p = p as usize;
                let bot = Bot::parse(BOT_NAMES[(seed as usize / 5 + p) % BOT_NAMES.len()]).unwrap();
                let a = act(bot, &g, p, &mut rng, &mut scratch).action;
                assert!(g.legal_indices(p).contains(&(a as u16)));
                (p, a)
            }).collect();
            g.step(&acts).unwrap();
            assert!(g.coins.iter().all(|&c| c >= 0));
        }
        assert_eq!(g.age, 3);
        assert!(g.cities.iter().all(|c| c.len() <= 21));
        assert_eq!(g.score().len(), n);
    }
}
