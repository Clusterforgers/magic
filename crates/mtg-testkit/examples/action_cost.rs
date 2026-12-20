//! Engine cost per action: plays seeded Commander bot games as a server table does (the windows pass for idle seats,
//! no invariant checks) and prints the answers, events and wall time, which `perf stat` and callgrind divide by
//! (`docs/performance.md`, Profile): `action_cost [games] [seats] [first seed] [--invariants] [--setup] [--digest]`:
//! `--setup` builds the decks and plays nothing (the cost to subtract), `--invariants` checks every invariant as the test
//! campaigns do, `--digest` prints a digest of every event of the games, which a change that only makes the engine
//! faster keeps.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::cast_precision_loss)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use mtg_testkit::harness::{PlayOptions, play_game_with};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let invariants = args.iter().any(|a| a == "--invariants");
    let setup_only = args.iter().any(|a| a == "--setup");
    let digested = args.iter().any(|a| a == "--digest");
    let numbers: Vec<u64> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let games = numbers.first().copied().unwrap_or(4);
    let seats = usize::try_from(numbers.get(1).copied().unwrap_or(4)).unwrap();
    let first = numbers.get(2).copied().unwrap_or(0);
    let setups: Vec<_> = (first..first + games)
        .map(|seed| {
            (
                seed,
                mtg_testkit::commander_fuzz_setup(seats, seed).unwrap(),
            )
        })
        .collect();
    let options = PlayOptions {
        check_invariants: invariants,
        auto_pass: true,
        ..PlayOptions::default()
    };
    let started = Instant::now();
    let (mut answers, mut passes, mut events, mut turns) = (0, 0, 0, 0);
    let mut digest = DefaultHasher::new();
    for (seed, setup) in setups {
        if setup_only {
            continue;
        }
        match play_game_with(setup, seed, options) {
            Ok(outcome) => {
                answers += outcome.answers;
                passes += outcome.auto_passes;
                events += outcome.events.len();
                turns += outcome.turns;
                if digested {
                    format!("{:?}", outcome.events).hash(&mut digest);
                }
            }
            Err(failure) => {
                println!("seed {seed}: {}", failure.kind);
                format!("seed {seed}: {}", failure.kind).hash(&mut digest);
            }
        }
    }
    let secs = started.elapsed().as_secs_f64();
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    println!(
        "{games} games of {seats} seats: {answers} answers ({passes} passed by the windows), {events} events, {turns} turns; \
         {secs:.2} s, {:.0} us per answer; load {}",
        secs * 1e6 / answers.max(1) as f64,
        load.split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ")
    );
    if digested {
        println!("digest {:016x}", digest.finish());
    }
}
