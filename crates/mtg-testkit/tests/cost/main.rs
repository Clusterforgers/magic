//! Goal: an engine answer and a pass for a seat make no more allocations than the Profile of `docs/performance.md` holds
//! them to: the first answers of a seeded four-seat Commander bot game, each counted as the engine applies it. dhat
//! counts the whole process, so this family is a binary of its own with this one test (`docs/testing.md`).

use mtg_engine::Engine;
use mtg_engine::decision::{Answer, PriorityAction};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::harness::{PlayOptions, bots_for};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

/// Seats at the table.
const SEATS: usize = 4;

/// The answers counted: the first turns of the game, few enough for dhat, which records where each allocation is made.
const ANSWERS: u64 = 600;

/// The most allocations an answer may make on average.
const PER_ANSWER: u64 = 350;

/// The most allocations a priority pass may make on average.
const PER_PASS: u64 = 340;

#[test]
fn an_answer_and_a_pass_stay_within_their_allocations() {
    let setup = mtg_testkit::commander_fuzz_setup(SEATS, 0).unwrap();
    let mut bots = bots_for(SEATS, 0, PlayOptions::default());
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
