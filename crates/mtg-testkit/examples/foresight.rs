//! How well a position tells who wins, and how well the evaluation reads it: `cargo run --release -p mtg-testkit
//! --example foresight -- <duel|pduel|pod|cpod|precon> <games> <first seed> <threads> <worlds>`. Normal bots play seeded games
//! and leave positions of one seat, `KEEP` a game (3); Normal bots play each on to the end from `worlds` redealt worlds.
//! Half the worlds name a winner that the others and the game itself then check: how often that holds is the ceiling
//! of any evaluation at that seat, since the redealt worlds hold what the seat knows. `OUT=<file>` writes one line a
//! position with every player's numbers (`brain::outlook`) and wins, for fitting. `WORLDS=0` keeps the game's result
//! alone; `LEVEL=hard` plays the games with paced Hard bots, `LEVEL=quick` with the policy of the searches' rollouts,
//! and `PLAY=quick` the worlds.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::{Decision, Engine, GameResult};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::deep::rollout_settings;
use mtg_testkit::brain::eval::{Weights, evaluate, terms};
use mtg_testkit::brain::outlook::{Reading, readings};
use mtg_testkit::brain::{Horizon, Level, Search, SeatBrain, Seen, brain, paced_brain};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::harness::{PlayOptions, play_brains};

#[allow(dead_code)]
#[path = "precons/mod.rs"]
mod precons;

/// A position of a game as one seat sees it.
struct Position {
    engine: Engine,
    seat: PlayerId,
    turn: u32,
    /// Whether the combat of the turn is over.
    late: bool,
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
                    self.out.lock().unwrap().push(Position {
                        engine: engine.clone(),
                        seat,
                        turn,
                        late,
                    });
                }
            }
        }
        self.inner.choose(decision, table)
    }
}

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Which of `decks` sit at the table of `seed`: drawn from three in four of them with `HOLD=train`, from the rest with
/// `HOLD=test`, so a fit is tried on decks it never saw.
fn dealt(seed: u64, decks: usize, seats: usize) -> Vec<usize> {
    let hold = std::env::var("HOLD").unwrap_or_default();
    let mut pool: Vec<(u64, usize)> = (0..decks)
        .filter(|deck| match hold.as_str() {
            "train" => deck % 4 != 3,
            "test" => deck % 4 == 3 || decks < 8 && deck % 4 == 0,
            _ => true,
        })
        .map(|deck| (mix(seed * 512 + deck as u64), deck))
        .collect();
    pool.sort_unstable();
    (0..seats)
        .map(|seat| {
            if decks < 8 {
                // The duel decks are few: a deck may meet itself.
                pool[(mix(seed * 64 + seat as u64) % pool.len() as u64) as usize].1
            } else {
                pool[seat].1
            }
        })
        .collect()
}

/// Plays `engine` on past the combat of the next turn as the searches' rollouts play, every seat alike.
fn step_on(search: &mut Search, engine: Engine) -> Option<Engine> {
    let decision = engine.decision()?.clone();
    let answer = search.quick(&engine, &decision);
    search
        .play_out(engine, answer, Horizon::Turns(1))
        .map(|(_, after)| after)
}

/// The rollout policy of the searches for `key`.
fn quick(key: u64) -> Search {
    let settings = rollout_settings(Weights::NORMAL);
    Search::new(PlayerId::from_index(0), settings, key).judged(true)
}

/// Each seat's share of the win when Normal bots play `engine` on, or with `PLAY=quick` the rollout policy.
fn play_on(mut engine: Engine, seats: usize, key: u64) -> Vec<f64> {
    if std::env::var("PLAY").is_ok_and(|play| play == "quick") {
        let mut search = quick(key);
        for _ in 0..400 {
            if engine.result().is_some() {
                break;
            }
            let Some(after) = step_on(&mut search, engine.clone()) else {
                break;
            };
            engine = after;
        }
        return shares(engine.result().as_ref(), seats);
    }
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
    shares(engine.result().as_ref(), seats)
}

fn shares(result: Option<&GameResult>, seats: usize) -> Vec<f64> {
    match result {
        Some(GameResult::Winner(player)) => (0..seats)
            .map(|seat| f64::from(u8::from(seat == player.index())))
            .collect(),
        _ => vec![1.0 / seats as f64; seats],
    }
}

