//! Finds the moves bots overlook, by who wins the games played on from each legal answer (`mtg_testkit::overlooked`):
//!
//! `cargo run --release -p mtg-testkit --example bot_gaps -- <duel|pod|giant|precon> <level> find [games] [first seed]
//! [threads]` plays the tables of `bot_sense`, looks at a few decisions of every sort in each game and prints a line per
//! decision looked at; `OUT=<file>` adds the lines to a file. `MINUTES=n` starts no game after that many. `QUOTA`
//! names the decisions looked at in a game (`attack=2,main=2,reply=0.5`; sorts: attack, siege, block, main, unlisted, reply, other,
//! target, choice, small, opening), `SENSE=n` plays the bots by the common-sense rules up to `n` alone while the games
//! played on follow them all, `PROOF=normal` proves by Normal's games, `FIELD=n` bounds the answers
//! compared, `RACE=n` the seconds for one race and `WINDOWS=all` asks at every priority.
//!
//! `TRACE=n` with `show` prints the table over `n` turns after the bot's answer and after the other.
//!
//! `WHEN=leader` (or `exposed`, `open`) looks with `find` at `EACH=n` (6) decisions of a game alone at which one of the others
//! is about to win (two others together could kill the seat, neither; `overlooked::plight`), and with `rank` and
//! `confirm` reads those alone.
//!
//! `VERBOSE=1` prints a line for each decision as it is done.
//!
//! `... <mode> <level> show <seed> <nth>` plays the game to that answer again and prints the table, the answers the bot
//! simulated, the comparison and the best answer compared again by Normal's games in new worlds (`WORLDS=n`, 48);
//! `AGAINST=<text>` does so for the first answer that holds the text, and `ASK=<config;config>` prints only what bots with
//! changed settings (`config`) answer there.
//!
//! `... rank <file>...` ranks the kinds of move in such files, `SHOW=n` with up to n findings of each kind, and `... confirm
//! <file>...` compares every finding in them again by Normal's games in `WORLDS=n` new worlds on `THREADS=n`,
//! ranks them by what they gain there and writes every line to `OUT`.
//!
//! `... <mode> normal planted [games] [first seed]` checks the finder: at decisions of games without the common-sense
//! rules that the rules answer otherwise (`QUOTA=n` a game, on `THREADS=n`), it compares the two answers directly and asks
//! whether the finder finds a better move where the rules know one.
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
use mtg_engine::decision::Answer;
use mtg_engine::{Decision, Engine, GameSetup};
use mtg_testkit::brain::knobs::Knobs;
use mtg_testkit::brain::windows::Windows;
use mtg_testkit::brain::{Level, SeatBrain, Settings, brain, paced_brain};
use mtg_testkit::overlooked::playout::{play_on, played_to};
use mtg_testkit::overlooked::report::{Record, finding, ranked, table as ranking};
use mtg_testkit::overlooked::sample::{Limits, Quota, find, picked, sample};
use mtg_testkit::overlooked::{
    Bounds, Care, Finalist, Plight, Policy, Sort, Spot, examine, judge, show, wide,
};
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
        "attack=2,siege=2,block=1,main=3,unlisted=2,reply=1,other=1,target=1,choice=1,small=0.25,opening=0.25".into()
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
    care.seconds = var("RACE", care.seconds);
    if std::env::var("PROOF").is_ok_and(|v| v == "normal") {
        care.proof = Policy::Bots(Settings::NORMAL.untimed());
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
    let care = care();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while started.elapsed().as_secs_f64() < 60.0 * minutes {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let begun = Instant::now();
                    let Some((spots, told)) = looked_at(mode, level, seed) else {
                        eprintln!("seed {seed}: no game");
                        continue;
                    };
                    let took = begun.elapsed().as_secs_f64();
                    let mut lines = String::new();
                    let mut records = Vec::new();
                    let (mut played, mut undecided, mut given_up) = (0, 0, 0);
                    for spot in &spots {
                        let looked = Instant::now();
                        let Some(seen) = examine(spot, &care, worlds_of(seed, spot.nth)) else {
                            continue;
                        };
                        played += seen.played;
                        undecided += seen.undecided;
                        given_up += usize::from(seen.given_up);
                        let record = Record::of(mode, level, seed, &seen);
                        if var("VERBOSE", 0) > 0 {
                            eprintln!(
                                "  {seed} {}: {:?}, turn {}, {} answers, {} played on, {:.1} s",
                                seen.nth,
                                seen.sort,
                                seen.turn,
                                seen.found,
                                seen.played,
                                looked.elapsed().as_secs_f64()
                            );
                        }
                        lines += &format!("{}\n", record.line());
                        records.push(record);
                    }
                    eprintln!(
                        "seed {seed}: {told}, {took:.1} s; {} looked at, {played} played on, {undecided} undecided, {given_up} given up, {:.1} s",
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
        "{games} games, {} decisions looked at, {proven} with a better move, {} given up for their cost\n",
        records.len(),
        records.iter().filter(|record| record.given_up).count()
    );
    println!("{}", ranking(&groups));
    for group in &groups {
        for at in group.examples.iter().take(shown) {
            println!("{}", finding(&records[*at]).unwrap());
        }
    }
}

/// Whether `WHEN` asks for `record`.
fn wanted(record: &Record) -> bool {
    std::env::var("WHEN").map_or(true, |when| record.plight.as_ref() == Some(&when))
}

/// The game of `seed` with a few of its decisions: by the quota, or those at a table `WHEN` names.
fn looked_at(mode: &str, level: &str, seed: u64) -> Option<(Vec<Spot>, String)> {
    let mut seated = brains(mode, level, seed);
    let Ok(when) = std::env::var("WHEN") else {
        let game = sample(dealt(mode, seed), &mut seated, &quota(), limits(), seed)?;
        let met: Vec<String> = (game.met.iter())
            .map(|(sort, n)| format!("{sort:?} {n}"))
            .collect();
        let told = format!("{:?}, turn {}, {}", game.result, game.turns, met.join(" "));
        return Some((game.spots, told));
    };
    let weighty = |engine: &Engine, decision: &Decision, _: &Answer| {
        use mtg_engine::decision::DecisionKind::{DeclareAttackers, DeclareBlockers, Priority};
        let sort = Sort::of(engine, decision);
        matches!(
            decision.kind,
            DeclareAttackers(_) | DeclareBlockers(_) | Priority(_)
        ) && sort.is_some_and(|sort| sort != Sort::Other)
            && Plight::of(engine, decision.player).is_some_and(|plight| plight.name() == when)
    };
    let (each, limits) = (var("EACH", 6), limits());
    let spots = picked(dealt(mode, seed), &mut seated, limits, each, seed, weighty)?;
    Some((spots, when))
}

/// The games counted in `files` and their records.
fn read(files: &[String]) -> (usize, Vec<Record>) {
    let (mut games, mut records) = (0, Vec::new());
    for file in files {
        for line in std::fs::read_to_string(file).unwrap().lines() {
            match Record::read(line) {
                Some(record) if wanted(&record) => records.push(record),
                Some(_) => {}
                None => games += usize::from(line.starts_with("{\"game\"")),
            }
        }
    }
    (games, records)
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
    if let Ok(asked) = std::env::var("ASK") {
        for name in asked.split(';') {
            let config = config::named(name).expect("no such config");
            let answer =
                config::make(&config, seed, decision.player).choose(&decision, Some(&spot.engine));
            println!("{name}: {}", show::words(&spot.engine, &answer));
        }
        return;
    }
    let mut care = care();
    care.seconds = f64::INFINITY;
    let key = worlds_of(seed, nth);
    let seen = examine(&spot, &care, key).unwrap();
    let record = Record::of(mode, level, seed, &seen);
    println!("{} answers, {} games played on", seen.found, seen.played);
    println!("{}", finding(&record).unwrap_or("nothing better".into()));
    let found = record.better.map(|better| better.answer);
    let Some(text) = std::env::var("AGAINST").ok().or(found) else {
        return;
    };
    match again(&spot, &text, var("WORLDS", 48), key) {
        Some((answer, sure)) => println!("by Normal's games: {answer} {}", told(&sure)),
        None => println!("no such answer"),
    }
    let turns: u32 = var("TRACE", 0);
    if turns > 0 {
        trace(&spot, &text, turns, key);
    }
}

/// Prints one redealt world played on by the quick policy, turn by turn, after the bot's answer and after `text`.
fn trace(spot: &Spot, text: &str, turns: u32, key: u64) {
    let decision = spot.engine.decision().unwrap().clone();
    let world = judge::redealt(&spot.engine, decision.player, key, 0);
    let field = wide(&world, &decision, &spot.chosen, 400, key).answers;
    let other = field
        .iter()
        .find(|answer| show::words(&spot.engine, answer).contains(text));
    for answer in std::iter::once(&spot.chosen).chain(other) {
        println!("=== after {}", show::words(&spot.engine, answer));
        for turns in 1..=turns {
            let bounds = Bounds {
                turns,
                ..care().bounds
            };
            let (seat, policy) = (decision.player, Policy::Quick);
            let ended = played_to(world.clone(), answer.clone(), seat, policy, key, bounds);
            let Some((table, _)) = ended else {
                break;
            };
            match table.decision() {
                Some(asked) => println!("{}", show::table(&table, asked)),
                None => println!(
                    "{:?} in turn {}",
                    table.result(),
                    table.state().turn().number()
                ),
            }
            if table.result().is_some() {
                break;
            }
        }
    }
}

/// A gain in words.
fn told(sure: &Finalist) -> String {
    format!(
        "+{:.0} ± {:.0} of 100 over {} worlds (won {:+.0})",
        100.0 * sure.fresh.mean(),
        196.0 * sure.fresh.error(),
        sure.fresh.worlds,
        100.0 * sure.wins.mean()
    )
}

/// Compares the answer to `spot` whose words hold `text` with the bot's in `worlds` new worlds, by Normal's games.
fn again(spot: &Spot, text: &str, worlds: usize, key: u64) -> Option<(String, Finalist)> {
    let decision = spot.engine.decision()?.clone();
    let table = judge::redealt(&spot.engine, decision.player, key, 0);
    let field = wide(&table, &decision, &spot.chosen, 400, key);
    let words: Vec<String> = field
        .answers
        .iter()
        .map(|answer| show::words(&spot.engine, answer))
        .collect();
    let at = words.iter().skip(1).position(|word| word == text);
    let at = at.or_else(|| words.iter().skip(1).position(|word| word.contains(text)))?;
    let better = field.answers.get(at + 1)?.clone();
    let named = show::words(&spot.engine, &better);
    let pair = [spot.chosen.clone(), better];
    let care = Care::sure(worlds);
    let judged = judge(&spot.engine, decision.player, &pair, &care, key ^ 0xF5E5);
    Some((named, judged.finalist?))
}

/// Compares the findings in `files` again by Normal's games in new worlds, the dearest kinds first.
fn confirm(files: &[String]) {
    let (games, records) = read(files);
    let open = |record: &Record| record.better.as_ref().is_some_and(|b| b.sure.is_none());
    let (proven, rest): (Vec<Record>, Vec<Record>) = records
        .into_iter()
        .partition(|record| record.proven() && open(record));
    let (next, started) = (AtomicU64::new(0), Instant::now());
    let minutes: f64 = var("MINUTES", f64::INFINITY);
    let all = Mutex::new(rest);
    std::thread::scope(|scope| {
        for _ in 0..var("THREADS", 4) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::SeqCst) as usize;
                    let Some(mut record) = proven.get(at).cloned() else {
                        break;
                    };
                    if started.elapsed().as_secs_f64() < 60.0 * minutes {
                        let (mode, seed) = (record.mode.clone(), record.seed);
                        let mut seated = brains(&mode, &record.level, seed);
                        let spot = find(dealt(&mode, seed), &mut seated, limits(), record.nth);
                        let better = record.better.as_mut().unwrap();
                        let key = worlds_of(seed, record.nth);
                        let sure = spot
                            .and_then(|spot| again(&spot, &better.answer, var("WORLDS", 48), key));
                        better.sure = sure.map(|(_, sure)| sure.fresh);
                        println!("{}", finding(&record).unwrap());
                    }
                    all.lock().unwrap().push(record);
                }
            });
        }
    });
    let records = all.into_inner().unwrap();
    if let Ok(path) = std::env::var("OUT") {
        let mut lines: String = records.iter().map(|r| format!("{}\n", r.line())).collect();
        lines += &"{\"game\":0}\n".repeat(games);
        std::fs::write(path, lines).unwrap();
    }
    tell(&records, games);
}

