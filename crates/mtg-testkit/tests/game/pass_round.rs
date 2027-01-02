//! Goal: a round of passes taken at once leaves the table, the log and the next question that so many single passes leave,
//! at every priority of whole games with an empty stack, and nobody passes at once over an object that waits there.
#![allow(clippy::unwrap_used)]

use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::{Level, SeatBrain, brain};
use mtg_testkit::sense::decks::{Mode, table};
use rstest::rstest;

/// Passes one by one, `passes` times.
fn one_by_one(engine: &mut Engine, passes: usize) {
    for _ in 0..passes {
        let asked = engine.decision().cloned().unwrap();
        assert!(matches!(asked.kind, DecisionKind::Priority(_)), "{asked:?}");
        apply_answer(engine, &asked, Answer::Priority(PriorityAction::Pass)).unwrap();
    }
}

#[rstest]
#[case::a_pod(Mode::Pod, 2_908_000, 20)]
#[case::another_pod(Mode::Pod, 2_908_001, 20)]
#[case::a_duel(Mode::Duel, 2_908_002, 14)]
#[case::two_headed_giant(Mode::Giant, 2_908_003, 12)]
fn a_round_of_passes_is_as_many_single_ones(
    #[case] mode: Mode,
    #[case] seed: u64,
    #[case] turns: u32,
) {
    let mut engine = Engine::new(table(mode, seed).unwrap()).unwrap();
    let seats = engine.state().players().len();
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
        .map(|seat| brain(Level::Easy, seed, PlayerId::from_index(seat), false))
        .collect();
    let (mut rounds, mut refused) = (0, 0);
    while let Some(asked) = engine.decision().cloned() {
        if engine.state().turn().number() > turns {
            break;
        }
        let mut at_once = engine.clone();
        let passed = at_once.pass_round().unwrap();
        if passed == 0 {
            let asks = matches!(asked.kind, DecisionKind::Priority(_));
            assert!(!asks || !engine.state().stack().is_empty(), "{asked:?}");
            refused += 1;
            assert_eq!(at_once.decision(), engine.decision());
        } else {
            let mut singly = engine.clone();
            one_by_one(&mut singly, passed);
            assert_eq!(at_once.state().state_hash(), singly.state().state_hash());
            assert_eq!(at_once.decision(), singly.decision(), "turn {turns}");
            assert_eq!(at_once.events().len(), singly.events().len());
            rounds += 1;
        }
        let answer = brains[asked.player.index()].choose(&asked, Some(&engine));
        apply_answer(&mut engine, &asked, answer).unwrap();
    }
    assert!(rounds > 50 && refused > 5, "{rounds} {refused}");
}