/// A finished position: what it says and how it went.
struct Row {
    game: u64,
    decks: String,
    turn: u32,
    late: bool,
    seat: usize,
    base: f64,
    standing: Vec<f64>,
    players: Vec<(PlayerId, Reading)>,
    result: Vec<f64>,
    worlds: Vec<Vec<f64>>,
    /// The table in words, with `SHOW`.
    table: String,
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
                rest.push(format!(
                    "{name} {}/{}{tapped}",
                    body.power(),
                    body.toughness()
                ));
            } else {
                rest.push(name.to_owned());
            }
        }
        rest.sort();
        let hand = if player == seen.seat() {
            let names = seen.own_hand().iter().filter_map(|id| seen.card(*id));
            names
                .map(|card| card.name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            seen.hand_size(player).to_string()
        };
        text += &format!(
            "    seat {}{}{} life {} lands {lands} hand [{hand}]: {}\n",
            player.index(),
            if player == seen.seat() {
                " (reads)"
            } else {
                ""
            },
            if seen.is_active(player) {
                " (its turn)"
            } else {
                ""
            },
            seen.life(player),
            rest.join(", "),
        );
    }
    text
}

fn best(values: &[f64], alive: &[usize]) -> usize {
    alive
        .iter()
        .copied()
        .reduce(|a, b| if values[b] > values[a] { b } else { a })
        .unwrap_or(0)
}

/// Plays a game with Normal or paced Hard bots, which leave their positions in `left`.
fn bot_game(
    setup: mtg_engine::GameSetup,
    seed: u64,
    seats: usize,
    hard: bool,
    left: &Arc<Mutex<Vec<Position>>>,
) -> Option<GameResult> {
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
        .map(|seat| {
            let player = PlayerId::from_index(seat);
            Box::new(Sampler {
                inner: if hard {
                    paced_brain(Level::Hard, seed, player)
                } else {
                    brain(Level::Normal, seed, player, false)
                },
                seed,
                last: (0, false),
                seats,
                out: Arc::clone(left),
            }) as Box<dyn SeatBrain>
        })
        .collect();
    let options = PlayOptions {
        max_answers: 30_000,
        ..PlayOptions::default()
    };
    let outcome = play_brains(setup, seed, options, &mut brains).ok()?;
    Some(outcome.result)
}

