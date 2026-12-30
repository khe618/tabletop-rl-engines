//! The boards, compiled in from each game's `data/map.json`, their rules and the actions.

use std::sync::LazyLock;

use serde_json::Value;

pub const N_COLORS: usize = 8;
pub const LOCO: usize = N_COLORS;
pub const N_CARDS: usize = N_COLORS + 1;
/// The color of a route that takes any: the same number as the locomotive's.
pub const GREY: usize = N_COLORS;
/// The most of any board.
pub const MAX_CITIES: usize = 39;
pub const MAX_ROUTES: usize = 108;
pub const MAX_TICKETS: usize = 58;
/// The most tickets offered at once.
pub const MAX_OFFER: usize = 5;
const COLORS: [&str; N_COLORS] = ["red", "orange", "yellow", "green", "blue", "pink", "white", "black"];

// ---- actions: the same numbers as in Python. After the ways to build come, with `Rules::nordic`,
// `Map::pay` (+ card: one of the cards that stand in for others), `Map::decline` and `Map::extra`
// (+ locomotives: pay for a tunnel's extra spaces).
pub const DRAW_DECK: usize = 0;
pub const DRAW_OPEN: usize = 1;
pub const DRAW_TICKETS: usize = DRAW_OPEN + N_CARDS;
pub const PASS: usize = DRAW_TICKETS + 1;
pub const KEEP: usize = PASS + 1;
/// The cards turned over for a tunnel.
pub const TUNNEL_CARDS: usize = 3;

pub struct Route {
    pub a: usize,
    pub b: usize,
    pub len: u8,
    pub color: usize,
    /// The other track of a double route.
    pub twin: Option<usize>,
    /// Spaces of a ferry that need a locomotive.
    pub ferry: u8,
    pub tunnel: bool,
    /// How many cards of any kind stand in for one, where that is allowed: 0 if it isn't.
    pub swap: u8,
}

pub struct Ticket {
    pub a: usize,
    pub b: usize,
    pub points: u8,
}

/// A way to pay for a route: only locomotives if `color` is `LOCO`. `swaps` spaces are paid
/// with `Route::swap` cards each, chosen afterwards.
pub struct Build {
    pub route: usize,
    pub color: usize,
    pub locos: u8,
    pub real: u8,
    pub swaps: u8,
}

/// What differs between the games.
pub struct Rules {
    /// The Python package, which also starts the seed's text.
    pub game: &'static str,
    pub players: (usize, usize),
    pub trains: u8,
    /// Tickets offered at the start; later it is three.
    pub deal: usize,
    /// Both tracks of a double route are open from this many players on.
    pub both_from: usize,
    /// Points for the longest path.
    pub path_bonus: i32,
    /// Points for the most finished tickets.
    pub ticket_bonus: i32,
    /// Points for tickets joined by two separate ways (`TOUR_POINTS`).
    pub tours: bool,
    /// Locomotives only for ferries and tunnels, but as many as you like; three cards of any kind for
    /// one space of a ferry; tunnels; refused tickets leave the game.
    pub nordic: bool,
}

pub struct Map {
    pub rules: Rules,
    pub cities: usize,
    pub routes: Vec<Route>,
    pub tickets: Vec<Ticket>,
    pub builds: Vec<Build>,
    /// Per city, its routes and where they lead.
    pub ends: Vec<Vec<(usize, usize)>>,
    /// The first way to build.
    pub build: usize,
    /// Tickets of games begun before a mistake in them was found, which stand in for others here.
    pub old_tickets: Vec<u8>,
}

impl Map {
    /// A ticket's number for the site, where the old tickets come after all others.
    pub fn shown(&self, c: u8) -> usize {
        self.old_tickets.iter().position(|&x| x == c).map_or(c as usize, |i| self.tickets.len() + i)
    }

    /// After the last way to build.
    pub fn pay(&self) -> usize {
        self.build + self.builds.len()
    }

    pub fn decline(&self) -> usize {
        self.pay() + N_CARDS
    }

    pub fn extra(&self) -> usize {
        self.decline() + 1
    }

    pub fn n_actions(&self) -> usize {
        if self.rules.nordic { self.extra() + TUNNEL_CARDS + 1 } else { self.pay() }
    }
}

