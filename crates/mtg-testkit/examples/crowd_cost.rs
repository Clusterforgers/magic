//! What one move costs over a crowd of tokens alike: `cargo run --release -p mtg-testkit --example crowd_cost -- [crowd|all]
//! [tokens...]` plays each crowd of `mtg_testkit::crowd` at each size and prints the answers it took, their time in all, the
//! slowest and the events they made, with a digest of the game it ends in. An answer over `SECS` (60) is given up.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::time::{Duration, Instant};

use mtg_core::halt::{self, Halt};
use mtg_engine::Engine;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::crowd::Crowd;

fn main() {
    let mut args = std::env::args().skip(1);
    let wanted = args.next().unwrap_or_else(|| "all".to_owned());
    let sizes: Vec<usize> = args.map(|size| size.parse().unwrap()).collect();
    let sizes = if sizes.is_empty() {
        vec![100, 300, 1000, 3000]
    } else {
        sizes
    };
    let secs = std::env::var("SECS").map_or(60, |secs| secs.parse().unwrap());
    for crowd in Crowd::ALL {
        if wanted != "all" && wanted != crowd.name() {
            continue;
        }
        for &size in &sizes {
            play(crowd, size, Duration::from_secs(secs));
        }
    }
}

fn play(crowd: Crowd, size: usize, limit: Duration) {
    let mut engine = Engine::new(crowd.setup(size).unwrap()).unwrap();
    let (mut given, mut spent, mut slowest) = (0, Duration::ZERO, Duration::ZERO);
    while !crowd.is_over(&engine, given) {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = crowd.answer(&engine, &decision);
        let begun = Instant::now();
        let applied = halt::caught(|| {
            halt::until(Halt::at(begun + limit), || {
                apply_answer(&mut engine, &decision, answer).unwrap();
            })
        });
        let took = begun.elapsed();
        given += 1;
        spent += took;
        slowest = slowest.max(took);
        if applied.is_none() || spent > limit * 2 {
            println!(
                "{:<9} {size:>5}: GIVEN UP after {given} answers, {:.1} s, at {}",
                crowd.name(),
                spent.as_secs_f64(),
                decision.kind.name()
            );
            return;
        }
    }
    println!(
        "{:<9} {size:>5}: {given:>6} answers {:>10.1} ms, slowest {:>9.1} ms, {:>7} events, {:016x}, {} MB",
        crowd.name(),
        spent.as_secs_f64() * 1000.0,
        slowest.as_secs_f64() * 1000.0,
        engine.events().len(),
        engine.state_hash(),
        held_mb()
    );
}

/// The memory the process holds now, in MB; 0 where the system does not tell.
fn held_mb() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|line| line.starts_with("VmRSS"));
    let kb = line.and_then(|line| line.split_whitespace().nth(1)?.parse::<usize>().ok());
    kb.unwrap_or(0) / 1024
}
