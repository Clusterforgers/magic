//! How long a timed bot thinks among thousands of permanents: `cargo run --release -p mtg-testkit --example
//! crowd_thought -- <normal|hard|veryhard> <table|all> [permanents] [answers]` lays each table of
//! `mtg_testkit::crowd::Throng`, lets bots at every seat answer on the clock of a live table and prints the longest
//! thoughts by kind of question, and those of the engine itself. `SLOW=<ms>` names each thought past so many
//! milliseconds (2,000).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::collections::BTreeMap;
use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_engine::zones::Zone;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::{Level, SeatBrain, brain};
use mtg_testkit::crowd::Throng;
use mtg_testkit::stopwatch::Stopwatch;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let level = match args.first().map_or("normal", String::as_str) {
        "normal" => Level::Normal,
        "hard" => Level::Hard,
        "veryhard" => Level::VeryHard,
        other => panic!("unknown level {other}"),
    };
    let name = args.get(1).map_or("all", String::as_str);
    let count: usize = args.get(2).map_or(3_000, |n| n.parse().unwrap());
    let answers: usize = args.get(3).map_or(12, |n| n.parse().unwrap());
    let slow = std::env::var("SLOW").map_or(2_000, |ms| ms.parse().unwrap());
    for throng in Throng::ALL {
        if name != "all" && name != throng.name() {
            continue;
        }
        let clock = Stopwatch::start();
        let mut engine = Engine::new(throng.setup(count).unwrap()).unwrap();
        println!(
            "{} {} permanents, laid in {:.1?}",
            throng.name(),
            engine.state().zone(Zone::Battlefield).len(),
            clock.worked()
        );
        let mut brains: Vec<Box<dyn SeatBrain>> = (0..engine.state().players().len())
            .map(|seat| brain(level, 11, PlayerId::from_index(seat), true))
            .collect();
        let mut kinds: BTreeMap<&'static str, (usize, Duration, Duration)> = BTreeMap::new();
        for _ in 0..answers {
            let Some(decision) = engine.decision().cloned() else {
                break;
            };
            let clock = Stopwatch::start();
            let answer = brains[decision.player.index()].choose(&decision, Some(&engine));
            let thought = clock.worked();
            if thought > Duration::from_millis(slow) {
                let text: String = format!("{answer:?}").chars().take(120).collect();
                println!(
                    "  {thought:.1?} {:?} seat {} {}: {text}",
                    engine.state().turn().step(),
                    decision.player.index(),
                    decision.kind.name()
                );
            }
            let clock = Stopwatch::start();
            if let Err(error) = apply_answer(&mut engine, &decision, answer) {
                println!("  refused: {error}");
                break;
            }
            let row = kinds.entry(decision.kind.name()).or_default();
            *row = (row.0 + 1, row.1.max(thought), row.2.max(clock.worked()));
        }
        for (kind, (asked, thought, work)) in kinds {
            println!("  {kind}: {asked} asked, longest thought {thought:.1?}, engine {work:.1?}");
        }
    }
}
