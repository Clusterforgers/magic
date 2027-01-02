//! How well a tree search picks for its budget: `cargo run --release -p mtg-testkit --example search_bench -- <mode>
//! <positions> <first seed> <threads> <reference rollouts> <config>...`. Normal bots play seeded games (`1v1` the duel decks,
//! `cpod` four random Commander decks, `precon` four real precons) and leave positions with a choice; each root answer of each is played out in
//! the same many redealt worlds, scored at the search's horizon (the evaluation's word) and, with `END=<worlds>`,
//! at the end of the game (the truth under the rollout policy). Each config `<work>[:<setting>=<value>,...]` (or `<n>ms`) then
//! searches each position (`RUNS` times) and is credited what its pick gains over the heuristic answer in those worlds.
//! With `PRIORS=1` the configs are those of a bot (`hard*1:lookahead=0`) and what is compared are their heuristic
//! answers, without the tree search, each credited what it gains over the first config's; with `PRIORS=2` the answers
//! of the whole bots, with the answers their simulations applied and the time they took.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::{Decision, Engine};
use mtg_testkit::brain::clock::Budget;
use mtg_testkit::brain::deep::{History, ismcts, last_report, reward, rollout_settings};
use mtg_testkit::brain::eval::{Weights, evaluate_with};
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::windows::{Windows, asked};
use mtg_testkit::brain::{
    Deep, HeuristicBot, Horizon, Level, Search, SeatBrain, Seen, Settings, brain,
};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::harness::{PlayOptions, play_brains};

#[allow(dead_code)]
#[path = "config/mod.rs"]
mod config;
#[allow(dead_code)]
#[path = "precons/mod.rs"]
mod precons;

/// A decision to search.
struct Position {
    engine: Engine,
    seat: PlayerId,
    answers: Vec<Answer>,
    costs: Vec<f64>,
    kind: &'static str,
}

/// A Normal bot that leaves every `every`-th decision with a choice.
struct Sampler {
    inner: Box<dyn SeatBrain>,
    seat: PlayerId,
    seed: u64,
    met: u64,
    out: std::sync::Arc<Mutex<Vec<Position>>>,
}

impl SeatBrain for Sampler {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let answer = self.inner.choose(decision, table);
        let Some(engine) = table else { return answer };
        if !asked(engine.state(), decision, Windows::Live)
            || std::env::var("KIND").is_ok_and(|only| only != kind_of(decision))
        {
            return answer;
        }
        let kind = kind_of(decision);
        if kind.is_empty() {
            return answer;
        }
        if mtg_testkit::brain::deep::candidates(engine, self.seat, decision, &[], 40, 4).len() < 2 {
            return answer;
        }
        self.met += 1;
        let mix = (self.seed * 131 + self.met * 7 + self.seat.index() as u64 * 3)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            >> 40;
        if !mix.is_multiple_of(number("EVERY", 12)) {
            return answer;
        }
        let mut bot = HeuristicBot::new(self.seed, self.seat, Settings::HARD.untimed());
        let key = self.seed ^ (self.met << 32);
        let (_, answers) = bot.roots(decision, engine, key);
        if answers.len() > 1 {
            let costs = bot.costs(engine, &answers, key);
            self.out.lock().unwrap().push(Position {
                engine: engine.clone(),
                seat: self.seat,
                answers,
                costs,
                kind,
            });
        }
        answer
    }
}

fn kind_of(decision: &Decision) -> &'static str {
    match &decision.kind {
        DecisionKind::Priority(_) => "priority",
        DecisionKind::DeclareAttackers(_) => "attack",
        DecisionKind::DeclareBlockers(_) => "block",
        _ => "",
    }
}

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// A search and what it may spend on a decision: the answers its simulations may apply, or with `ms` its clock.
struct Config {
    deep: Deep,
    knobs: Knobs,
    work: Option<u32>,
    clock: Option<Duration>,
}

fn config(text: &str) -> Config {
    let (most, changes) = text.split_once(':').unwrap_or((text, ""));
    let named = config::named(&format!("veryhard*1:{changes}")).unwrap();
    let clock = most
        .strip_suffix("ms")
        .map(|ms| Duration::from_millis(ms.parse().unwrap()));
    Config {
        deep: Deep {
            iterations: 1_000_000,
            ..named.settings.deep.unwrap()
        },
        knobs: named.knobs,
        work: clock.is_none().then(|| most.parse().unwrap()),
        clock,
    }
}

