//! How often does today's code still play the games of an older one? `cargo run --release -p mtg-stats --example agree --
//! write <folder> [games] [first seed] [threads]` plays bot games of every kind of table and writes each with its film;
//! `-- check <folder> [threads]`, run from another version of the code, plays the logs again beside the films
//! (`mtg_stats::agree`) and prints how far each agrees and how long that took. The writing half builds on older code too:
//! copy this file there without its `check` half.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::{Event, GameSetup};
use mtg_protocol::events::StepProjector;
use mtg_stats::cut;
use mtg_testkit::brain::Level;
use serde_json::{Value, json};

#[path = "../tests/it/common.rs"]
#[allow(dead_code)]
mod common;

const KINDS: [&str; 5] = ["duel", "four", "giant", "commander", "boss"];

fn setup(kind: &str, seed: u64) -> GameSetup {
    let teams = |teams| HouseRules {
        teams: Some(teams),
        ..HouseRules::default()
    };
    match kind {
        "duel" => common::duels(2, seed, HouseRules::default()),
        "four" => common::duels(4, seed, HouseRules::default()),
        "giant" => common::duels(4, seed, teams(Teams::even(TeamMode::TwoHeadedGiant, 2, 2))),
        "commander" => common::commanders(4, seed),
        _ => {
            let mut table = Teams::even(TeamMode::Teams, 2, 2);
            table.seats = vec![0, 0, 0, 1];
            let mut setup = common::commanders(4, seed).with_house_rules(teams(table));
            setup.players[3].life = Some(110);
            setup
        }
    }
}

/// Runs `work` for `0..count` on `threads` threads.
fn spread(count: usize, threads: usize, work: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    if at >= count {
                        return;
                    }
                    work(at);
                }
            });
        }
    });
}

fn write(folder: &Path, games: usize, first: usize, threads: usize) {
    std::fs::create_dir_all(folder).unwrap();
    spread(games, threads, |at| {
        let kind = KINDS[at % KINDS.len()];
        let seed = (first + at) as u64;
        let level = if at % KINDS.len() < 3 {
            Level::Normal
        } else {
            Level::Easy
        };
        let Ok(game) = std::panic::catch_unwind(|| common::bots(level, setup(kind, seed), seed))
        else {
            return println!("{kind} {seed}: FAILED");
        };
        let start = mtg_engine::replay(&game.setup, &[]).unwrap();
        let seats = game.setup.players.len();
        let viewers = (0..=seats).map(PlayerId::from_index).collect();
        let mut projector = StepProjector::new(start, viewers, 0);
        let mut film = vec![Vec::new(); seats + 1];
        for step in cut(&game.events) {
            for (viewer, batch) in projector.step(step).unwrap().into_iter().enumerate() {
                film[viewer].push(batch);
            }
        }
        println!("{kind} {seed}: {} steps", film[0].len());
        let body = json!({ "events": game.events, "film": film });
        let file = std::fs::File::create(folder.join(format!("{kind}-{seed}.json"))).unwrap();
        serde_json::to_writer(std::io::BufWriter::new(file), &body).unwrap();
    });
}

// The half that needs `mtg_stats::agree`.

struct Film(Vec<Vec<Value>>);

impl mtg_stats::Filmed for Film {
    fn page(&mut self, viewer: usize, page: usize) -> Option<Vec<Value>> {
        self.0[viewer].chunks(50).nth(page).map(<[Value]>::to_vec)
    }
}

fn check(folder: &Path, threads: usize) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    let told: Mutex<Vec<(f64, u128, u128)>> = Mutex::default();
    spread(files.len(), threads, |at| {
        let name = files[at].file_stem().unwrap().to_str().unwrap().to_owned();
        let (kind, seed) = name.split_once('-').unwrap();
        let text = std::fs::read_to_string(&files[at]).unwrap();
        let mut body: Value = serde_json::from_str(&text).unwrap();
        let film: Vec<Vec<Value>> = serde_json::from_value(body["film"].take()).unwrap();
        let events: Vec<Event> = match serde_json::from_value(body["events"].take()) {
            Ok(events) => events,
            Err(error) => {
                told.lock().unwrap().push((0.0, 0, 0));
                return println!("{name}: the log is not read: {error}");
            }
        };
        let setup = setup(kind, seed.parse().unwrap());
        let start = Instant::now();
        let agreement = mtg_stats::agree(&setup, &events, &mut Film(film), 50, &|| {});
        let checked = start.elapsed().as_millis();
        // What opening the game costs: the engine from the log up to its middle.
        let middle = agreement
            .ends
            .get(agreement.ends.len() / 2)
            .copied()
            .unwrap_or(0);
        let start = Instant::now();
        let resumed = mtg_engine::Engine::resume(setup, events[..middle].to_vec()).is_ok();
        let opened = start.elapsed().as_millis();
        let share = agreement.ends.len() as f64 / agreement.steps.max(1) as f64;
        println!(
            "{name}: {} of {} steps, checked in {checked} ms, opened in {opened} ms ({resumed}) {}",
            agreement.ends.len(),
            agreement.steps,
            agreement.detail.unwrap_or_default()
        );
        told.lock().unwrap().push((share, checked, opened));
    });
    let told = told.into_inner().unwrap();
    let whole = told.iter().filter(|one| one.0 >= 1.0).count();
    let mean = told.iter().map(|one| one.0).sum::<f64>() / told.len().max(1) as f64;
    let median = |of: fn(&(f64, u128, u128)) -> u128| {
        let mut all: Vec<u128> = told.iter().map(of).collect();
        all.sort_unstable();
        (all.get(all.len() / 2).copied(), all.last().copied())
    };
    println!(
        "{whole} of {} games agree whole, {:.0} % of all steps on average; check {:?} ms, open {:?} ms (median, longest)",
        told.len(),
        mean * 100.0,
        median(|one| one.1),
        median(|one| one.2)
    );
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let number =
        |at: usize, usual: usize| words.get(at).map_or(usual, |word| word.parse().unwrap());
    let folder = Path::new(words.get(1).expect("a folder"));
    match words[0].as_str() {
        "write" => write(folder, number(2, 100), number(3, 1), number(4, 4)),
        _ => check(folder, number(2, 1)),
    }
}
