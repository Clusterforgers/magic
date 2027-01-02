//! A round of priority in which every player passes, for a simulation that gives no one a play: nobody is asked what they
//! could do.

use super::Engine;
use crate::decision::DecisionKind;
use crate::error::EngineError;
use crate::events::Event;

impl Engine {
    /// Passes for everyone who has yet to pass, as so many passes answered one by one, and runs the game on to its next
    /// decision; how many passed. With something on the stack the last player is left to pass by an answer, which is what
    /// the watch for loops sees. Nobody passes at another decision or while anything else waits.
    ///
    /// # Errors
    /// What [`Engine::apply`] would say of the last pass: the engine is then to be thrown away.
    pub fn pass_round(&mut self) -> Result<usize, EngineError> {
        let asked = (self.decision.as_ref())
            .is_some_and(|decision| matches!(decision.kind, DecisionKind::Priority(_)));
        let waits = self.pending.is_some()
            || self.held.is_some()
            || self.paused.is_some()
            || self.taking.is_some()
            || self.batch.is_some()
            || self.looping
            || self.state.loop_offer().is_some();
        if !asked || waits {
            return Ok(0);
        }
        let leaves_last = !self.state.stack().is_empty();
        let mut passed = 0;
        while let Some(priority) = self.state.priority() {
            let player = priority.holder;
            let mut all = priority.passed.clone();
            all.insert(player);
            let last = self.state.priority_after(player, &all).is_none();
            if last && leaves_last {
                break;
            }
            self.commit(vec![Event::PriorityPassed { player }])?;
            passed += 1;
            if last {
                break;
            }
        }
        if passed > 0 {
            self.set_decision(None);
            self.advance()?;
        }
        Ok(passed)
    }
}