/// The number of the last common-sense rule.
const RULES: u32 = 52;

/// What Normal answers to the decision pending in `spot`'s table by the rules up to `sense`.
fn by_rules(engine: &Engine, seed: u64, sense: u32) -> Answer {
    let decision = engine.decision().unwrap().clone();
    let mut knobs = Knobs::TUNED;
    knobs.sense = f64::from(sense);
    let inner = brain(Level::Normal, seed, decision.player, false);
    config::Knobbed { inner, knobs }.choose(&decision, Some(engine))
}

/// Checks the finder with planted gaps: in games Normal plays without the common-sense rules it takes decisions the
/// rules answer otherwise, compares the two answers directly, and asks whether the finder, which is told nothing of the
/// rules, finds a better move where theirs is one.
fn planted(mode: &str, games: u64, first: u64) {
    let (next, started) = (AtomicU64::new(0), Instant::now());
    let minutes: f64 = var("MINUTES", f64::INFINITY);
    // Decisions the rules change; those where theirs wins more; those of them the finder finds, and by the same move.
    let counts = Mutex::new([0; 5]);
    let care = care();
    std::thread::scope(|scope| {
        for _ in 0..var("THREADS", 4) {
            scope.spawn(|| {
                while started.elapsed().as_secs_f64() < 60.0 * minutes {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let mut seated = ruleless(mode, seed);
                    let otherwise = |engine: &Engine, _: &Decision, chosen: &Answer| {
                        by_rules(engine, seed, RULES) != *chosen
                    };
                    let most = var("QUOTA", 6);
                    let spots =
                        picked(dealt(mode, seed), &mut seated, limits(), most, seed, otherwise);
                    for spot in spots.unwrap_or_default() {
                        let ruled = by_rules(&spot.engine, seed, RULES);
                        let rule = (1..=RULES)
                            .find(|sense| by_rules(&spot.engine, seed, *sense) == ruled)
                            .unwrap_or(0);
                        let seat = spot.engine.decision().unwrap().player;
                        let direct = Care {
                            looks: vec![96],
                            rounds: Vec::new(),
                            seconds: f64::INFINITY,
                            ..care.clone()
                        };
                        let key = worlds_of(seed, spot.nth);
                        let pair = [spot.chosen.clone(), ruled.clone()];
                        let gain = judge(&spot.engine, seat, &pair, &direct, key ^ 0x9A17)
                            .finalist
                            .map_or_else(judge::Gain::default, |finalist| finalist.fresh);
                        let seen = examine(&spot, &care, key).unwrap();
                        let ruled = show::words(&spot.engine, &ruled);
                        let better = seen.better.as_ref().filter(|b| b.finalist.fresh.proven());
                        let same = better.is_some_and(|better| better.answer == ruled);
                        let real = gain.proven();
                        let mut counts = counts.lock().unwrap();
                        counts[0] += 1;
                        counts[1] += usize::from(real);
                        counts[2] += usize::from(real && better.is_some());
                        counts[3] += usize::from(real && same);
                        counts[4] += usize::from(!real && better.is_some());
                        println!(
                            "{seed} {}: rule {rule}, {} instead of {}: {:+.0} ± {:.0}; the finder: {}",
                            spot.nth,
                            ruled,
                            seen.chosen,
                            100.0 * gain.mean(),
                            196.0 * gain.error(),
                            better.map_or("nothing", |better| better.answer.as_str())
                        );
                    }
                }
            });
        }
    });
    let [all, real, found, same, others] = counts.into_inner().unwrap();
    println!(
        "{all} decisions the rules answer otherwise; theirs wins more in {real}, of which the finder finds a better move in {found}, {same} times theirs; in {others} of the others it finds one too"
    );
}

