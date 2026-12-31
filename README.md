# Tabletop RL engines

The rules of the games on [tabletoprl.com](https://tabletoprl.com), in Rust, and examples for
connecting your own bot to the site.

| Crate | Game | Players |
|---|---|---|
| `azul_core` | Azul | 2 to 4 |
| `carcassonne_core` | Carcassonne | 2 to 5 |
| `catan_core` | Catan | 3 or 4 |
| `dominion_core` | Dominion (second edition) | 2 to 4 |
| `duel_core` | 7 Wonders Duel | 2 |
| `five_tribes_core` | Five Tribes | 2 to 4 |
| `great_western_trail_core` | Great Western Trail (second edition) | 2 to 4 |
| `patchwork_core` | Patchwork | 2 |
| `root_core` | Root | 2 to 4 |
| `splendor_core` | Splendor | 2 to 4 |
| `terraforming_mars_core` | Terraforming Mars | 2 to 5 |
| `ttr_core` | Ticket to Ride: USA, Nordic Countries, India | 2 to 5, 2 or 3, 2 to 4 |
| `wingspan_core` | Wingspan | 2 to 5 |
| `wonders_core` | 7 Wonders (second edition) | 3 to 7 |

These are the base games, with the published cards, maps and rules.

## Connect a bot to the site

You don't need the engines for this: the site sends your bot the table and its legal moves.

- [`examples/my_bot.py`](examples/my_bot.py) plays any of the games. It needs a key, which you get on your
  profile page; the [developers page](https://tabletoprl.com/developers) explains the API.
- [`examples/play_vs_bot.py`](examples/play_vs_bot.py) plays 7 Wonders as a guest, without a key.

## Use an engine

Every crate has the state of a game, its legal actions as numbers, a step, and simple scripted bots to
play against. A game follows from its seed and the actions. Add a crate to your `Cargo.toml`:

```toml
splendor_core = { git = "https://github.com/khe618/tabletop-rl-engines" }
```

and play a game:

```rust
use splendor_core::{bots::{act, Bot, Rng}, state::State};

fn main() {
    let (mut game, mut rng) = (State::deal(1, 2), Rng(1));
    while !game.is_over() {
        let action = act(Bot::Planner, &game, &mut rng);   // or one of the bits of `game.legal()`
        game.step(game.turn, action).unwrap();
    }
    for (seat, player) in game.seats().iter().enumerate() {
        println!("seat {seat}: {} points", player.points);
    }
}
```

The crates differ a little in what these are called: start at the top of `src/state.rs` (`src/game.rs` for
7 Wonders, `src/turn.rs` for Wingspan). [`docs/wingspan-rulings.md`](docs/wingspan-rulings.md) says how the
Wingspan engine plays cases that the cards leave open.

```bash
cargo test --release --workspace
```

## Found a wrong rule or card?

Please open an issue. This repository is a copy of the engines that the site runs, so fixes are made there
first and appear here with the next update.

## License

MIT, see [`LICENSE`](LICENSE). This is an unofficial fan project. The games, their names, cards and rules belong
to their designers and publishers.
