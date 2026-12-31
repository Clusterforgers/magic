//! An announcement a manual action came in the middle of is asked again from its start against the new state: each
//! answer given so far is given again while it is still legal, and the first that no longer is (a pick tapped by hand,
//! a target gone, a card it chose moved) leaves its step asked anew with the candidates of now, instead of a later
//! answer or the payment being refused for good. A step back (`steps.rs`) gives the answers before the step the same way.

use crate::answers::{Outcome, handle};
use crate::choose::Choices;
use crate::events::Event;
use crate::spotlight_aim::target_note;
use crate::state::GameState;

use super::{Answered, Done, Given, Next, Pending, announce};

impl Answered {
    /// Whether `outcome` answers a question of the announcement.
    pub(crate) const fn of_kind(outcome: &Outcome) -> bool {
        matches!(
            outcome,
            Outcome::Modes(_)
                | Outcome::Way(_)
                | Outcome::Targets(_)
                | Outcome::Shares(_)
                | Outcome::Number(_)
                | Outcome::Costs(_)
                | Outcome::Cards(_)
                | Outcome::Division(_)
                | Outcome::Counters(_)
                | Outcome::Assisted(_)
        )
    }

    /// The answer to a question of the announcement that `outcome` is, if it is one.
    pub(crate) fn of(outcome: Outcome) -> Option<Answered> {
        Some(match outcome {
            Outcome::Modes(modes) => Answered::Modes(modes),
            Outcome::Way(pick) => Answered::Way(pick),
            Outcome::Targets(targets) => Answered::Targets(targets),
            Outcome::Shares(shares) => Answered::Shares(shares),
            Outcome::Number(number) => Answered::Number(number),
            Outcome::Costs(costs) => Answered::Costs(costs),
            Outcome::Cards(cards) => Answered::Cards(cards),
            Outcome::Division(shares) => Answered::Division(shares),
            Outcome::Counters(taken) => Answered::Counters(taken),
            Outcome::Assisted(events) => Answered::Assisted(events),
            _ => return None,
        })
    }
}

impl Pending {
    /// Notes `given`, an answer the announcement took, so it can be given again (`again`).
    pub(crate) fn note(&mut self, given: Given) {
        self.answers.push(given);
    }

    /// Keeps the log note for the targets just chosen, once for a spell or ability (`spotlight_aim::target_shifted`).
    pub(crate) fn note_aim(&mut self, note: Option<Event>) {
        if let Some(note) = note
            && !self.done.aim_notes.contains(&note)
        {
            self.done.aim_notes.push(note);
        }
    }

    /// Marks the announcement to be asked again before its next question: a manual action changed the state under it.
    pub(crate) fn unsettle(&mut self) {
        self.stale = true;
    }

    /// Asks the announcement again if a manual action unsettled it: the answers it took are given again in order
    /// against `state` until one is no longer legal, whose step is then the next question. The anchor stays the one it
    /// began with, so a card or source moved away still ends it (`anchor.rs`).
    pub(crate) fn settle(&mut self, state: &GameState) {
        if std::mem::take(&mut self.stale) {
            self.again(state);
        }
    }

    /// Starts the announcement over against `state` and gives its answers again in order, until one is no longer legal.
    pub(super) fn again(&mut self, state: &GameState) {
        let answers = std::mem::take(&mut self.answers);
        self.choices = Choices::default();
        self.done = Done::default();
        self.needs = None;
        for first in answers {
            let Next::Ask(decision) = announce(state, self) else {
                return;
            };
            let Ok(outcome) = handle(state, Some(self), false, &decision, first.answer.clone())
            else {
                return;
            };
            let given = self
                .given(&decision, first.answer.clone(), 0, 0)
                .first_given(&first);
            let note = match &outcome {
                Outcome::Targets(targets) => target_note(state, &decision, targets),
                Outcome::Shares(shares) => {
                    target_note(state, &decision, &super::division::shared(shares))
                }
                _ => None,
            };
            let Some(answered) = Answered::of(outcome) else {
                return;
            };
            if self.accept(answered).is_err() {
                return;
            }
            self.note_aim(note);
            self.answers.push(given);
        }
    }
}