/// Normal at every seat without the common-sense rules.
fn ruleless(mode: &str, seed: u64) -> Vec<Box<dyn SeatBrain>> {
    let mut knobs = Knobs::TUNED;
    knobs.sense = 0.0;
    (0..seats(mode))
        .map(|at| {
            let inner = brain(Level::Normal, seed, PlayerId::from_index(at), false);
            Box::new(config::Knobbed { inner, knobs }) as Box<dyn SeatBrain>
        })
        .collect()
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
        let seats = spot.engine.state().players().len() as u32;
        let near = Bounds {
            turns: care.ahead * seats,
            ..care.bounds
        };
        for (policy, bounds) in [
            (Policy::Plain, near),
            (Policy::Quick, near),
            (Policy::Quick, care.bounds),
            (Policy::Bots(Settings::NORMAL.untimed()), care.bounds),
        ] {
            let begun = Instant::now();
            let ends: Vec<_> = (0..4)
                .filter_map(|world| {
                    let table = judge::redealt(&spot.engine, seat, seed, world);
                    play_on(table, spot.chosen.clone(), seat, policy, seed, bounds)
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
        let (games, records) = read(&args[1..]);
        return tell(&records, games);
    }
    if args.first().is_some_and(|first| first == "confirm") {
        return confirm(&args[1..]);
    }
    let number = |at: usize, default: u64| args.get(at).map_or(default, |a| a.parse().unwrap());
    let (mode, level) = (args[0].as_str(), args[1].as_str());
    match args.get(2).map(String::as_str) {
        Some("show") => shown(mode, level, number(3, 1), number(4, 0) as usize),
        Some("planted") => planted(mode, number(3, 10), number(4, 1)),
        Some("cost") => cost(mode, level, number(3, 1)),
        _ => run(mode, level, number(3, 10), number(4, 1), number(5, 4)),
    }
}
