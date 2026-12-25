//! The steps of a replay: a finished game's log cut where something happened, and projected for one viewer.

use mtg_core::ids::PlayerId;
use mtg_engine::{EngineError, Event, GameSetup, replay};
use mtg_protocol::{EventBatch, ProtocolError, StepProjector};
pub use mtg_stats::cut;
use thiserror::Error;

/// Why a log could not be replayed.
#[derive(Debug, Error)]
pub enum ReplayError {
    /// The log does not apply to the game's setup.
    #[error("the log does not replay: {0}")]
    Engine(#[from] EngineError),
    /// A step could not be projected.
    #[error("a step could not be projected: {0}")]
    Protocol(#[from] ProtocolError),
    /// The steps could not be written as JSON.
    #[error("the steps could not be written: {0}")]
    Json(#[from] serde_json::Error),
    /// A page could not be compressed.
    #[error("a page could not be compressed: {0}")]
    Pack(#[from] std::io::Error),
}

/// The steps of the game of `setup` whose log is `events`, as `viewer` sees them: the first at `from_seq` 0 starts the
/// view and each later one folds into it, exactly as the batches a client of that seat (or a spectator, for a viewer
/// past the last seat) was sent.
pub fn steps(
    setup: &GameSetup,
    events: &[Event],
    viewer: PlayerId,
) -> Result<Vec<EventBatch>, ReplayError> {
    let mut projector = StepProjector::new(replay(setup, &[])?, vec![viewer], 0);
    let batches: Result<Vec<_>, _> = cut(events)
        .into_iter()
        .map(|step| projector.step(step))
        .collect();
    Ok(batches?.into_iter().flatten().collect())
}

/// How many steps one page of a replay holds.
pub const PAGE_STEPS: usize = 50;

#[cfg(test)]
mod tests {
    //! Goal: the steps of a replay are the whole log in order, and folded one after the other they end in exactly the view the viewer has of the final state, for every seat and a spectator of 2 to 4-seat bot games; a spectator's steps name no card of a hand.
    #![allow(clippy::unwrap_used)]
    use mtg_protocol::{StateView, spectator_viewer};
    use mtg_testkit::{fuzz_setup, play_game};
    use rstest::rstest;

    use super::*;

    fn game(seats: usize, seed: u64) -> (GameSetup, Vec<Event>) {
        let setup = fuzz_setup(seats, seed);
        let outcome = play_game(setup.clone(), seed).unwrap();
        (setup, outcome.events)
    }

    #[rstest]
    fn the_steps_fold_into_the_final_view(
        #[values(2, 3, 4)] seats: usize,
        #[values(1, 2)] seed: u64,
    ) {
        let (setup, events) = game(seats, seed);
        let last = replay(&setup, &events).unwrap();
        let cuts = cut(&events);
        assert_eq!(cuts.concat(), events);
        let viewers = (0..seats)
            .map(PlayerId::from_index)
            .chain([spectator_viewer(&last)]);
        for viewer in viewers {
            let batches = steps(&setup, &events, viewer).unwrap();
            assert_eq!(batches.len(), cuts.len());
            let mut view = StateView::from_first_batch(&batches[0]).unwrap();
            for batch in &batches[1..] {
                view.apply(batch);
            }
            assert_eq!(view, StateView::for_player(&last, viewer), "{viewer:?}");
        }
    }

    #[test]
    fn a_spectator_sees_no_hand() {
        let (setup, events) = game(3, 4);
        let spectator = spectator_viewer(&replay(&setup, &[]).unwrap());
        for batch in steps(&setup, &events, spectator).unwrap() {
            assert!(
                batch
                    .objects
                    .iter()
                    .all(|object| !matches!(object.zone, mtg_engine::zones::Zone::Hand(_)))
            );
        }
    }
}