/// Plays a game with the rollout policy, leaving a position after the combat of every turn.
fn quick_game(
    setup: mtg_engine::GameSetup,
    seed: u64,
    seats: usize,
    left: &Arc<Mutex<Vec<Position>>>,
) -> Option<GameResult> {
    let mut engine = Engine::new(setup).ok()?;
    let mut search = quick(seed);
    for _ in 0..400 {
        if engine.result().is_some() {
            break;
        }
        engine = step_on(&mut search, engine)?;
        let turn = engine.state().turn().number();
        let lot = mix(seed ^ (u64::from(turn) << 32)) >> 20;
        let seat = PlayerId::from_index(lot as usize % seats);
        if engine.result().is_none() && engine.state().is_alive(seat) {
            left.lock().unwrap().push(Position {
                engine: engine.clone(),
                seat,
                turn,
                late: true,
            });
        }
    }
    engine.result()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args[0].clone();
    let games: u64 = args[1].parse().unwrap();
    let first: u64 = args[2].parse().unwrap();
    let threads: usize = args[3].parse().unwrap();
    let worlds: u64 = args[4].parse().unwrap();
    let keep = number("KEEP", 3) as usize;
    let level = std::env::var("LEVEL").unwrap_or_default();
    let seats = if mode.ends_with("duel") { 2 } else { 4 };
    let out = std::env::var("OUT").ok().map(|path| {
        Mutex::new(std::io::BufWriter::new(
            std::fs::File::create(path).unwrap(),
        ))
    });
    let show = std::env::var("SHOW").is_ok();
    let next = AtomicU64::new(0);
    let rows: Mutex<Vec<Row>> = Mutex::default();
    let started = std::time::Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let game = next.fetch_add(1, Ordering::SeqCst);
                    if game >= games {
                        break;
                    }
                    let seed = first + game;
                    let (setup, decks) = match mode.as_str() {
                        "duel" | "pod" => {
                            let decks: Vec<Duel> = dealt(seed, Duel::ALL.len(), seats)
                                .into_iter()
                                .map(|at| Duel::ALL[at])
                                .collect();
                            let setup = duel_setup(&decks, seed, HouseRules::default()).unwrap();
                            (setup, format!("{decks:?}").replace(' ', ""))
                        }
                        "cpod" => (
                            mtg_testkit::commander_cards::commander_fuzz_setup(4, seed).unwrap(),
                            "random".into(),
                        ),
                        "precon" | "pduel" => {
                            let decks = dealt(seed, precons::count(), seats);
                            let names = format!("{decks:?}").replace(' ', "");
                            let decks = decks.into_iter().map(precons::precon).collect();
                            (precons::pod(seed, decks), names)
                        }
                        other => panic!("unknown mode {other}"),
                    };
                    let left = Arc::new(Mutex::new(Vec::new()));
                    let played = if level == "quick" {
                        quick_game(setup, seed, seats, &left)
                    } else {
                        let result = bot_game(setup, seed, seats, level == "hard", &left);
                        let Some(result) = result else { continue };
                        Some(result)
                    };
                    let result = shares(played.as_ref(), seats);
                    let mut met = std::mem::take(&mut *left.lock().unwrap());
                    // `keep` of them, drawn by lot over the whole game.
                    let mut order: Vec<(u64, usize)> = (0..met.len())
                        .map(|at| (mix(seed * 1009 + at as u64), at))
                        .collect();
                    order.sort_unstable();
                    let mut wanted: Vec<usize> =
                        order.into_iter().take(keep).map(|(_, at)| at).collect();
                    wanted.sort_unstable();
                    for at in wanted.into_iter().rev() {
                        let position = met.swap_remove(at);
                        let seen = Seen::new(position.engine.state(), position.seat);
                        let read = terms(&seen);
                        let mut row = Row {
                            game: seed,
                            decks: decks.clone(),
                            turn: position.turn,
                            late: position.late,
                            seat: position.seat.index(),
                            base: evaluate(&seen),
                            standing: vec![-1e9; seats],
                            players: readings(&seen),
                            result: result.clone(),
                            worlds: Vec::new(),
                            table: if show { told(&seen) } else { String::new() },
                        };
                        row.standing[row.seat] = read.own.score(&Weights::NORMAL);
                        let mut others = read.others.iter();
                        for (player, _) in &row.players {
                            if player.index() != row.seat
                                && let Some(team) = others.next()
                            {
                                row.standing[player.index()] = team.score(&Weights::NORMAL);
                            }
                        }
                        for world in 0..worlds {
                            let key = mix(seed ^ (world << 40) ^ ((at as u64) << 20));
                            let mut dealt = position.engine.clone();
                            dealt.redeal(position.seat, key);
                            row.worlds.push(play_on(dealt, seats, key));
                        }
                        if let Some(out) = &out {
                            let mut line = format!(
                                "{} {} {} {} {} {:.3}",
                                row.game,
                                row.decks,
                                row.turn,
                                u8::from(row.late),
                                row.seat,
                                row.base
                            );
                            for (player, reading) in &row.players {
                                let seat = player.index();
                                let won: f64 = row.worlds.iter().map(|w| w[seat]).sum();
                                line += &format!(
                                    " | {seat} {} {won} {:.3} {}",
                                    row.result[seat],
                                    row.standing[seat],
                                    reading
                                        .iter()
                                        .map(|v| format!("{}", (v * 1000.0).round() / 1000.0))
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                );
                            }
                            let mut out = out.lock().unwrap();
                            writeln!(out, "{line}").unwrap();
                            out.flush().unwrap();
                        }
                        rows.lock().unwrap().push(row);
                    }
                    let done = rows.lock().unwrap().len();
                    if game.is_multiple_of(50) {
                        println!(
                            "game {game}, {done} positions, {:.0} s",
                            started.elapsed().as_secs_f64()
                        );
                    }
                }
            });
        }
    });
    let rows = rows.into_inner().unwrap();
    report(&rows, seats, worlds as usize);
    if show {
        wrong(&rows, seats, number("SHOW", 20) as usize);
    }
    println!("{:.0} s", started.elapsed().as_secs_f64());
}

