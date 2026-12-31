//! Manual actions out of band: a seat in the game does something by hand at any time, whoever the pending decision
//! belongs to, and a decision the change alters is issued again with the clock it had.

use std::mem::discriminant;

use mtg_core::ids::PlayerId;
use mtg_engine::manual::ManualAction;
use mtg_engine::{Decision, EngineError};
use mtg_protocol::{DecisionId, ErrorCode};
use tokio::time::Instant;

use super::{Issued, Pending, Rejection, Running, Step, millis};

/// The most manual actions of one seat that wait for a replacement question; more are refused.
const MAX_DEFERRED: usize = 16;

impl Running {
    /// `seat`'s manual action as a step, or `None` while a replacement question holds a batch: the action then waits
    /// in order and [`take_deferred`](Running::take_deferred) hands it back once the question is answered. A seat
    /// may have [`MAX_DEFERRED`] of them waiting.
    pub(crate) fn manual(
        &mut self,
        seat: PlayerId,
        action: ManualAction,
    ) -> Result<Option<Step>, Rejection> {
        let state = self.engine.state();
        if self.engine.result().is_some() {
            return Err(Rejection::new(ErrorCode::BadMessage, "the game is over"));
        }
        if !state.is_alive(seat) {
            return Err(Rejection::new(
                ErrorCode::BadMessage,
                "you are not in the game",
            ));
        }
        if self.engine.replacing() {
            if self.deferred.iter().filter(|(by, _)| *by == seat).count() >= MAX_DEFERRED {
                return Err(Rejection::new(
                    ErrorCode::BadMessage,
                    "too many actions wait for the question the table is on",
                ));
            }
            self.deferred.push_back((seat, action));
            return Ok(None);
        }
        let step = self
            .step(seat, true, |engine| engine.manual(seat, &action))
            .map_err(|error| match error {
                EngineError::Illegal(illegal) => {
                    Rejection::new(ErrorCode::IllegalAnswer, illegal.to_string())
                }
                EngineError::NoDecision => {
                    Rejection::new(ErrorCode::BadMessage, "the game is over")
                }
                EngineError::NotInGame(_) => {
                    Rejection::new(ErrorCode::BadMessage, "you are not in the game")
                }
                _ => Rejection::engine_failed(),
            })?;
        self.clock_kept = true;
        Ok(Some(step))
    }

    /// The oldest manual action that waited for a replacement question, once none holds a batch.
    pub(crate) fn take_deferred(&mut self) -> Option<(PlayerId, ManualAction)> {
        if self.engine.replacing() {
            return None;
        }
        self.deferred.pop_front()
    }

    /// After a manual step, the clock (`due`, `shown_at`) of the pending decision when the new one is the same seat's
    /// and of the same kind, so a change by hand never starts or resets a clock. Clears the mark either way. After a step
    /// back in an announcement the clock runs on the same way ([`stepped_clock`](Running::stepped_clock)).
    pub(super) fn carried_clock(
        &mut self,
        decision: &Decision,
        dwell: bool,
    ) -> Option<(Option<Instant>, Option<Instant>)> {
        let stepped = self.stepped_clock(decision);
        if !std::mem::take(&mut self.clock_kept) || dwell {
            return stepped;
        }
        self.pending
            .as_ref()
            .filter(|p| {
                !p.hidden
                    && p.decision.player == decision.player
                    && discriminant(&p.decision.kind) == discriminant(&decision.kind)
            })
            .map(|p| (p.due, p.shown_at))
    }

    /// Notes a step back from a question of an announcement that `answers` answers led to: its clock runs on.
    pub(super) fn stepped_back(&mut self, answers: usize) {
        self.stepped = Some(self.stepped.map_or(answers, |most| most.max(answers)));
    }

    /// After a step back, the clock of the pending decision while the announcement asks no question further on than it
    /// was asked before, so going back and answering again buys no time. A question that has no clock gets none.
    fn stepped_clock(&mut self, decision: &Decision) -> Option<(Option<Instant>, Option<Instant>)> {
        let most = self.stepped?;
        let announced = self.engine.announcement().map(|(_, answers)| answers);
        if announced.is_none_or(|answers| answers > most) {
            self.stepped = None;
            return None;
        }
        let pending = self.pending.as_ref()?;
        if pending.decision.player != decision.player || pending.due.is_none() {
            return None;
        }
        self.clock_of(decision)
            .is_some()
            .then_some((pending.due, pending.shown_at))
    }

    /// Issues `decision` under the new `id` with the clock it carried over.
    pub(super) fn reissue(
        &mut self,
        id: DecisionId,
        decision: Decision,
        due: Option<Instant>,
        shown_at: Option<Instant>,
    ) -> Issued {
        let now = Instant::now();
        let deadline_ms = due.map(|due| millis(due.saturating_duration_since(now)));
        let show_after_ms = shown_at
            .map(|at| millis(at.saturating_duration_since(now)))
            .filter(|ms| *ms > 0);
        let asked = self.pending.as_ref().map_or(now, |p| p.asked);
        self.pending = Some(Pending {
            id,
            decision: decision.clone(),
            asked,
            due,
            shown_at,
            hidden: false,
            given: None,
        });
        Issued {
            id,
            decision,
            deadline_ms,
            show_after_ms,
        }
    }
}