/// The reward of `answer` in the world of `key`: at the horizon, or once the game is over.
fn played(position: &Position, at: usize, key: u64, base: f64, to_end: bool) -> f64 {
    let deep = Deep::FULL;
    let seat = position.seat;
    let mut world = position.engine.clone();
    world.redeal(seat, key);
    // To the end by the plain rollout plays: a few times the games for the same work.
    let mut search = Search::new(seat, rollout_settings(Weights::NORMAL), key).judged(!to_end);
    let seats = Seen::new(world.state(), seat).alive().len() as u32;
    let horizon = Horizon::Turns(if to_end { 200 } else { deep.turns.max(seats) });
    let mut answer = position.answers[at].clone();
    for _ in 0..if to_end { 60 } else { 1 } {
        let Some((_, after)) = search.play_out(world.clone(), answer.clone(), horizon) else {
            break;
        };
        world = *after;
        let Some(next) = world.decision().cloned() else {
            break;
        };
        if !to_end {
            break;
        }
        answer = search.quick(&world, &next);
    }
    let score = evaluate_with(&Seen::new(world.state(), seat), Weights::NORMAL);
    reward(score - position.costs[at], base, deep.scale)
}

/// What the heuristic answers of the bots called `names` gain over those of the first, by position.
fn priors(positions: &[Position], names: &[String], rounds: u64, end: u64, threads: usize) {
    let bots: Vec<config::Config> = names.iter().map(|n| config::named(n).unwrap()).collect();
    // By position: its kind, and by bot whether its answer differs and what it gains, at the horizon and at the end.
    type Row = (&'static str, Vec<[f64; 5]>);
    let whole = number("PRIORS", 0) > 1;
    let rows: Mutex<Vec<Row>> = Mutex::default();
    let (at, started) = (AtomicUsize::new(0), Instant::now());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(position) = positions.get(at.fetch_add(1, Ordering::SeqCst)) {
                    let decision = position.engine.decision().cloned().unwrap();
                    let mut spent: Vec<[f64; 2]> = Vec::new();
                    let answers: Vec<Answer> = bots
                        .iter()
                        .map(|bot| {
                            let (work, begun) = (mtg_testkit::bot::applied(), Instant::now());
                            let answer = with_knobs(bot.knobs, || {
                                let mut bot = HeuristicBot::new(9, position.seat, bot.settings);
                                if whole {
                                    bot.choose(&decision, Some(&position.engine))
                                } else {
                                    bot.roots(&decision, &position.engine, 0x5EED).0
                                }
                            });
                            let work = mtg_testkit::bot::applied() - work;
                            spent.push([work as f64, begun.elapsed().as_secs_f64()]);
                            answer
                        })
                        .collect();
                    let mut told: Vec<(Answer, f64, f64)> = Vec::new();
                    if answers.iter().any(|answer| *answer != answers[0]) {
                        let base = evaluate_with(
                            &Seen::new(position.engine.state(), position.seat),
                            Weights::NORMAL,
                        );
                        for answer in &answers {
                            if told.iter().any(|(held, ..)| held == answer) {
                                continue;
                            }
                            let one = Position {
                                engine: position.engine.clone(),
                                seat: position.seat,
                                answers: vec![answer.clone()],
                                costs: vec![0.0],
                                kind: position.kind,
                            };
                            let mean = |worlds: u64, to_end: bool| {
                                (0..worlds)
                                    .map(|r| played(&one, 0, 0xABCD_0000 + r * 7919, base, to_end))
                                    .sum::<f64>()
                                    / worlds.max(1) as f64
                            };
                            told.push((answer.clone(), mean(rounds, false), mean(end, true)));
                        }
                    }
                    let worth = |answer: &Answer| {
                        told.iter()
                            .find(|(held, ..)| held == answer)
                            .map_or((0.0, 0.0), |(_, near, far)| (*near, *far))
                    };
                    let first = worth(&answers[0]);
                    let row = answers
                        .iter()
                        .zip(&spent)
                        .map(|(answer, [work, time])| {
                            let (near, far) = worth(answer);
                            let differs = f64::from(u8::from(*answer != answers[0]));
                            [differs, near - first.0, far - first.1, *work, *time]
                        })
                        .collect();
                    let mut rows = rows.lock().unwrap();
                    rows.push((position.kind, row));
                    if rows.len().is_multiple_of(20) {
                        println!(
                            "{} done, {:.0} s",
                            rows.len(),
                            started.elapsed().as_secs_f64()
                        );
                    }
                }
            });
        }
    });
    let rows = rows.into_inner().unwrap();
    for kind in ["priority", "attack", "block", "all"] {
        let some: Vec<&Row> = rows
            .iter()
            .filter(|r| kind == "all" || r.0 == kind)
            .collect();
        println!(
            "== {kind}: {} positions; points (of 100) gained a decision",
            some.len()
        );
        for (at, name) in names.iter().enumerate() {
            let mean = |of: usize| {
                some.iter().map(|row| row.1[at][of]).sum::<f64>() / some.len().max(1) as f64
            };
            let told = |of: usize| {
                let all: Vec<f64> = some.iter().map(|row| row.1[at][of]).collect();
                let n = all.len().max(1) as f64;
                let mean = all.iter().sum::<f64>() / n;
                let spread = (all.iter().map(|v| (v - mean).powi(2)).sum::<f64>()).sqrt() / n;
                format!("{:.2} ± {:.2}", 100.0 * mean, 196.0 * spread)
            };
            println!(
                "{name:<44} at the horizon {}, at the end {}; differs in {:.0}%, {:.0} answers applied, {:.0} ms",
                told(1),
                told(2),
                100.0 * mean(0),
                mean(3),
                1000.0 * mean(4)
            );
        }
    }
}

