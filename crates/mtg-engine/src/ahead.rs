//! Priority ahead of its turn: what the seats still to receive priority in this round would be asked, if every seat
//! before them passes. The engine itself asks one seat after another; a server may ask these at once and hold the answers
//! until their seat has priority (`docs/server.md`, Waiting side by side).

use mtg_core::ids::PlayerId;

use crate::decision::{Decision, PriorityAction};
use crate::engine::Engine;
use crate::{Answer, Event};

impl Engine {
    /// The seats after the holder that have not passed since the last action, in the order they receive priority; empty
    /// while the round's first seat still holds it, or while the game waits for anything but a plain priority decision.
    pub fn seats_ahead(&self) -> Vec<PlayerId> {
        let state = self.state();
        let Some(priority) = state.priority().filter(|p| !p.passed().is_empty()) else {
            return Vec::new();
        };
        if !self.asks_plain_priority() {
            return Vec::new();
        }
        let mut passed = priority.passed().clone();
        let mut at = priority.holder();
        let mut order = Vec::new();
        passed.insert(at);
        while let Some(next) = state.priority_after(at, &passed) {
            order.push(next);
            passed.insert(next);
            at = next;
        }
        order
    }

    /// The holder's teammates who hold their team's priority with them (CR 805.5), in the order they receive it; empty
    /// while the game waits for anything but a plain priority decision.
    pub fn seats_beside(&self) -> Vec<PlayerId> {
        if !self.asks_plain_priority() {
            return Vec::new();
        }
        self.state()
            .priority_holders()
            .into_iter()
            .skip(1)
            .collect()
    }

    /// The priority decision `seat` will have once every seat before it passed; `None` where another player answers for
    /// it, who has a decision of their own.
    pub fn decision_ahead(&self, seat: PlayerId) -> Option<Decision> {
        let (shown, owned) = self.priority_of(seat);
        (shown.player == owned.player).then_some(shown)
    }

    /// How many events the log held when this round of passes began: the same number means that nothing but passes
    /// happened since.
    pub fn round_began(&self) -> usize {
        let passes = self
            .events()
            .iter()
            .rev()
            .take_while(|event| matches!(event, Event::PriorityPassed { .. }))
            .count();
        self.events().len() - passes
    }

    /// A copy of the game in which every seat before `seat` has passed, so that `seat` holds priority; `None` when
    /// it would not receive it in this round.
    pub fn handed_to(&self, seat: PlayerId) -> Option<Engine> {
        let before = self.seats_ahead();
        let passes = before.iter().position(|ahead| *ahead == seat)? + 1;
        let mut copy = self.clone();
        for _ in 0..passes {
            copy.apply(Answer::Priority(PriorityAction::Pass)).ok()?;
        }
        (copy.state().priority()?.holder() == seat).then_some(copy)
    }
}
