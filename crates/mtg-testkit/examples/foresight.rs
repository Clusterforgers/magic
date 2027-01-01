//! How far a position tells who wins, and how far the evaluation reads it: `cargo run --release -p mtg-testkit --example
//! foresight -- <duel|pod|cpod|precon|duels|tables> <games> <first seed> <threads> <worlds>`. Normal bots play seeded games and leave
//! positions of one seat, `KEEP` a game (3); Normal bots play each on to the end from `worlds` redealt worlds, which
//! hold what the seat knows. Half the worlds name a winner that the others then check: how often that holds is the
//! ceiling of any evaluation. `SHOW=n` prints `n` positions whose standings name a winner the worlds do not.
//!
//! `GIFTS=1` hands every player of each world something drawn by lot before it is played on (a card, a land, life, a
//! creature) and prints what each does to the chance to win: what it is worth, whatever else goes with holding it.
//!
//! `VERSUS=<config>/<config>/...` reads the same positions by each of these bots' evaluations (`config`) and prints how
//! well the seat's own number tells the share of the worlds it wins, beside the bots' own: the log loss of the chance that
//! suits each best, and how often the better half of the numbers goes with the better half of the chances.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::manual::{CustomToken, ManualAction, ManualToken};
use mtg_engine::manual_grant::ManualKeyword;
use mtg_engine::turn::Step;
use mtg_engine::{Decision, Engine, GameResult, GameSetup};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::eval::{Weights, evaluate, terms};
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::{Level, SeatBrain, Seen, brain};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::commander_cards::commander_fuzz_setup;
use mtg_testkit::harness::{PlayOptions, play_brains};
use mtg_testkit::sense::decks::{Mode, table};

#[allow(dead_code)]
mod config;
#[allow(dead_code)]
#[path = "precons/mod.rs"]
mod precons;

/// What a world may hand a player.
const GIFTS: [&str; 7] = [
    "nothing",
    "a card",
    "a land",
    "five life",
    "a 2/2",
    "a 4/4",
    "a 2/2 flyer",
];

/// A position of a game as one seat sees it.
struct Position {
    engine: Engine,
    seat: PlayerId,
}

/// A bot that leaves a position of a seat drawn by lot at the start of a main phase, before or after combat.
struct Sampler {
    inner: Box<dyn SeatBrain>,
    seed: u64,
    last: (u32, bool),
    seats: usize,
    out: Arc<Mutex<Vec<Position>>>,
}

fn mix(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl SeatBrain for Sampler {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        if let Some(engine) = table
            && matches!(decision.kind, DecisionKind::Priority(_))
        {
            let state = engine.state();
            let (turn, step) = (state.turn().number(), state.turn().step());
            let late = step == Step::Main2;
            if self.last != (turn, late)
                && matches!(step, Step::Main1 | Step::Main2)
                && state.stack().is_empty()
                && state.is_active(decision.player)
            {
                self.last = (turn, late);
                let lot = mix(self.seed ^ (u64::from(turn) << 32) ^ (u64::from(late) << 60));
                let seat = PlayerId::from_index((lot >> 20) as usize % self.seats);
                if state.is_alive(seat) {
                    let engine = engine.clone();
                    self.out.lock().unwrap().push(Position { engine, seat });
                }
            }
        }
        self.inner.choose(decision, table)
    }
}

/// The game of `seed`, its decks drawn by lot.
fn setup(mode: &str, seed: u64, seats: usize) -> GameSetup {
    match mode {
        "duel" | "pod" => {
            let deck = |seat| mix(seed * 64 + seat as u64) as usize % Duel::ALL.len();
            let decks: Vec<Duel> = (0..seats).map(|seat| Duel::ALL[deck(seat)]).collect();
            duel_setup(&decks, seed, HouseRules::default()).unwrap()
        }
        "cpod" => commander_fuzz_setup(seats, seed).unwrap(),
        "duels" => table(Mode::Duel, seed).unwrap(),
        "tables" => table(Mode::Pod, seed).unwrap(),
        "precon" => {
            let decks = precons::seats(seed, seats);
            precons::pod(seed, decks.into_iter().map(precons::precon).collect())
        }
        other => panic!("unknown mode {other}"),
    }
}