/// The index of the best value, the first on a tie.
fn best(values: &[f64]) -> usize {
    (0..values.len())
        .reduce(|a, b| if values[b] > values[a] { b } else { a })
        .unwrap_or(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args[0].clone();
    let wanted: usize = args[1].parse().unwrap();
    let first: u64 = args[2].parse().unwrap();
    let threads: usize = args[3].parse().unwrap();
    let rounds: u64 = args[4].parse().unwrap();
    let configs: Vec<Config> = if number("PRIORS", 0) > 0 {
        Vec::new()
    } else {
        args[5..].iter().map(|c| config(c)).collect()
    };
    let (end, runs) = (number("END", 0), number("RUNS", 2));
    let started = Instant::now();
    // The positions, in the order of their games.
    let next = AtomicU64::new(0);
    let games: Mutex<std::collections::BTreeMap<u64, Vec<Position>>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while games.lock().unwrap().values().map(Vec::len).sum::<usize>() < wanted {
                    let game = next.fetch_add(1, Ordering::SeqCst);
                    let seed = first + game;
                    let out = std::sync::Arc::new(Mutex::new(Vec::new()));
                    let (seats, setup) = if mode == "cpod" {
                        (
                            4,
                            mtg_testkit::commander_cards::commander_fuzz_setup(4, seed).unwrap(),
                        )
                    } else if mode == "precon" {
                        let decks = precons::seats(seed, 4).into_iter().map(precons::precon);
                        (4, precons::pod(seed, decks.collect()))
                    } else {
                        let decks = [
                            Duel::ALL[game as usize % 5],
                            Duel::ALL[(game as usize / 5) % 5],
                        ];
                        (2, duel_setup(&decks, seed, HouseRules::default()).unwrap())
                    };
                    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                        .map(|seat| {
                            let seat = PlayerId::from_index(seat);
                            Box::new(Sampler {
                                inner: brain(Level::Normal, seed, seat, false),
                                seat,
                                seed,
                                met: 0,
                                out: out.clone(),
                            }) as Box<dyn SeatBrain>
                        })
                        .collect();
                    let options = PlayOptions {
                        max_answers: 30_000,
                        auto_pass: true,
                        ..PlayOptions::default()
                    };
                    let _ = play_brains(setup, seed, options, &mut brains);
                    let left = std::mem::take(&mut *out.lock().unwrap());
                    games.lock().unwrap().insert(game, left);
                }
            });
        }
    });
    let positions: Vec<Position> = games
        .into_inner()
        .unwrap()
        .into_values()
        .flatten()
        .take(wanted)
        .collect();
    println!(
        "{} positions, {:.0} s",
        positions.len(),
        started.elapsed().as_secs_f64()
    );
    if number("PRIORS", 0) > 0 {
        priors(&positions, &args[5..], rounds, end, threads);
        println!("{:.0} s", started.elapsed().as_secs_f64());
        return;
    }
    // By position: the evaluation's and the truth's mean reward of each answer, then each config's picks, rollouts, seconds.
    type Row = (Vec<f64>, Vec<f64>, Vec<(Vec<usize>, f64, f64)>);
    let rows: Mutex<Vec<(usize, Row)>> = Mutex::default();
    let at = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let index = at.fetch_add(1, Ordering::SeqCst);
                    let Some(position) = positions.get(index) else {
                        break;
                    };
                    let base = evaluate_with(
                        &Seen::new(position.engine.state(), position.seat),
                        Weights::NORMAL,
                    );
                    let play = |answer: usize, round: u64, to_end: bool| {
                        let key = 0xABCD_0000 + round * 7919 + u64::from(to_end);
                        played(position, answer, key, base, to_end)
                    };
                    let each: Vec<Vec<f64>> = (0..position.answers.len())
                        .map(|answer| (0..rounds).map(|r| play(answer, r, false)).collect())
                        .collect();
                    if std::env::var("MATRIX").is_ok() {
                        // One line an answer: its reward in each world, for trying rules of the race without games.
                        for (answer, rewards) in each.iter().enumerate() {
                            let rewards: Vec<String> =
                                rewards.iter().map(|r| format!("{r:.4}")).collect();
                            println!("M {index} {answer} {}", rewards.join(" "));
                        }
                    }
                    let said: Vec<f64> = each
                        .iter()
                        .map(|rewards| rewards.iter().sum::<f64>() / rounds.max(1) as f64)
                        .collect();
                    let found: Vec<(Vec<usize>, f64, f64)> = configs
                        .iter()
                        .map(|config| {
                            let (mut picks, mut rollouts, mut seconds): (Vec<usize>, _, _) =
                                (Vec::new(), 0.0, 0.0);
                            for run in 0..runs {
                                let begun = Instant::now();
                                last_report();
                                let budget = Budget::new(
                                    begun,
                                    config.deep.iterations,
                                    config.clock,
                                    1.0,
                                    1.0,
                                )
                                .with_work(config.work, 1.0, 1.0);
                                with_knobs(config.knobs, || {
                                    ismcts(
                                        &position.engine,
                                        position.seat,
                                        &position.answers,
                                        &position.costs,
                                        config.deep,
                                        Weights::NORMAL,
                                        77 + run * 1_000_003,
                                        budget,
                                        &mut History::default(),
                                    )
                                });
                                seconds += begun.elapsed().as_secs_f64();
                                let report = last_report();
                                picks.push(report.map_or(0, |r| r.picks[2]));
                                rollouts += report.map_or(0.0, |r| f64::from(r.iterations));
                            }
                            (picks, rollouts, seconds)
                        })
                        .collect();
                    // Only the answers some pick differs by are played to the end.
                    let mut picked: Vec<usize> = found.iter().flat_map(|f| f.0.clone()).collect();
                    picked.extend([0, best(&said)]);
                    let differ = picked.iter().any(|p| *p != 0);
                    let truth = (0..position.answers.len())
                        .map(|answer| {
                            if differ && picked.contains(&answer) {
                                (0..end).map(|round| play(answer, round, true)).sum::<f64>()
                                    / end.max(1) as f64
                            } else {
                                0.0
                            }
                        })
                        .collect();
                    let mut rows = rows.lock().unwrap();
                    rows.push((index, (said, truth, found)));
                    if rows.len().is_multiple_of(20) {
                        println!(
                            "{} done, {:.0} s",
                            rows.len(),
                            started.elapsed().as_secs_f64()
                        );
                    }
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|row| row.0);
    println!("reference done, {:.0} s", started.elapsed().as_secs_f64());
    let summary = |losses: &[f64]| {
        let n = losses.len().max(1) as f64;
        let mean = losses.iter().sum::<f64>() / n;
        let spread = (losses.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / n / n).sqrt();
        format!("{:.2} ± {:.2}", 100.0 * mean, 196.0 * spread)
    };
    for kind in ["priority", "attack", "block", "all"] {
        let some: Vec<&Row> = rows
            .iter()
            .filter(|(index, _)| kind == "all" || positions[*index].kind == kind)
            .map(|(_, row)| row)
            .collect();
        if some.is_empty() {
            continue;
        }
        println!(
            "== {kind}: {} positions; points (of 100) the pick gains over the heuristic answer",
            some.len()
        );
        let lost = |picks: &dyn Fn(&Row) -> Vec<usize>, truth: bool| {
            let losses: Vec<f64> = some
                .iter()
                .map(|row| {
                    let values = if truth { &row.1 } else { &row.0 };
                    let picks = picks(row);
                    let sum: f64 = picks.iter().map(|p| values[*p] - values[0]).sum();
                    sum / picks.len().max(1) as f64
                })
                .collect();
            summary(&losses)
        };
        let line = |name: &str, picks: &dyn Fn(&Row) -> Vec<usize>, more: String| {
            let kept = some
                .iter()
                .map(|row| {
                    let picks = picks(row);
                    picks.iter().filter(|p| **p == 0).count() as f64 / picks.len().max(1) as f64
                })
                .sum::<f64>()
                / some.len() as f64;
            let end = if end > 0 {
                format!(", at the end {}", lost(picks, true))
            } else {
                String::new()
            };
            println!(
                "{name:<34} at the horizon {}{end}; first kept {:.0}%{more}",
                lost(picks, false),
                100.0 * kept
            );
        };
        line(
            "the evaluation's best",
            &|row| vec![best(&row.0)],
            String::new(),
        );
        for (at, name) in args[5..].iter().enumerate() {
            let rollouts: f64 =
                some.iter().map(|row| row.2[at].1).sum::<f64>() / (some.len() as f64 * runs as f64);
            let seconds: f64 =
                some.iter().map(|row| row.2[at].2).sum::<f64>() / (some.len() as f64 * runs as f64);
            line(
                name,
                &|row| row.2[at].0.clone(),
                format!(", {rollouts:.0} rollouts, {:.0} ms", 1000.0 * seconds),
            );
        }
    }
    println!("{:.0} s", started.elapsed().as_secs_f64());
}
