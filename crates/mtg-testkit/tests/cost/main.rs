//! Goal: an engine answer and a pass for a seat make no more allocations than the Profile of `docs/performance.md` holds
//! them to: the first answers of a seeded four-seat bot game of fixed synthetic decks, which no corpus card changes, each
//! counted as the engine applies it. dhat counts the whole process, so this family is a binary of its own with this one
//! test (`docs/testing.md`).

use std::sync::Arc;

use mtg_engine::decision::{Answer, PriorityAction};
use mtg_engine::format::Normal;
use mtg_engine::rng::GameRng;
use mtg_engine::{Engine, GameSetup};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::decks::{keyword_deck, random_deck, spell_deck, trigger_deck};
use mtg_testkit::harness::{PlayOptions, bots_for};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

/// Seats at the table.
const SEATS: usize = 4;

/// The answers counted: the first turns of the game, few enough for dhat, which records where each allocation is made.
const ANSWERS: u64 = 600;

/// The most allocations an answer may make on average.
const PER_ANSWER: u64 = 140;

/// The most allocations a priority pass may make on average.
const PER_PASS: u64 = 135;

/// The seed of the game and of its decks.
const SEED: u64 = 0;

/// The table: one seat each with the synthetic trigger, spell, keyword and plain decks of `mtg-testkit`, built from
/// `SEED` alone, so the count moves only with the engine.
fn table() -> GameSetup {
    let builders: [fn(&mut GameRng) -> Vec<_>; SEATS] =
        [trigger_deck, spell_deck, keyword_deck, random_deck];
    let decks = (0u64..)
        .zip(builders)
        .map(|(seat, deck)| deck(&mut GameRng::substream(SEED, 9_000 + seat)))
        .collect();
    GameSetup::new(Arc::new(Normal), SEED, decks)
}

#[test]
fn an_answer_and_a_pass_stay_within_their_allocations() {
    let setup = table();
    let mut bots = bots_for(SEATS, SEED, PlayOptions::default());
    let mut engine = Engine::new(setup).unwrap();
    let _profiler = dhat::Profiler::builder().testing().build();
    let pass = Answer::Priority(PriorityAction::Pass);
    let (mut answers, mut made, mut passes, mut passing) = (0u64, 0u64, 0u64, 0u64);
    while answers < ANSWERS {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
        let declines = answer == pass;
        let before = dhat::HeapStats::get().total_blocks;
        apply_answer(&mut engine, &decision, answer).unwrap();
        let blocks = dhat::HeapStats::get().total_blocks - before;
        answers += 1;
        made += blocks;
        if declines {
            passes += 1;
            passing += blocks;
        }
    }
    assert!(passes > 0, "no seat passed in {answers} answers");
    let (per_answer, per_pass) = (made / answers, passing / passes);
    println!("{answers} answers: {per_answer} allocations each; {passes} passes: {per_pass} each");
    assert!(
        per_answer <= PER_ANSWER,
        "an answer makes {per_answer} allocations on average, more than {PER_ANSWER}"
    );
    assert!(
        per_pass <= PER_PASS,
        "a pass makes {per_pass} allocations on average, more than {PER_PASS}"
    );
}
