//! Fail-soft play (`docs/engine.md`, Fail-soft resolution): what the engine cannot run is left to the table, so no card
//! holds a game at a decision nobody can answer.

use super::{Engine, replay};
use std::sync::Arc;

use crate::announce::What;
use crate::error::EngineError;
use crate::events::Event;
use crate::resolve::{given_up, spell_given_up, trigger_given_up};
use crate::triggers::PendingTrigger;

/// How many spells and abilities one answer may leave to the table before its error is the game's.
pub(super) const MAX_GIVEN_UP: usize = 16;

/// A step that failed: where the log stood before it, the triggered ability it was putting on the stack, and the error.
pub(super) type Failure = (usize, Option<Arc<PendingTrigger>>, EngineError);

impl Engine {
    /// Lets the engine leave to the table every spell and ability it cannot run, whoever wrote its card: one whose rules
    /// fail, whose events do not apply or that makes no progress. Off by default, so tests and fuzz games meet the error.
    pub fn set_fail_soft(&mut self, on: bool) {
        self.fail_soft = on;
    }

    /// The triggered ability being put on the stack, noted while a failure would leave it to the table.
    pub(super) fn trigger_being_put(&self) -> Option<Arc<PendingTrigger>> {
        match self.pending.as_ref().map(|pending| &pending.what) {
            Some(What::Trigger(waiting)) if self.fail_soft => Some(waiting.clone()),
            _ => None,
        }
    }

    /// Goes back to where the log stood at `mark`, before the step that failed with `error`, and leaves to the table the
    /// `trigger` it was putting on the stack or else what is resolving, a permanent spell among them. The error stands when the engine is not fail-soft,
    /// when the answer was refused, or when nothing can be left.
    pub(super) fn give_up(
        &mut self,
        mark: usize,
        trigger: Option<&PendingTrigger>,
        error: EngineError,
    ) -> Result<(), EngineError> {
        if !self.fail_soft || matches!(error, EngineError::Illegal(_)) {
            return Err(error);
        }
        self.state = replay(&self.setup, &self.events[..mark])?;
        self.events.truncate(mark);
        self.held = None;
        self.batch = None;
        let left: Option<Vec<Event>> = match trigger {
            Some(waiting) => Some(trigger_given_up(waiting)),
            None => given_up(&self.state).or_else(|| spell_given_up(&self.state)),
        };
        let Some(events) = left else {
            return Err(error);
        };
        self.pending = None;
        self.commit(events)
    }
}
