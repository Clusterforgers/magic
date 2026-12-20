//! Plays seeded bot games of several deck families and prints a digest of every decision offered, answer given and
//! event that followed, and the time spent: `priority_digest [games] [family...]`. The digest stays the same while the
//! games do, so a change that only makes the engine faster keeps it (`docs/performance.md`, Bot games).
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use mtg_engine::Engine;
use mtg_engine::setup::GameSetup;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::harness::{PlayOptions, bots_for};

/// A family of seeded tables: its name and its setup for a seat count and a seed.
type Family = (&'static str, fn(usize, u64) -> GameSetup);

/// The families played, plain decks first, then the cards that change spells, costs and the layers, then those that
/// trigger and replace from other zones than the battlefield.
const FAMILIES: &[Family] = &[
    ("fuzz", mtg_testkit::fuzz_setup),
    ("card_grants", mtg_testkit::card_grants_fuzz_setup),
    ("statics", |p, s| {
        mtg_testkit::statics_fuzz_setup(p, s).unwrap()
    }),
    ("group_static", |p, s| {
        mtg_testkit::group_static_fuzz_setup(p, s).unwrap()
    }),
    ("conditional_static", |p, s| {
        mtg_testkit::conditional_static_fuzz_setup(p, s).unwrap()
    }),
    ("reduction", |p, s| {
        mtg_testkit::reduction_fuzz_setup(p, s).unwrap()
    }),
    ("more_reduction", |p, s| {
        mtg_testkit::more_reduction_fuzz_setup(p, s).unwrap()
    }),
    ("improvise", mtg_testkit::improvise_fuzz_setup),
    ("help", mtg_testkit::help_fuzz_setup),
    ("cost", mtg_testkit::cost_fuzz_setup),
    ("rules", |p, s| mtg_testkit::rules_fuzz_setup(p, s).unwrap()),
    ("layers", |p, s| {
        mtg_testkit::layers_fuzz_setup(p, s).unwrap()
    }),
    ("commander", |p, s| {
        mtg_testkit::commander_fuzz_setup(p, s).unwrap()
    }),
    ("face", mtg_testkit::face_fuzz_setup),
    ("mutate", mtg_testkit::mutate_fuzz_setup),
    ("cast_way", mtg_testkit::cast_way_fuzz_setup),
    ("alt_cast", mtg_testkit::alt_cast_fuzz_setup),
    ("graveyard", mtg_testkit::graveyard_fuzz_setup),
    ("granted", mtg_testkit::granted_fuzz_setup),
    ("grant", |p, s| mtg_testkit::grant_fuzz_setup(p, s).unwrap()),
    ("paid", |p, s| mtg_testkit::paid_fuzz_setup(p, s).unwrap()),
    ("tax", mtg_testkit::tax_fuzz_setup),
    ("split_second", mtg_testkit::split_second_fuzz_setup),
    ("triggered", |p, s| {
        mtg_testkit::triggered_fuzz_setup(p, s).unwrap()
    }),
    ("zones", |p, s| mtg_testkit::zones_fuzz_setup(p, s).unwrap()),
    ("dredge", mtg_testkit::dredge_fuzz_setup),
    ("cipher", |p, s| {
        mtg_testkit::cipher_fuzz_setup(p, s).unwrap()
    }),
    ("exile_until", |p, s| {
        mtg_testkit::exile_until_fuzz_setup(p, s).unwrap()
    }),
    ("hideaway", |p, s| {
        mtg_testkit::hideaway_fuzz_setup(p, s).unwrap()
    }),
    ("counters", |p, s| {
        mtg_testkit::counters_fuzz_setup(p, s).unwrap()
    }),
    ("entered", |p, s| {
        mtg_testkit::entered_fuzz_setup(p, s).unwrap()
    }),
    ("protect", |p, s| {
        mtg_testkit::protect_fuzz_setup(p, s).unwrap()
    }),
    ("multiply", mtg_testkit::multiply_fuzz_setup),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games: u64 = args.first().and_then(|a| a.parse().ok()).unwrap_or(6);
    let named: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let started = Instant::now();
    let mut all = DefaultHasher::new();
    let mut decisions = 0usize;
    for (name, setup) in FAMILIES {
        if !named.is_empty() && !named.contains(name) {
            continue;
        }
        let mut family = DefaultHasher::new();
        let begun = Instant::now();
        for players in [2, 4] {
            for seed in 0..games {
                let answers = play(setup(players, seed), players, seed, &mut family);
                decisions += answers;
            }
        }
        let value = family.finish();
        value.hash(&mut all);
        println!(
            "{name:<20} digest {value:016x} {:>6.2}s",
            begun.elapsed().as_secs_f64()
        );
    }
    println!(
        "total {decisions} answers, digest {:016x}, {:.2}s",
        all.finish(),
        started.elapsed().as_secs_f64()
    );
}

/// Plays one game to the end (or 4000 answers), hashing every decision, answer and event into `digest`; returns the
/// answers given.
fn play(setup: GameSetup, players: usize, seed: u64, digest: &mut DefaultHasher) -> usize {
    let mut bots = bots_for(players, seed, PlayOptions::default());
    let mut engine = Engine::new(setup).unwrap();
    let mut answers = 0;
    while let Some(decision) = engine.decision().cloned() {
        if answers > 4000 {
            break;
        }
        format!("{decision:?}").hash(digest);
        let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
        format!("{answer:?}").hash(digest);
        let Ok(events) = apply_answer(&mut engine, &decision, answer) else {
            "error".hash(digest);
            break;
        };
        format!("{events:?}").hash(digest);
        answers += 1;
    }
    answers
}