/// `keep` positions of the game of `seed` between Normal bots, drawn by lot over the whole game.
fn positions(mode: &str, seed: u64, seats: usize, keep: usize) -> Vec<Position> {
    let left = Arc::new(Mutex::new(Vec::new()));
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
        .map(|seat| {
            Box::new(Sampler {
                inner: brain(Level::Normal, seed, PlayerId::from_index(seat), false),
                seed,
                last: (0, false),
                seats,
                out: Arc::clone(&left),
            }) as Box<dyn SeatBrain>
        })
        .collect();
    let options = PlayOptions {
        max_answers: 30_000,
        ..PlayOptions::default()
    };
    if play_brains(setup(mode, seed, seats), seed, options, &mut brains).is_err() {
        return Vec::new();
    }
    let mut met: Vec<(u64, Position)> = std::mem::take(&mut *left.lock().unwrap())
        .into_iter()
        .enumerate()
        .map(|(at, position)| (mix(seed * 1009 + at as u64), position))
        .collect();
    met.sort_by_key(|(lot, _)| *lot);
    met.into_iter().take(keep).map(|(_, at)| at).collect()
}

/// Each seat's share of the win when Normal bots play `engine` on.
fn play_on(mut engine: Engine, seats: usize, key: u64) -> Vec<f64> {
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
        .map(|seat| brain(Level::Normal, key, PlayerId::from_index(seat), false))
        .collect();
    for _ in 0..12_000 {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = brains[decision.player.index()].choose(&decision, Some(&engine));
        if apply_answer(&mut engine, &decision, answer).is_err() {
            break;
        }
    }
    match engine.result() {
        Some(GameResult::Winner(player)) => (0..seats)
            .map(|seat| f64::from(u8::from(seat == player.index())))
            .collect(),
        _ => vec![1.0 / seats as f64; seats],
    }
}

/// Hands `player` the gift `GIFTS[gift]`; whether it could.
fn give(engine: &mut Engine, player: PlayerId, gift: usize) -> bool {
    let creature = |size: i32, keywords: Vec<ManualKeyword>| ManualAction::CreateToken {
        token: ManualToken::Custom(Box::new(CustomToken {
            name: "Gift".to_owned(),
            colors: vec![Color::Green],
            types: vec![CardType::Creature],
            subtypes: vec!["Bear".to_owned()],
            power: Some(size),
            toughness: Some(size),
            keywords,
        })),
        count: 1,
    };
    let action = match GIFTS[gift] {
        "a card" => ManualAction::Draw { count: 1 },
        "a land" => {
            let bodies = Seen::new(engine.state(), player).bodies();
            let mut lands = bodies
                .iter()
                .filter(|body| body.controller == player && body.is_land() && !body.is_creature());
            let Some(land) = lands.next() else {
                return false;
            };
            ManualAction::CopyToken {
                object: land.id,
                count: 1,
            }
        }
        "five life" => ManualAction::Life { player, delta: 5 },
        "a 2/2" => creature(2, Vec::new()),
        "a 4/4" => creature(4, Vec::new()),
        "a 2/2 flyer" => creature(2, vec![ManualKeyword::Flying]),
        _ => return true,
    };
    engine.manual(player, &action).is_ok()
}

/// A position played on: what it says and how it went.
struct Row {
    game: u64,
    turn: u32,
    alive: Vec<usize>,
    standing: Vec<f64>,
    /// Each world's share of the win by seat.
    worlds: Vec<Vec<f64>>,
    /// What each world handed each seat.
    given: Vec<Vec<usize>>,
    table: String,
    /// The seat, and what the evaluation of each bot of `VERSUS` makes of its position, the bots' own first.
    seat: usize,
    read: Vec<f64>,
}

/// The knobs of the bots whose evaluations are compared, the bots' own first.
fn versus() -> Vec<(String, Knobs)> {
    let mut all = vec![("normal".to_owned(), Knobs::TUNED)];
    for name in std::env::var("VERSUS").unwrap_or_default().split('/') {
        if let Some(config) = config::named(name) {
            all.push((name.to_owned(), config.knobs));
        }
    }
    all
}

