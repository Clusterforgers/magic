//! Goal: random games over crowds of tokens alike and mixed (triggers of their own and on others, statics, counters, sweeps, doublers) play to the same state however they are kept: a debug build holds every kept layer, list, watcher and board to a fresh one at each event, the log replays to the same state, and the same seed gives the same game.
#![allow(clippy::unwrap_used)]

use mtg_engine::{Engine, replay};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::crowd;
use mtg_testkit::harness::{PlayOptions, bots_for};
use rstest::rstest;

/// The state hash after each answer of a game of `seed`.
fn played(seed: u64, creatures: usize, answers: usize) -> (Engine, Vec<u64>) {
    let setup = crowd::mixed(seed, creatures).unwrap();
    let mut engine = Engine::new(setup).unwrap();
    let mut bots = bots_for(crowd::SEATS, seed, PlayOptions::default());
    let mut hashes = Vec::new();
    while hashes.len() < answers {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
        apply_answer(&mut engine, &decision, answer).unwrap();
        hashes.push(engine.state_hash());
    }
    (engine, hashes)
}

#[rstest]
fn games_over_a_crowd_are_the_same_however_they_are_kept(
    #[values(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11)] seed: u64,
    #[values((12, 160), (40, 60))] (creatures, answers): (usize, usize),
) {
    let (engine, hashes) = played(seed, creatures, answers);
    assert_ne!(hashes.len(), 0);
    let replayed = replay(engine.setup(), engine.events()).unwrap();
    assert_eq!(replayed.state_hash(), engine.state_hash());
    if creatures < 20 {
        assert_eq!(played(seed, creatures, answers).1, hashes);
    }
}