/// Prints the `most` positions whose standings name a winner most surely that the worlds do not.
fn wrong(rows: &[Row], seats: usize, most: usize) {
    let mut found: Vec<(f64, &Row, usize, f64)> = rows
        .iter()
        .filter(|row| row.players.len() > 1 && !row.worlds.is_empty())
        .map(|row| {
            let alive: Vec<usize> = row.players.iter().map(|p| p.0.index()).collect();
            let named = best(&row.standing, &alive);
            let second = alive
                .iter()
                .filter(|seat| **seat != named)
                .map(|seat| row.standing[*seat])
                .fold(f64::MIN, f64::max);
            let won = row.worlds.iter().map(|w| w[named]).sum::<f64>() / row.worlds.len() as f64;
            let lead = row.standing[named] - second;
            (lead * (1.0 / seats as f64 - won), row, named, won)
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, row, named, won) in found.into_iter().take(most) {
        println!(
            "game {} turn {}: the standing names seat {named} ({:.0?}), which wins {:.0}% of the worlds; wins {:?}",
            row.game,
            row.turn,
            row.standing,
            100.0 * won,
            (0..seats)
                .map(|seat| row.worlds.iter().map(|w| w[seat]).sum::<f64>())
                .collect::<Vec<_>>(),
        );
        print!("{}", row.table);
    }
}

/// Prints, by round of the table, how often the evaluation, the players' standings and half the worlds name the winner.
fn report(rows: &[Row], seats: usize, worlds: usize) {
    let bands = [
        (0, 2),
        (3, 4),
        (5, 6),
        (7, 9),
        (10, 14),
        (15, 999),
        (0, 999),
    ];
    for (from, to) in bands {
        let some: Vec<&Row> = rows
            .iter()
            .filter(|row| {
                let round = (row.turn as usize - 1) / seats + 1;
                (from..=to).contains(&round) && row.players.len() > 1
            })
            .collect();
        if some.len() < 10 {
            continue;
        }
        let n = some.len() as f64;
        let mean = |value: &dyn Fn(&Row) -> f64| {
            let mean = some.iter().map(|row| value(row)).sum::<f64>() / n;
            let spread = some
                .iter()
                .map(|row| (value(row) - mean).powi(2))
                .sum::<f64>()
                / n
                / n;
            format!("{:.1} ± {:.1}%", 100.0 * mean, 196.0 * spread.sqrt())
        };
        let alive = |row: &Row| -> Vec<usize> { row.players.iter().map(|p| p.0.index()).collect() };
        // The share of the held-out games the player named by `named` wins.
        let sum = |worlds: &[Vec<f64>]| -> Vec<f64> {
            (0..seats)
                .map(|s| worlds.iter().map(|w| w[s]).sum())
                .collect()
        };
        let half = worlds / 2;
        println!("rounds {from} to {to}: {} positions", some.len());
        println!(
            "  the standing names the winner of the game {}",
            mean(&|row| { row.result[best(&row.standing, &alive(row))] })
        );
        if seats == 2 {
            println!(
                "  the evaluation's sign names it {}",
                mean(&|row| {
                    let named = if row.base > 0.0 {
                        row.seat
                    } else {
                        1 - row.seat
                    };
                    row.result[named]
                })
            );
        }
        if worlds < 2 {
            continue;
        }
        println!(
            "  the worlds' winner wins the game {}",
            mean(&|row| { row.result[best(&sum(&row.worlds), &alive(row))] })
        );
        println!(
            "  half the worlds' winner wins the other half {}",
            mean(&|row| {
                let (a, b) = row.worlds.split_at(half);
                let ab = sum(b)[best(&sum(a), &alive(row))] / b.len() as f64;
                let ba = sum(a)[best(&sum(b), &alive(row))] / a.len() as f64;
                0.5 * (ab + ba)
            })
        );
        println!(
            "  the standing's winner wins the worlds {}",
            mean(&|row| { sum(&row.worlds)[best(&row.standing, &alive(row))] / worlds as f64 })
        );
        if seats == 2 {
            println!(
                "  the evaluation's sign wins the worlds {}",
                mean(&|row| {
                    let named = if row.base > 0.0 {
                        row.seat
                    } else {
                        1 - row.seat
                    };
                    sum(&row.worlds)[named] / worlds as f64
                })
            );
        }
    }
}
