//! Finds the moves bots overlook, by who wins the games played on from each legal answer (`mtg_testkit::overlooked`):
//!
//! `cargo run --release -p mtg-testkit --example bot_gaps -- <duel|pod|giant|precon> <level> find [games] [first seed]
//! [threads]` plays the tables of `bot_sense`, looks at a few decisions of every sort in each game and prints a line per
//! decision looked at; `OUT=<file>` adds the lines to a file. `MINUTES=n` starts no game after that many. `QUOTA`
//! names the decisions looked at in a game (`attack=2,main=2,reply=0.5`; sorts: attack, block, main, reply, other,
//! target, choice, small, opening), `SENSE=n` plays the bots by the common-sense rules up to `n` alone while the games
//! played on follow them all, `SCREEN=normal` narrows the field by Normal's games too, `FIELD=n` bounds the answers
//! compared and `WINDOWS=all` asks at every priority.
//!
//! `... <mode> <level> show <seed> <nth>` plays the game to that answer again and prints the table, the answers the bot
//! simulated and the comparison in new worlds (`WORLDS=n`, 96); `AGAINST=<text>` compares the first answer that holds
//! the text instead of the best one.
//!
//! `... rank <file>...` ranks the kinds of move in such files, `SHOW=n` with up to n findings of each kind.
//!
//! `... <mode> <level> cost <seed>` prints what a game played on takes by each policy.
//!
//! A level is one of `bot_sense`'s: `normal`, `hard` (paced) or a changed one (`hard*0.3`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

#[allow(dead_code)]
mod config;
#[allow(dead_code)]
mod precons;

use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::GameSetup;
use mtg_testkit::brain::knobs::Knobs;
use mtg_testkit::brain::windows::Windows;
use mtg_testkit::brain::{Level, SeatBrain, Settings, brain, paced_brain};
use mtg_testkit::overlooked::playout::play_on;
use mtg_testkit::overlooked::report::{Record, finding, ranked, table as ranking};
use mtg_testkit::overlooked::sample::{Limits, Quota, find, sample};
use mtg_testkit::overlooked::{Care, Policy, Sort, examine, judge, show, wide};
use mtg_testkit::sense::decks::{Mode, table};

