//! Random games over mixed crowds (`mtg_testkit::crowd::mixed`) as one number for each: `cargo run --release -p mtg-testkit
//! --example crowd_walk -- [seeds] [creatures] [answers]` folds the state hash after every answer, with the question asked
//! next, so two builds that print the same lines played the same games.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::hash::{DefaultHasher, Hash, Hasher};

use mtg_engine::Engine;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::crowd;
use mtg_testkit::harness::{PlayOptions, bots_for};

fn main() {
    let given: Vec<u64> = std::env::args()
        .skip(1)
        .map(|n| n.parse().unwrap())
        .collect();
    let at = |index: usize, otherwise: u64| given.get(index).copied().unwrap_or(otherwise);
    let (seeds, count, most) = (at(0, 20), at(1, 30), at(2, 400));
    for seed in 0..seeds {
        let setup = crowd::mixed(seed, usize::try_from(count).unwrap()).unwrap();
        let mut engine = Engine::new(setup).unwrap();
        let mut bots = bots_for(crowd::SEATS, seed, PlayOptions::default());
        let (mut hasher, mut answers, mut most_permanents) = (DefaultHasher::new(), 0, 0);
        while let Some(decision) = engine.decision().cloned() {
            if answers == most {
                break;
            }
            let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
            if let Err(error) = apply_answer(&mut engine, &decision, answer) {
                println!("seed {seed}: {error}");
                break;
            }
            answers += 1;
            engine.state_hash().hash(&mut hasher);
            let asked = serde_json::to_string(&engine.decision()).unwrap();
            asked.hash(&mut hasher);
            let here = engine
                .state()
                .zone(mtg_engine::zones::Zone::Battlefield)
                .len();
            most_permanents = most_permanents.max(here);
        }
        println!(
            "seed {seed}: {answers} answers, {} events, {most_permanents} permanents, {:016x}",
            engine.events().len(),
            hasher.finish()
        );
    }
}