/// Plays `position` on from `worlds` redealt worlds, with a gift for each player when `gifts`.
fn read(position: &Position, seats: usize, seed: u64, worlds: u64, gifts: bool) -> Row {
    let seen = Seen::new(position.engine.state(), position.seat);
    let read = terms(&seen);
    let alive: Vec<usize> = seen.alive().iter().map(|player| player.index()).collect();
    let mut standing = vec![f64::MIN; seats];
    let mut others = read.others.iter();
    for seat in &alive {
        let team = if *seat == position.seat.index() {
            Some(&read.own)
        } else {
            others.next()
        };
        standing[*seat] = team.map_or(f64::MIN, |team| team.score(&Weights::NORMAL));
    }
    let mut row = Row {
        game: seed,
        turn: seen.turn().number(),
        table: told(&seen),
        alive,
        standing,
        worlds: Vec::new(),
        given: Vec::new(),
        seat: position.seat.index(),
        read: versus()
            .into_iter()
            .map(|(_, knobs)| with_knobs(knobs, || evaluate(&seen)))
            .collect(),
    };
    for world in 0..worlds {
        let key = mix(seed ^ (world << 40) ^ (u64::from(row.turn) << 20));
        let mut dealt = position.engine.clone();
        dealt.redeal(position.seat, key);
        let mut given = vec![0; seats];
        for seat in row.alive.iter().filter(|_| gifts) {
            let lot = mix(key ^ ((*seat as u64 + 1) << 50)) >> 24;
            let gift = lot as usize % GIFTS.len();
            if give(&mut dealt, PlayerId::from_index(*seat), gift) {
                given[*seat] = gift;
            }
        }
        row.given.push(given);
        row.worlds.push(play_on(dealt, seats, key));
    }
    row
}

/// The table as `seen`'s seat reads it: one line a player.
fn told(seen: &Seen<'_>) -> String {
    let bodies = seen.bodies();
    let mut text = String::new();
    for player in seen.alive() {
        let (mut lands, mut rest) = (0, Vec::new());
        for body in bodies.iter().filter(|body| body.controller == player) {
            let name = seen
                .card(body.id)
                .map_or("(face down)", |card| card.name.as_str());
            if body.is_land() && !body.is_creature() {
                lands += 1;
            } else if body.is_creature() {
                let tapped = if body.tapped { "T" } else { "" };
                let (power, toughness) = (body.power(), body.toughness());
                rest.push(format!("{name} {power}/{toughness}{tapped}"));
            } else {
                rest.push(name.to_owned());
            }
        }
        rest.sort();
        let hand = if player == seen.seat() {
            let names = seen.own_hand().iter().filter_map(|id| seen.card(*id));
            let names: Vec<&str> = names.map(|card| card.name.as_str()).collect();
            names.join(", ")
        } else {
            seen.hand_size(player).to_string()
        };
        let turn = if seen.is_active(player) { "*" } else { "" };
        text += &format!(
            "    seat {}{turn} life {} lands {lands} hand [{hand}]: {}\n",
            player.index(),
            seen.life(player),
            rest.join(", "),
        );
    }
    text
}

/// The living seat of `row` with the most of `values`.
fn best(values: &[f64], row: &Row) -> usize {
    let more = |a: usize, b: usize| if values[b] > values[a] { b } else { a };
    row.alive.iter().copied().reduce(more).unwrap_or(0)
}

/// Each seat's wins over `worlds`.
fn wins(worlds: &[Vec<f64>]) -> Vec<f64> {
    let seats = worlds.first().map_or(0, Vec::len);
    (0..seats)
        .map(|seat| worlds.iter().map(|world| world[seat]).sum())
        .collect()
}

/// `value` over `rows` in percent, with its 95% interval.
fn mean(rows: &[&Row], value: &dyn Fn(&Row) -> f64) -> String {
    let n = rows.len() as f64;
    let mean = rows.iter().map(|row| value(row)).sum::<f64>() / n;
    let spread: f64 = rows.iter().map(|row| (value(row) - mean).powi(2)).sum();
    format!("{:.1} ± {:.1}%", 100.0 * mean, 196.0 * spread.sqrt() / n)
}

