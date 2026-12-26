//! One answer for equal triggers that wait together: the seat's answer to the first is given to each of the others in its
//! turn, as if the seat had pressed it again.
//!
//! Every trigger still asks and resolves for itself, and the log holds an answer for each, so a game replays without
//! knowing of this. Whether a question is still the one that was answered is the engine's word
//! ([`mtg_engine::triggers::SameQuestion`]); what it does not take is asked.

use mtg_core::ids::PlayerId;
use mtg_engine::triggers::SameQuestion;
use mtg_engine::{Answer, Decision};
use mtg_protocol::DecisionId;

use super::{Rejection, Running, Step};
use crate::pace;

/// An answer given for a group of equal triggers.
#[derive(Debug, Clone)]
pub(super) struct SameAnswer {
    seat: PlayerId,
    asked: SameQuestion,
    answer: Answer,
}

impl Running {
    /// [`answer`](Running::answer) that stands for the equal triggers waiting behind the one that asks too; a question
    /// that stands alone is answered as ever.
    pub(crate) fn answer_same(
        &mut self,
        seat: PlayerId,
        id: DecisionId,
        answer: Answer,
    ) -> Result<Step, Rejection> {
        let single = matches!(
            answer,
            Answer::YesNo(_)
                | Answer::ChooseOption(_)
                | Answer::ChooseMode(_)
                | Answer::ChooseTargets(_)
        );
        let asked = single.then(|| self.engine.same_question()).flatten();
        let step = self.answer(seat, id, answer.clone())?;
        if let Some(asked) = asked {
            // The newest first: an answer given again after a take-back is the one that counts.
            let given = SameAnswer {
                seat,
                asked,
                answer,
            };
            self.same.insert(0, given);
        }
        Ok(step)
    }

    /// Forgets the answers whose triggers are all gone, and every one once the log was cut: the seat that takes a step
    /// back is asked again.
    pub(super) fn forget_same(&mut self, cut: bool) {
        if cut {
            self.same.clear();
        } else if !self.same.is_empty() {
            let engine = &self.engine;
            self.same.retain(|given| given.asked.stands(engine));
        }
    }

    /// The answer the seat already gave to `decision` with that of an equal trigger, or the plain payment its yes led to.
    pub(super) fn same_answer(&self, decision: &Decision) -> Option<Answer> {
        self.same
            .iter()
            .filter(|given| given.seat == decision.player)
            .find_map(|given| {
                if given.asked.takes(&self.engine, &given.answer) {
                    return Some(given.answer.clone());
                }
                match &decision.kind {
                    mtg_engine::DecisionKind::PayMana(options)
                        if given.asked.pays(&self.engine, &given.answer) =>
                    {
                        pace::auto_paid(options)
                    }
                    _ => None,
                }
            })
    }

    /// Whether the seat with priority has answered the trigger on top of the stack already: it lets it resolve.
    pub(super) fn same_passes(&self, decision: &Decision) -> bool {
        pace::is_priority(decision)
            && self.same.iter().any(|given| {
                given.seat == decision.player && given.asked.waits_on_top(self.engine.state())
            })
    }
}
