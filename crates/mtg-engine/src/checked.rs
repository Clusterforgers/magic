//! What a state keeps of the checks made before a player gets priority (CR 117.5): state-based actions, state triggers
//! and waiting triggers read nothing that priority passing from seat to seat changes, so each round of passes makes them
//! once.

use std::sync::OnceLock;

use crate::events::Event;
use crate::state::GameState;

/// Whether every check before priority was found done in this state.
#[derive(Debug, Default)]
pub(crate) struct Checked(OnceLock<()>);

// A clone may be changed by hand, so it makes the checks anew; `GameState::twin` keeps them.
impl Clone for Checked {
    fn clone(&self) -> Self {
        Checked::default()
    }
}

impl Checked {
    /// Whether the checks were made since the last event they read.
    pub(crate) fn holds(&self) -> bool {
        self.0.get().is_some()
    }

    /// Notes that the checks found nothing to do.
    pub(crate) fn note(&self) {
        self.0.get_or_init(|| ());
    }

    /// Has the checks made again.
    pub(crate) fn reset(&mut self) {
        self.0.take();
    }
}

/// Whether `event` changes nothing the checks before priority read.
pub(crate) fn keeps(event: &Event) -> bool {
    matches!(
        event,
        Event::PriorityPassed { .. } | Event::PriorityGranted { .. }
    )
}

impl GameState {
    /// A copy that keeps what was worked out of this state (its layers, the rules in force, the checks before priority):
    /// for a copy that is only read or changes by events alone, which drop what they change. One changed by hand is a
    /// plain clone.
    #[must_use]
    pub fn twin(&self) -> GameState {
        let mut twin = self.clone();
        twin.layers = self.layers.twin();
        twin.rules_cache = self.rules_cache.twin();
        twin.checked = Checked(self.checked.0.clone());
        twin
    }

    /// Forgets what was worked out of this state, before or after a change that is no event.
    pub(crate) fn forget_readings(&mut self) {
        self.layers.reset();
        self.rules_cache.reset();
        self.checked.reset();
        self.offered.reset();
    }
}
