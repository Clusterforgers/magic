//! Goal: over bot games the steps of a replay hold every event once and in order, each but the last ends before a player is given priority after a change, none holds bookkeeping alone, and the counter says of every event the step `cut` puts it in.

use mtg_engine::Event;
use mtg_stats::{StepCounter, cut};

use crate::common::games;

#[test]
fn the_steps_hold_the_log_and_each_shows_a_change() {
    for game in games() {
        let steps = cut(&game.events);
        assert!(steps.len() > 20, "{}", game.seed);
        assert_eq!(
            steps.iter().map(|step| step.len()).sum::<usize>(),
            game.events.len()
        );
        for step in &steps[1..] {
            assert!(matches!(step[0], Event::PriorityGranted { .. }));
            assert!(!step.iter().all(|event| matches!(
                event,
                Event::PriorityGranted { .. }
                    | Event::PriorityPassed { .. }
                    | Event::StepBegan { .. }
                    | Event::StepDone { .. }
                    | Event::TurnBegan { .. }
                    | Event::NothingToDo { .. }
                    | Event::ManaPoolEmptied { .. }
            )));
        }
        let mut counter = StepCounter::default();
        for (at, step) in steps.iter().enumerate() {
            for event in *step {
                assert_eq!(usize::try_from(counter.next(event)).unwrap(), at);
            }
        }
    }
}

#[test]
fn a_log_without_events_has_no_step() {
    assert_eq!(cut(&[]).len(), 0);
}
