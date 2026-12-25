//! The answers that cost the engine most: plays seeded four-seat Commander bot games several times over, takes the
//! fastest of each answer's times and prints the slowest answers with what they did (`docs/performance.md`, Profile):
//! `slow_answers [games] [first seed] [rounds] [shown] [--few N]`: `--few` counts only answers of at most N events.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

use std::time::{Duration, Instant};

use mtg_engine::Engine;
use mtg_engine::zones::Zone;
use mtg_testkit::RandomBot;
use mtg_testkit::bot::apply_answer;

/// Answers a game gets at most.
const ANSWERS: usize = 6000;

/// One answer of a game and its fastest time.
struct Timed {
    took: Duration,
    events: usize,
    what: String,
}

/// The name of the event's kind.
fn kind(event: &mtg_engine::Event) -> String {
    let text = format!("{event:?}");
    text.split([' ', '(']).next().unwrap_or_default().to_owned()
}

fn play(seed: u64, rounds: usize) -> Vec<Timed> {
    let mut timed: Vec<Timed> = Vec::new();
    for round in 0..rounds {
        let setup = mtg_testkit::commander_fuzz_setup(4, seed).expect("the decks build");
        let mut engine = Engine::new(setup).expect("the game starts");
        let mut bot = RandomBot::new(seed, 1);
        for at in 0..ANSWERS {
            let Some(decision) = engine.decision().cloned() else {
                break;
            };
            let answer = bot.choose_in(&decision, engine.state());
            let said = (round == 0).then(|| format!("{answer:?}"));
            let started = Instant::now();
            let Ok(events) = apply_answer(&mut engine, &decision, answer) else {
                break;
            };
            let took = started.elapsed();
            if let Some(said) = said {
                let kinds: Vec<String> = events.iter().take(8).map(kind).collect();
                let state = engine.state();
                timed.push(Timed {
                    took,
                    events: events.len(),
                    what: format!(
                        "seed {seed} answer {at} turn {} {:?}, {} permanents, {} on the stack: {} {} -> {}",
                        state.turn().number(),
                        state.turn().step(),
                        state.zone(Zone::Battlefield).len(),
                        state.stack().len(),
                        decision.kind.name(),
                        said.chars().take(90).collect::<String>(),
                        kinds.join(" "),
                    ),
                });
            } else if let Some(held) = timed.get_mut(at) {
                held.took = held.took.min(took);
            }
        }
    }
    timed
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let few = args
        .iter()
        .position(|a| a == "--few")
        .and_then(|at| args.get(at + 1))
        .and_then(|n| n.parse::<usize>().ok());
    let numbers: Vec<u64> = args
        .iter()
        .take_while(|a| *a != "--few")
        .filter_map(|a| a.parse().ok())
        .collect();
    let games = numbers.first().copied().unwrap_or(4);
    let first = numbers.get(1).copied().unwrap_or(0);
    let rounds = usize::try_from(numbers.get(2).copied().unwrap_or(3)).unwrap();
    let shown = usize::try_from(numbers.get(3).copied().unwrap_or(20)).unwrap();
    let mut all: Vec<Timed> = (first..first + games)
        .flat_map(|seed| play(seed, rounds))
        .collect();
    let total: Duration = all.iter().map(|timed| timed.took).sum();
    let count = all.len();
    all.retain(|timed| few.is_none_or(|most| timed.events <= most));
    all.sort_by_key(|timed| std::cmp::Reverse(timed.took));
    println!("{count} answers in {total:.2?}");
    for timed in all.iter().take(shown) {
        println!(
            "{:>9.2?} {:>4} events  {}",
            timed.took, timed.events, timed.what
        );
    }
}