/// The value of the variable `name`.
fn var<T: std::str::FromStr>(name: &str, default: T) -> T {
    let given = std::env::var(name).ok();
    given.and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// The seats of `mode`.
fn seats(mode: &str) -> usize {
    if mode == "duel" { 2 } else { 4 }
}

/// The game of `seed` in `mode`.
fn dealt(mode: &str, seed: u64) -> GameSetup {
    let mode = match mode {
        "duel" => Mode::Duel,
        "giant" => Mode::Giant,
        "pod" => Mode::Pod,
        "precon" => {
            let decks = precons::seats(seed, 4);
            return precons::pod(seed, decks.into_iter().map(precons::precon).collect());
        }
        other => panic!("no mode {other}"),
    };
    table(mode, seed).unwrap()
}

/// The brains of a game of `seed` at `level`, by the rules `SENSE` names.
fn brains(mode: &str, level: &str, seed: u64) -> Vec<Box<dyn SeatBrain>> {
    let mut knobs = Knobs::TUNED;
    knobs.sense = var("SENSE", knobs.sense);
    (0..seats(mode))
        .map(|at| {
            let seat = PlayerId::from_index(at);
            if let Some(config) = config::named(level) {
                return config::make(&config, seed, seat);
            }
            let inner = match level {
                "easy" => brain(Level::Easy, seed, seat, false),
                "normal" => brain(Level::Normal, seed, seat, false),
                "hard" => paced_brain(Level::Hard, seed, seat),
                "veryhard" => paced_brain(Level::VeryHard, seed, seat),
                other => panic!("no level {other}"),
            };
            Box::new(config::Knobbed { inner, knobs }) as Box<dyn SeatBrain>
        })
        .collect()
}

/// Where and how long the games are played.
fn limits() -> Limits {
    let windows = std::env::var("WINDOWS").map_or(Windows::Live, |name| {
        Windows::named(&name).expect("live or all")
    });
    Limits {
        answers: 12_000,
        windows,
        from_turn: 3,
    }
}

/// The decisions looked at in a game.
fn quota() -> Quota {
    let named = std::env::var("QUOTA").unwrap_or_else(|_| {
        "attack=2,block=1,main=2,reply=1,other=1,target=1,choice=1,small=0.25,opening=0.25".into()
    });
    named
        .split(',')
        .map(|pair| {
            let (sort, wanted) = pair.split_once('=').expect("<sort>=<number>");
            (Sort::named(sort).expect("a sort"), wanted.parse().unwrap())
        })
        .collect()
}

/// How much a comparison may cost.
fn care() -> Care {
    let mut care = Care::usual();
    care.field = var("FIELD", care.field);
    if std::env::var("SCREEN").is_ok_and(|v| v == "normal") {
        care.screen = Policy::Bots(Settings::NORMAL.untimed());
    }
    care
}

/// The seed of the worlds a decision is compared in.
fn worlds_of(seed: u64, nth: usize) -> u64 {
    seed.wrapping_mul(0x1000_0000_01B3) ^ (nth as u64) << 20
}

/// Looks at decisions of many games.
fn run(mode: &str, level: &str, games: u64, first: u64, threads: u64) {
    let (next, started) = (AtomicU64::new(0), Instant::now());
    let minutes: f64 = var("MINUTES", f64::INFINITY);
    let out = std::env::var("OUT").ok().map(|path| {
        let mut file = std::fs::OpenOptions::new();
        Mutex::new(file.create(true).append(true).open(path).unwrap())
    });
    let all: Mutex<(usize, Vec<Record>)> = Mutex::new((0, Vec::new()));
    let (quota, care, limits) = (quota(), care(), limits());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while started.elapsed().as_secs_f64() < 60.0 * minutes {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let begun = Instant::now();
                    let mut seated = brains(mode, level, seed);
                    let Some(game) = sample(dealt(mode, seed), &mut seated, &quota, limits, seed)
                    else {
                        eprintln!("seed {seed}: no game");
                        continue;
                    };
                    let took = begun.elapsed().as_secs_f64();
                    let mut lines = String::new();
                    let mut records = Vec::new();
                    let (mut played, mut undecided) = (0, 0);
                    for spot in &game.spots {
                        let Some(seen) = examine(spot, &care, worlds_of(seed, spot.nth)) else {
                            continue;
                        };
                        played += seen.played;
                        undecided += seen.undecided;
                        let record = Record::of(mode, level, seed, &seen);
                        lines += &format!("{}\n", record.line());
                        records.push(record);
                    }
                    let met: Vec<String> = game
                        .met
                        .iter()
                        .map(|(sort, n)| format!("{sort:?} {n}"))
                        .collect();
                    eprintln!(
                        "seed {seed}: {:?}, turn {}, {took:.1} s, {}; {} looked at, {played} played on, {undecided} undecided, {:.1} s",
                        game.result,
                        game.turns,
                        met.join(" "),
                        records.len(),
                        begun.elapsed().as_secs_f64() - took
                    );
                    lines += &format!("{{\"game\":{seed},\"mode\":\"{mode}\"}}\n");
                    if let Some(out) = &out {
                        out.lock().unwrap().write_all(lines.as_bytes()).unwrap();
                    }
                    let mut all = all.lock().unwrap();
                    all.0 += 1;
                    all.1.extend(records);
                }
            });
        }
    });
    let (games, records) = all.into_inner().unwrap();
    tell(&records, games);
}

/// Prints the ranking of `records` of `games` games.
fn tell(records: &[Record], games: usize) {
    let shown: usize = var("SHOW", 3);
    let groups = ranked(records, games);
    let proven = records.iter().filter(|record| record.proven()).count();
    println!(
        "{games} games, {} decisions looked at, {proven} with a better move\n",
        records.len()
    );
    println!("{}", ranking(&groups));
    for group in &groups {
        for at in group.examples.iter().take(shown) {
            println!("{}", finding(&records[*at]).unwrap());
        }
    }
}

