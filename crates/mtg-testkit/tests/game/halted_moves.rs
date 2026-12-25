//! Goal: an answer on a crowded board that nobody waits for any more ends at whatever moment it is given up, also while it works out the layers, detects triggers or lists options, and leaves nothing behind on its thread: the same answer on another copy of the game gives the events it always gives.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use mtg_core::halt::{Halt, caught, until};
use mtg_engine::Engine;
use mtg_engine::decision::Answer;
use mtg_testkit::PlayOptions;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::harness::bots_for;
use mtg_testkit::stress::Board;
use rstest::rstest;

/// The answers of each board that are given up.
const ANSWERS: usize = 6;

/// `answer` on a copy of `engine`: the events after it, `None` when the halt came first.
fn played(engine: &Engine, answer: &Answer, halt: Option<Halt>) -> Option<usize> {
    let mut copy = engine.clone();
    let decision = copy.decision().cloned().unwrap();
    let mut play = || {
        apply_answer(&mut copy, &decision, answer.clone()).unwrap();
        copy.decision();
        copy.events().len()
    };
    match halt {
        Some(halt) => caught(|| until(halt, &mut play)),
        None => Some(play()),
    }
}

#[rstest]
fn a_move_given_up_ends_and_leaves_its_thread_clean(
    #[values(Board::Mixed, Board::Triggers, Board::Auras)] board: Board,
) {
    let seed = 3;
    let mut engine = Engine::new(board.setup(2, 24).unwrap()).unwrap();
    let mut bots = bots_for(2, seed, PlayOptions::default());
    for at in 0..ANSWERS {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
        let begun = Instant::now();
        let whole = played(&engine, &answer, None);
        let long = begun.elapsed();
        let flag = Arc::new(AtomicBool::new(true));
        assert_eq!(
            played(&engine, &answer, Some(Halt::when(flag))),
            None,
            "answer {at}: a move given up before it began"
        );
        for part in [8, 4, 2] {
            let halt = Halt::at(Instant::now() + long / part);
            let ended = played(&engine, &answer, Some(halt));
            assert!(ended.is_none() || ended == whole, "answer {at}");
            assert_eq!(played(&engine, &answer, None), whole, "answer {at}");
        }
        let late = Halt::at(Instant::now() + Duration::from_secs(600));
        assert_eq!(played(&engine, &answer, Some(late)), whole, "answer {at}");
        apply_answer(&mut engine, &decision, answer).unwrap();
    }
}
