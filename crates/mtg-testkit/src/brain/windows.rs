//! The windows of a live table ([`crate::windows`]) for one brain, with the stop a server's bot holds. A bot that waits for a moment it is never asked at
//! never plays what it kept for it, so the games that measure bots are played with these windows ([`Seated`]).

use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Decision, DecisionKind, Engine, GameState};

use super::SeatBrain;

/// At which priorities a seat is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Windows {
    /// At those of a bot at a live table: the default ones and the end step before its own turn ([`before_its_turn`]).
    #[default]
    Live,
    /// At the default ones of a live table alone, as a seat without stops.
    Bare,
    /// At every one.
    All,
}

impl Windows {
    /// The windows called `name` (`live`, `bare`, `all`), as the measuring programs take them.
    pub fn named(name: &str) -> Option<Windows> {
        match name {
            "live" => Some(Windows::Live),
            "bare" => Some(Windows::Bare),
            "all" => Some(Windows::All),
            _ => None,
        }
    }
}

/// Whether the holder of `decision` in `state` is asked under `windows`; every question but a priority is.
pub fn asked(state: &GameState, decision: &Decision, windows: Windows) -> bool {
    windows == Windows::All
        || crate::windows::asks(state, decision)
        || windows == Windows::Live && before_its_turn(state, decision)
}

/// Whether `decision` is a priority with an empty stack at the end step of the seat whose turn comes right before its
/// holder's: what the holder spends there untaps before it is needed again.
pub fn before_its_turn(state: &GameState, decision: &Decision) -> bool {
    let (turn, seat) = (state.turn(), decision.player);
    let DecisionKind::Priority(options) = &decision.kind else {
        return false;
    };
    let mut order = state.turn_order_from(turn.active()).into_iter().skip(1);
    options.can_act
        && turn.step() == Step::End
        && state.stack().is_empty()
        && !state.is_active(seat)
        && !state.are_teammates(seat, turn.active())
        && order.next() == Some(seat)
}

/// A brain at a table with [`Windows`]: where the table does not ask, the seat passes unasked, unless it holds priority
/// to answer its own spell or ability ([`SeatBrain::holds_priority`]).
pub struct Seated {
    /// The brain.
    pub inner: Box<dyn SeatBrain>,
    /// The table's windows.
    pub windows: Windows,
}

impl SeatBrain for Seated {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let asked = |engine: &Engine| asked(engine.state(), decision, self.windows);
        if !self.inner.holds_priority() && table.is_some_and(|engine| !asked(engine)) {
            return Answer::Priority(PriorityAction::Pass);
        }
        self.inner.choose(decision, table)
    }

    fn set_budget(&mut self, share: f64) {
        self.inner.set_budget(share);
    }

    fn set_asked(&mut self, at: Instant) {
        self.inner.set_asked(at);
    }

    fn set_lists(&mut self, open: &[PlayerId]) {
        self.inner.set_lists(open);
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a bot is asked at the end step right before its own turn and at no other seat's, with an empty stack and
    //! something it can do, beside the default windows; without its stop it is not.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::Scenario;
    use crate::cards::instant;

    #[rstest]
    #[case::the_seat_before(1, 0, Step::End, true, true)]
    #[case::two_seats_before(2, 0, Step::End, true, false)]
    #[case::the_order_wraps(0, 3, Step::End, true, true)]
    #[case::another_step(1, 0, Step::Main2, true, false)]
    #[case::nothing_to_play(1, 0, Step::End, false, false)]
    fn a_bot_is_asked_at_the_end_step_before_its_turn(
        #[case] seat: usize,
        #[case] active: usize,
        #[case] step: Step,
        #[case] holds: bool,
        #[case] is_asked: bool,
    ) {
        let hand = holds.then(|| instant("Trick", 0, &[]));
        let mut engine = Scenario::new(4)
            .at(5, active, step)
            .hand(seat, hand)
            .build()
            .unwrap();
        for _ in 0..4 {
            if engine.decision().unwrap().player == PlayerId::from_index(seat) {
                break;
            }
            engine
                .apply(Answer::Priority(PriorityAction::Pass))
                .unwrap();
        }
        let decision = engine.decision().unwrap();
        assert_eq!(decision.player, PlayerId::from_index(seat));
        let at = |windows| asked(engine.state(), decision, windows);
        assert_eq!(at(Windows::Live), is_asked);
        assert!(!at(Windows::Bare));
        assert!(at(Windows::All));
    }
}
