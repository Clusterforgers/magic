//! The walks that prove a loop endless whose only choices are between equals (`loops/equal.rs`, CR 104.4b): in copies of
//! the game each way of choosing is kept up until the loop is found again.

use super::Engine;
use crate::choose::sole_answer;
use crate::decision::{Answer, DecisionKind, PriorityAction};
use crate::loops::{Found, How, POLICIES, Policy, between_equals, equal_answer};
use crate::state::GameResult;

/// Answers a walk may give for each answer of a cycle: a loop is found at its third round, and a walk may first have to
/// leave the round it begins in.
const ROUNDS: usize = 8;

/// Answers a walk may give beside those.
const SLACK: usize = 40;

impl Engine {
    /// Whether nobody can end the loop `found`: every choice of it is one between equals, nobody passed who could act,
    /// and it comes back whichever way they choose.
    pub(super) fn no_way_out(&self, found: &Found) -> bool {
        let chosen = |how| how == How::Chose;
        !self.watch.proving
            && found.responders.is_empty()
            && (found.answers.iter()).all(|(taken, _)| taken.equal || !chosen(taken.how))
            && POLICIES
                .iter()
                .all(|policy| self.comes_back(*policy, found.answers.len() * ROUNDS + SLACK))
    }

    /// Whether a loop is found again within `left` answers when every choice between equals is made by `policy`.
    fn comes_back(&self, policy: Policy, left: usize) -> bool {
        let mut copy = self.clone();
        copy.watch.clear();
        copy.watch.proving = true;
        let mut chosen = 0;
        for _ in 0..left {
            // Whether its player could do something else is worked out only where it matters.
            copy.full_priority();
            let Some(decision) = copy.decision.as_ref() else {
                return copy.state.result() == Some(GameResult::Draw);
            };
            let answer = match &decision.kind {
                DecisionKind::Loop(options) => return !options.mandatory && !options.bounded,
                DecisionKind::Priority(options) if options.can_act => return false,
                DecisionKind::Priority(_) => Some(Answer::Priority(PriorityAction::Pass)),
                _ => sole_answer(&copy.state, decision).or_else(|| {
                    between_equals(&copy.state, decision).then_some(())?;
                    chosen += 1;
                    equal_answer(decision, policy, chosen)
                }),
            };
            if answer.is_none_or(|answer| copy.apply(answer).is_err()) {
                return false;
            }
        }
        false
    }
}