/// Prints the ceiling and what the standing makes of it, by round.
fn ceiling(rows: &[Row], seats: usize) {
    for (from, to) in [
        (1, 2),
        (3, 4),
        (5, 6),
        (7, 9),
        (10, 14),
        (15, 999),
        (1, 999),
    ] {
        let some: Vec<&Row> = rows
            .iter()
            .filter(|row| {
                let round = (row.turn as usize - 1) / seats + 1;
                (from..=to).contains(&round) && row.alive.len() > 1 && row.worlds.len() > 1
            })
            .collect();
        if some.len() < 10 {
            continue;
        }
        let half = mean(&some, &|row| {
            let (a, b) = row.worlds.split_at(row.worlds.len() / 2);
            let ab = wins(b)[best(&wins(a), row)] / b.len() as f64;
            let ba = wins(a)[best(&wins(b), row)] / a.len() as f64;
            0.5 * (ab + ba)
        });
        let read = mean(&some, &|row| {
            wins(&row.worlds)[best(&row.standing, row)] / row.worlds.len() as f64
        });
        println!(
            "rounds {from} to {to}, {} positions: half the worlds name the winner of the others {half}, the standing {read}",
            some.len()
        );
    }
}

/// The loss of the chance `1 / (1 + exp(-(x - middle) / scale))` against the share `won`.
fn loss(x: f64, (middle, scale): (f64, f64), won: f64) -> f64 {
    let chance = (1.0 / (1.0 + (-(x - middle) / scale).exp())).clamp(0.005, 0.995);
    -won * chance.ln() - (1.0 - won) * (1.0 - chance).ln()
}

/// Prints how well each bot of [`versus`] reads the positions, beside the first.
fn compared(rows: &[Row]) {
    let rows: Vec<&Row> = rows
        .iter()
        .filter(|row| row.alive.contains(&row.seat) && row.alive.len() > 1)
        .collect();
    let won: Vec<f64> = rows
        .iter()
        .map(|row| wins(&row.worlds)[row.seat] / row.worlds.len() as f64)
        .collect();
    let mut first: Vec<f64> = Vec::new();
    for (nth, (name, _)) in versus().into_iter().enumerate() {
        let sum = |fit: (f64, f64)| -> f64 {
            let each = rows.iter().zip(&won);
            each.map(|(row, won)| loss(row.read[nth], fit, *won)).sum()
        };
        let mut fits: Vec<(f64, f64)> = Vec::new();
        for middle in -30..=30 {
            for scale in 2..=40 {
                fits.push((5.0 * f64::from(middle), 2.5 * f64::from(scale)));
            }
        }
        let fit = fits
            .into_iter()
            .min_by(|a, b| sum(*a).total_cmp(&sum(*b)))
            .unwrap();
        let each: Vec<f64> = rows
            .iter()
            .zip(&won)
            .map(|(row, won)| loss(row.read[nth], fit, *won))
            .collect();
        if nth == 0 {
            first.clone_from(&each);
        }
        let n = rows.len().max(1) as f64;
        // By game: the positions of one game go together.
        let mut games: std::collections::BTreeMap<u64, f64> = std::collections::BTreeMap::new();
        for (row, (now, was)) in rows.iter().zip(each.iter().zip(&first)) {
            *games.entry(row.game).or_default() += now - was;
        }
        let gain = games.values().sum::<f64>() / n;
        let spread: f64 = games.values().map(|sum| sum.powi(2)).sum();
        let moved = rows
            .iter()
            .filter(|row| (row.read[nth] - row.read[0]).abs() > 0.01)
            .count();
        println!(
            "{name}: log loss {:.4}, {:+.4} ± {:.4} beside the first, {moved} of {} positions read otherwise, fit {fit:?}",
            each.iter().sum::<f64>() / n,
            gain,
            1.96 * spread.sqrt() / n,
            rows.len()
        );
    }
}

