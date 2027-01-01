//! A copy of an engine without its log, cheap enough to keep beside every step a server takes: given the stored log
//! again it is the engine as it was.

use std::sync::Arc;

use super::{Engine, log::Log};
use crate::events::Event;

impl Clone for Engine {
    fn clone(&self) -> Engine {
        Engine {
            events: self.events.clone(),
            dropped: self.dropped.clone(),
            ..self.without_log()
        }
    }
}

impl Engine {
    /// The engine without its log: the state, the decision and what is answered of it, whose copies share what they can.
    /// It takes no step until [`Engine::with_log`] makes it whole. The events cut by earlier rewinds are left out, so a
    /// checkpoint taken before cannot be restored in it.
    #[must_use]
    pub fn without_log(&self) -> Engine {
        Engine {
            setup: Arc::clone(&self.setup),
            state: self.state.twin(),
            events: Log::default(),
            decision: self.decision.clone(),
            shown: self.shown.clone(),
            pending: self.pending.clone(),
            paused: self.paused.clone(),
            taking: self.taking.clone(),
            held: self.held.clone(),
            batch: self.batch.clone(),
            last: self.last.clone(),
            mana_run: self.mana_run.clone(),
            passes: self.passes.clone(),
            dropped: Vec::new(),
            rewind_on_cancel: self.rewind_on_cancel,
            fail_soft: self.fail_soft,
            watch: self.watch.clone(),
            looping: self.looping,
            reading: self.reading,
            crowd: self.crowd,
        }
    }

    /// The engine with `log`, the events it had when [`Engine::without_log`] copied it.
    #[must_use]
    pub fn with_log(self, log: Vec<Event>) -> Engine {
        Engine {
            events: log.into(),
            ..self
        }
    }
}
