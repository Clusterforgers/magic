//! Triggers that bring each other back before any of them resolves: nobody gets priority between them, so the priority
//! points of [`super::Watch`] never see the loop.

use std::collections::BTreeSet;

use super::How;
use crate::events::Event;
use crate::state::GameState;

/// Rounds of triggers in a row, each brought by the one before, that make a loop.
const ROUNDS: u32 = 20;

/// What an event does to the triggers that wait.
enum Move {
    Triggered,
    Put,
}

/// The abilities put on the stack since a player last had priority or a choice.
#[derive(Debug, Clone, Default)]
pub(crate) struct Circle {
    /// Triggers of the round being put on the stack that still wait.
    now: usize,
    /// Triggers that joined while it was.
    next: usize,
    rounds: u32,
    cards: BTreeSet<String>,
    /// Losses of the game replaced one after the other.
    spared: u32,
}

impl Circle {
    /// Notes what an answer given `how` brought; the names of the cards that circle once nothing but forced answers put
    /// [`ROUNDS`] rounds of triggers on the stack, each round triggered by the one before (CR 104.4b, 603.3b).
    pub(crate) fn note(
        &mut self,
        state: &GameState,
        how: How,
        events: &[Event],
    ) -> Option<Vec<String>> {
        for event in events {
            if let Event::AbilityPutOnStack(put) = event
                && let Some(source) = state.object(put.source.id)
            {
                self.cards.insert(source.card().name.clone());
            }
        }
        let moves = events.iter().filter_map(|event| match event {
            Event::AbilityTriggered(_) => Some(Move::Triggered),
            Event::AbilityPutOnStack(_) => Some(Move::Put),
            _ => None,
        });
        self.count(how, moves)
            .then(|| std::mem::take(&mut self.cards).into_iter().collect())
    }

    /// Notes a loss of the game that was replaced; whether as many in a row as make a loop were, which goes on without end
    /// (CR 104.4b; ruling of Lich's Mirror).
    pub(super) fn spared(&mut self) -> bool {
        self.spared += 1;
        self.spared >= ROUNDS
    }

    /// Counts the rounds of an answer given `how`; whether they circle.
    fn count(&mut self, how: How, moves: impl Iterator<Item = Move>) -> bool {
        if how != How::Forced {
            (self.now, self.next, self.rounds) = (0, 0, 0);
        }
        for step in moves {
            match step {
                Move::Triggered => self.next += 1,
                Move::Put => {
                    if self.now == 0 {
                        self.now = std::mem::take(&mut self.next);
                        self.rounds += u32::from(self.now > 0);
                    }
                    self.now = self.now.saturating_sub(1);
                }
            }
        }
        self.rounds >= ROUNDS
    }
}

#[cfg(test)]
mod tests {
    //! Goal: rounds of triggers count as a circle only when each is brought by the one before and no answer among them was
    //! a choice; many triggers of one event, each with one legal target, are one round.
    use rstest::rstest;

    use super::{Circle, How, Move, ROUNDS};

    /// Plays `script`, one answer a word: `t` a trigger, `p` an ability put on the stack.
    fn rounds(script: &str, how: How) -> u32 {
        let mut circle = Circle::default();
        for answer in script.split_whitespace() {
            let moves = answer.chars().map(|step| match step {
                't' => Move::Triggered,
                _ => Move::Put,
            });
            assert_eq!(circle.count(how, moves), circle.rounds >= ROUNDS);
        }
        circle.rounds
    }

    #[rstest]
    #[case::each_brings_the_next("t pt pt pt pt", 4)]
    #[case::two_bring_two("tt pt pt pt pt", 2)]
    #[case::one_batch("tttttt p p p p p p", 1)]
    #[case::a_batch_that_wards("ttt pt pt pt ppp", 2)]
    #[case::put_before_the_watch_began("p p p", 0)]
    fn a_round_is_what_the_round_before_brought(#[case] script: &str, #[case] wanted: u32) {
        assert_eq!(rounds(script, How::Forced), wanted);
        assert!(rounds(script, How::Chose) <= 1);
    }

    #[rstest]
    #[case::one_short(ROUNDS - 1, false)]
    #[case::enough(ROUNDS, true)]
    fn so_many_rounds_make_a_loop(#[case] times: u32, #[case] wanted: bool) {
        let mut circle = Circle::default();
        let mut found = circle.count(How::Forced, [Move::Triggered].into_iter());
        for _ in 0..times {
            found = circle.count(How::Forced, [Move::Put, Move::Triggered].into_iter());
        }
        assert_eq!(found, wanted);
    }
}