/// Ranks what the files hold.
fn rank(files: &[String]) {
    let (mut games, mut records) = (0, Vec::new());
    for file in files {
        for line in std::fs::read_to_string(file).unwrap().lines() {
            match Record::read(line) {
                Some(record) => records.push(record),
                None => games += usize::from(line.starts_with("{\"game\"")),
            }
        }
    }
    tell(&records, games);
}

/// Shows the decision `nth` of the game of `seed` and compares its answers again.
fn shown(mode: &str, level: &str, seed: u64, nth: usize) {
    let mut seated = brains(mode, level, seed);
    let spot = find(dealt(mode, seed), &mut seated, limits(), nth).expect("no such answer");
    let decision = spot.engine.decision().unwrap().clone();
    println!("{}", show::table(&spot.engine, &decision));
    println!("bot: {}", show::words(&spot.engine, &spot.chosen));
    for tried in &spot.tried {
        println!("  simulated: {}", show::words(&spot.engine, tried));
    }
    let mut care = care();
    let key = worlds_of(seed, nth);
    let against = std::env::var("AGAINST").ok();
    if let Some(text) = against {
        let field = wide(&spot.engine, &decision, &spot.chosen, 400, key);
        let better = field
            .answers
            .iter()
            .skip(1)
            .find(|answer| show::words(&spot.engine, answer).contains(&text))
            .expect("no such answer")
            .clone();
        care.rounds = vec![(1, 1)];
        care.looks = vec![var("WORLDS", 96)];
        // One world of the race never drops the answer asked about.
        let pair = [spot.chosen.clone(), better];
        let judged = judge(&spot.engine, decision.player, &pair, &care, key ^ 0xF5E5);
        println!(
            "against {}: {judged:?}",
            show::words(&spot.engine, &pair[1])
        );
        return;
    }
    let worlds: usize = var("WORLDS", 96);
    care.looks = vec![worlds / 2, worlds];
    let seen = examine(&spot, &care, key).unwrap();
    let record = Record::of(mode, level, seed, &seen);
    println!("{} answers, {} games played on", seen.found, seen.played);
    println!("{}", finding(&record).unwrap_or("nothing better".into()));
}

/// Prints the seconds and answers a game played on takes from decisions of the game of `seed`, by each policy.
fn cost(mode: &str, level: &str, seed: u64) {
    let mut seated = brains(mode, level, seed);
    let game = sample(dealt(mode, seed), &mut seated, &quota(), limits(), seed).unwrap();
    let care = care();
    println!("the game: turn {}, {:?}", game.turns, game.met);
    for spot in &game.spots {
        let seat = spot.engine.decision().unwrap().player;
        let mut line = format!(
            "{:?} turn {}",
            spot.sort,
            spot.engine.state().turn().number()
        );
        let sparse = Settings {
            sims: 12,
            forecasts: 40,
            ..Settings::NORMAL.untimed()
        };
        for policy in [Policy::Quick, Policy::Bots(sparse), care.proof] {
            let begun = Instant::now();
            let ends: Vec<_> = (0..4)
                .filter_map(|world| {
                    let table = judge::redealt(&spot.engine, seat, seed, world);
                    play_on(table, spot.chosen.clone(), seat, policy, seed, care.bounds)
                })
                .collect();
            let answers: usize = ends.iter().map(|end| end.answers).sum();
            let wins = ends.iter().filter(|end| end.won).count();
            let open = ends.iter().filter(|end| !end.decided).count();
            line += &format!(
                " | {:.0} ms {} answers {wins} won {open} open",
                250.0 * begun.elapsed().as_secs_f64(),
                answers / 4
            );
        }
        println!("{line}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|first| first == "rank") {
        return rank(&args[1..]);
    }
    let number = |at: usize, default: u64| args.get(at).map_or(default, |a| a.parse().unwrap());
    let (mode, level) = (args[0].as_str(), args[1].as_str());
    match args.get(2).map(String::as_str) {
        Some("show") => shown(mode, level, number(3, 1), number(4, 0) as usize),
        Some("cost") => cost(mode, level, number(3, 1)),
        _ => run(mode, level, number(3, 10), number(4, 1), number(5, 4)),
    }
}
