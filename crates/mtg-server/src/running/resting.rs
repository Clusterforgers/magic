//! A copy of a started game without its log, kept beside every step so a step that never ends can be undone.

use std::time::Duration;

use tokio::time::Instant;

use super::{Issued, Running, millis};

impl Running {
    /// The game without the engine's log (`Engine::without_log`): its decisions, clocks and banks as they are.
    pub(crate) fn without_log(&self) -> Running {
        Running {
            engine: self.engine.without_log(),
            pending: self.pending.clone(),
            side: self.side.clone(),
            ahead: self.ahead.clone(),
            ahead_round: self.ahead_round,
            made: self.made.clone(),
            last_id: self.last_id,
            pace: self.pace,
            waits: self.waits.clone(),
            banks: self.banks.clone(),
            times: self.times.clone(),
            manual_play: self.manual_play,
            deferred: self.deferred.clone(),
            clock_kept: self.clock_kept,
            stepped: self.stepped,
            told_deciding: self.told_deciding.clone(),
            here: self.here.clone(),
            told_wait: self.told_wait,
            told_held: self.told_held.clone(),
            public_lists: self.public_lists.clone(),
            same: self.same.clone(),
        }
    }

    /// Moves every running clock on by `lost`, the time in which nobody could answer.
    pub(crate) fn give_back(&mut self, lost: Duration) {
        for pending in self
            .pending
            .iter_mut()
            .chain(&mut self.side)
            .chain(&mut self.ahead)
        {
            for at in [&mut pending.due, &mut pending.shown_at] {
                *at = at.and_then(|at: Instant| at.checked_add(lost));
            }
        }
    }

    /// Whether a manual action waits that no replacement question holds up.
    pub(crate) fn has_deferred(&self) -> bool {
        !self.deferred.is_empty() && !self.engine.replacing()
    }

    /// The decisions their seats were sent, with the time each clock has left.
    pub(crate) fn asked_again(&self) -> Vec<Issued> {
        let now = Instant::now();
        let left = |at: Option<Instant>| at.map(|at| millis(at.saturating_duration_since(now)));
        self.asked()
            .filter(|p| p.given.is_none())
            .map(|p| Issued {
                id: p.id,
                decision: p.decision.clone(),
                deadline_ms: left(p.due),
                show_after_ms: left(p.shown_at).filter(|ms| *ms > 0),
            })
            .collect()
    }
}
