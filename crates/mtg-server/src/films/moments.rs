//! Where the moments of a film come from (`docs/replays.md`, Moments).

use mtg_engine::{Event, GameSetup};
use mtg_protocol::rest::{ReplayMoment, ReplayReaction};
use mtg_stats::Table;

/// The stretches of the game of `setup` worth seeing again, in order, by the numbers of `steps`; none for a table the
/// stats cannot count. Those others showed `reactions` to weigh more. It runs on the film's thread, once for each film.
pub(super) fn find(
    setup: &GameSetup,
    steps: &[&[Event]],
    reactions: &[ReplayReaction],
) -> Vec<ReplayMoment> {
    Table::from_setup(setup).map_or_else(
        |_| Vec::new(),
        |table| mtg_stats::moments_reacted(&table, steps.iter().copied().flatten(), reactions),
    )
}

#[cfg(test)]
mod tests {
    //! Goal: the moments a film asks for lie inside its steps in the order they happen and close with the end of the game, for bot games of two to four seats, and a film of a part of a game has no end among them.
    #![allow(clippy::unwrap_used)]
    use mtg_protocol::rest::MomentKind;
    use mtg_testkit::{fuzz_setup, play_game};
    use rstest::rstest;

    use super::*;
    use crate::replay::cut;

    #[rstest]
    fn the_moments_lie_in_the_steps(#[values(2, 3, 4)] seats: usize, #[values(1, 2)] seed: u64) {
        let setup = fuzz_setup(seats, seed);
        let events = play_game(setup.clone(), seed).unwrap().events;
        let steps = cut(&events);
        let found = find(&setup, &steps, &[]);
        let last = found.last().unwrap();
        assert_eq!(last.kind, MomentKind::End);
        assert_eq!(usize::try_from(last.to).unwrap(), steps.len() - 1);
        assert!(found.iter().all(|one| one.from <= one.to));
        assert!(found.windows(2).all(|two| two[0].to <= two[1].to));

        let part = find(&setup, &steps[..steps.len() / 2], &[]);
        assert!(part.iter().all(|one| one.kind != MomentKind::End));
    }
}