/// Prints the `most` positions whose standings name a winner most surely that the worlds do not.
fn wrong(rows: &[Row], most: usize) {
    let mut found: Vec<(f64, &Row, usize)> = rows
        .iter()
        .filter(|row| row.alive.len() > 1 && !row.worlds.is_empty())
        .map(|row| {
            let named = best(&row.standing, row);
            let rest = row.alive.iter().filter(|seat| **seat != named);
            let second = rest
                .map(|seat| row.standing[*seat])
                .fold(f64::MIN, f64::max);
            let won = wins(&row.worlds)[named] / row.worlds.len() as f64;
            let lead = row.standing[named] - second;
            (lead * (1.0 / row.alive.len() as f64 - won), row, named)
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, row, named) in found.into_iter().take(most) {
        let (game, turn, won) = (row.game, row.turn, wins(&row.worlds));
        println!(
            "game {game} turn {turn}: {:.0?} name seat {named}; the worlds are won {won:?}\n{}",
            row.standing, row.table
        );
    }
}

/// The solution of `a x = b` for each column of `b`, by elimination.
fn solved(mut a: Vec<Vec<f64>>, mut b: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let n = a.len();
    for at in 0..n {
        let pivot = (at..n)
            .max_by(|x, y| a[*x][at].abs().total_cmp(&a[*y][at].abs()))
            .unwrap();
        a.swap(at, pivot);
        b.swap(at, pivot);
        let by = a[at][at];
        a[at].iter_mut().chain(&mut b[at]).for_each(|v| *v /= by);
        for row in (0..n).filter(|row| *row != at) {
            let by = a[row][at];
            for (columns, rest) in [(n, &mut a), (b[at].len(), &mut b)] {
                for column in 0..columns {
                    let take = by * rest[at][column];
                    rest[row][column] -= take;
                }
            }
        }
    }
    b
}

/// Prints what each gift adds to a player's chance to win: the least squares of the wins on the gifts within each seat
/// of each position, with 95% intervals over games.
fn worth(rows: &[Row]) {
    let n = GIFTS.len() - 1;
    let mut samples: Vec<(u64, Vec<f64>, f64)> = Vec::new();
    for row in rows.iter().filter(|row| row.alive.len() > 1) {
        let worlds = row.worlds.len() as f64;
        for seat in &row.alive {
            let won = wins(&row.worlds)[*seat] / worlds;
            let share = |gift: usize| {
                let given = row.given.iter().filter(|given| given[*seat] == gift);
                given.count() as f64 / worlds
            };
            let shares: Vec<f64> = (1..=n).map(share).collect();
            for (world, given) in row.worlds.iter().zip(&row.given) {
                let had = |gift: usize| f64::from(u8::from(given[*seat] == gift + 1));
                let gifts = (0..n).map(|gift| had(gift) - shares[gift]).collect();
                samples.push((row.game, gifts, world[*seat] - won));
            }
        }
    }
    let mut a = vec![vec![0.0; n]; n];
    let mut b = vec![vec![0.0]; n];
    for (_, x, y) in &samples {
        for i in 0..n {
            b[i][0] += x[i] * y;
            (0..n).for_each(|j| a[i][j] += x[i] * x[j]);
        }
    }
    let unit = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    let (worth, inverse) = (solved(a.clone(), b), solved(a, unit));
    let mut games: std::collections::BTreeMap<u64, Vec<f64>> = std::collections::BTreeMap::new();
    for (game, x, y) in &samples {
        let left = y - x.iter().zip(&worth).map(|(x, w)| x * w[0]).sum::<f64>();
        let sum = games.entry(*game).or_insert_with(|| vec![0.0; n]);
        sum.iter_mut().zip(x).for_each(|(sum, x)| *sum += x * left);
    }
    for gift in 0..n {
        let moved =
            |sum: &Vec<f64>| -> f64 { sum.iter().zip(&inverse[gift]).map(|(s, i)| s * i).sum() };
        let spread: f64 = games.values().map(|sum| moved(sum).powi(2)).sum();
        println!(
            "{} is worth {:+.1} ± {:.1} points of a hundred",
            GIFTS[gift + 1],
            100.0 * worth[gift][0],
            196.0 * spread.sqrt()
        );
    }
}

fn number(name: &str) -> Option<usize> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args[0].as_str();
    let of = |at: usize| -> u64 { args[at].parse().unwrap() };
    let (games, first, threads, worlds) = (of(1), of(2), of(3), of(4));
    let seats = if mode.starts_with("duel") { 2 } else { 4 };
    let (keep, gifts) = (number("KEEP").unwrap_or(3), number("GIFTS").is_some());
    let next = AtomicU64::new(0);
    let rows: Mutex<Vec<Row>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    for position in positions(mode, seed, seats, keep) {
                        let row = read(&position, seats, seed, worlds, gifts);
                        let mut rows = rows.lock().unwrap();
                        rows.push(row);
                        if rows.len().is_multiple_of(100) {
                            println!("{} positions", rows.len());
                        }
                    }
                }
            });
        }
    });
    let rows = rows.into_inner().unwrap();
    if gifts {
        worth(&rows);
    } else {
        ceiling(&rows, seats);
        compared(&rows);
        wrong(&rows, number("SHOW").unwrap_or(0));
    }
}
