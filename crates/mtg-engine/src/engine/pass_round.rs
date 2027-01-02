//! A round of priority in which every player passes, for a simulation that gives no one a play: nobody is asked what they
//! could do.

use super::Engine;
use crate::decision::DecisionKind;
use crate::error::EngineError;
use crate::events::Event;

impl Engine {
    /// With an empty stack, passes for everyone who has yet to pass, as so many passes answered one by one, and runs the
    /// game on to its next decision; how many passed. Nobody passes at another decision, while anything else waits, or
    /// over an object of the stack: the watch for loops has to see each of those passes.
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
            || !self.state.stack().is_empty()
            || self.state.loop_offer().is_some();
        if !asked || waits {
            return Ok(0);
        }
        let mut passed = 0;
        while let Some(priority) = self.state.priority() {
            let player = priority.holder;
            let mut all = priority.passed.clone();
            all.insert(player);
            let last = self.state.priority_after(player, &all).is_none();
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