/// Every way to pay for route `i`.
fn payments(i: usize, r: &Route, nordic: bool, out: &mut Vec<Build>) {
    let mut add = |color, real, locos| out.push(Build { route: i, color, locos, real, swaps: r.len - real - locos });
    let colors = if r.color == GREY { 0..N_COLORS } else { r.color..r.color + 1 };
    if !nordic || r.tunnel {
        for color in colors {
            (r.ferry..r.len).for_each(|locos| add(color, r.len - locos, locos));
        }
        add(LOCO, 0, r.len);
        return;
    }
    let most = if r.ferry > 0 { r.len } else { 0 }; // locomotives
    for color in colors {
        for real in (1..=r.len - r.ferry).rev().filter(|&n| r.swap > 0 || n == r.len) {
            (0..=most.min(r.len - real)).for_each(|locos| add(color, real, locos));
        }
    }
    if r.swap > 0 {
        (0..=most).for_each(|locos| add(LOCO, 0, locos));
    }
}

/// `old`: with the `old_tickets` of the file in place of the right ones.
fn load(rules: Rules, text: &str, old: bool) -> Map {
    let v: Value = serde_json::from_str(text).unwrap();
    let list = |k: &str| v[k].as_array().unwrap();
    let int = |x: &Value| x.as_u64().unwrap() as u8;
    let city = |x: &Value| list("cities").iter().position(|c| c["name"] == *x).unwrap();
    let cities = list("cities").len();
    let mut routes: Vec<Route> = list("routes").iter().map(|r| {
        let ferry = r["ferry"].as_u64().unwrap_or(0) as u8;
        Route {
            a: city(&r["a"]),
            b: city(&r["b"]),
            len: int(&r["length"]),
            color: r["color"].as_str().map_or(GREY, |c| COLORS.iter().position(|x| *x == c).unwrap()),
            twin: None,
            ferry,
            tunnel: r["tunnel"] == true,
            swap: r["swap"].as_u64().unwrap_or(if ferry > 0 && rules.nordic { 3 } else { 0 }) as u8,
        }
    }).collect();
    let ends_of = |r: &Route| (r.a.min(r.b), r.a.max(r.b));
    for i in 0..routes.len() {
        routes[i].twin = (0..routes.len()).find(|&j| j != i && ends_of(&routes[j]) == ends_of(&routes[i]));
    }
    let ticket = |t: &Value| Ticket { a: city(&t["a"]), b: city(&t["b"]), points: int(&t["points"]) };
    let mut tickets: Vec<Ticket> = list("tickets").iter().map(ticket).collect();
    let mut old_tickets = Vec::new();
    for t in v["old_tickets"].as_array().into_iter().flatten().filter(|_| old) {
        old_tickets.push(int(&t["id"]));
        tickets[int(&t["id"]) as usize] = ticket(t);
    }
    assert!(cities <= MAX_CITIES && routes.len() <= MAX_ROUTES && tickets.len() <= MAX_TICKETS && rules.deal <= MAX_OFFER);
    let (mut builds, mut ends) = (Vec::new(), vec![Vec::new(); cities]);
    for (i, r) in routes.iter().enumerate() {
        payments(i, r, rules.nordic, &mut builds);
        ends[r.a].push((i, r.b));
        ends[r.b].push((i, r.a));
    }
    Map { build: KEEP + (1 << rules.deal) - 1, rules, cities, routes, tickets, builds, ends, old_tickets }
}

static USA: LazyLock<Map> = LazyLock::new(|| load(
    Rules { game: "ticket_to_ride", players: (2, 5), trains: 45, deal: 3, both_from: 4, path_bonus: 10, ticket_bonus: 0,
            tours: false, nordic: false },
    include_str!("../data/ticket_to_ride.json"), false));

static NORDIC: LazyLock<Map> = LazyLock::new(|| load(
    Rules { game: "ticket_to_ride_nordic", players: (2, 3), trains: 40, deal: 5, both_from: 3, path_bonus: 0, ticket_bonus: 10,
            tours: false, nordic: true },
    include_str!("../data/ticket_to_ride_nordic.json"), false));

fn india(old: bool) -> Map {
    let rules = Rules { game: "ticket_to_ride_india", players: (2, 4), trains: 45, deal: 4, both_from: 4, path_bonus: 10, ticket_bonus: 0,
            tours: true, nordic: false };
    load(rules, include_str!("../data/ticket_to_ride_india.json"), old)
}

static INDIA: LazyLock<Map> = LazyLock::new(|| india(false));
/// Until 2026-12-30 one ticket was wrong. Games begun before are played on with it.
static OLD_INDIA: LazyLock<Map> = LazyLock::new(|| india(true));

pub fn maps() -> [&'static Map; 3] {
    [&USA, &NORDIC, &INDIA]
}

/// `old_tickets`: for a game begun before its tickets were put right.
pub fn map_of(game: &str, old_tickets: bool) -> Option<&'static Map> {
    if old_tickets {
        return (game == INDIA.rules.game).then_some(&*OLD_INDIA);
    }
    maps().into_iter().find(|m| m.rules.game == game)
}
