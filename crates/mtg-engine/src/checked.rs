//! What a state keeps of the checks made before a player gets priority (CR 117.5): state-based actions, state triggers
//! and waiting triggers read nothing that priority passing from seat to seat changes, so each round of passes makes them
//! once.
//!
//! Those that look at every permanent (the pass of state-based actions, the legend rule) read of the stack only whether an
//! ability waits or lies there still (a Saga's last chapter, a dungeon's room, a battle's trigger), which stays so as it
//! goes from the queue onto the stack: a sweep that puts a hundred triggers there makes them once ([`puts`]).

use std::sync::OnceLock;

use crate::events::Event;
use crate::layers::Left;
use crate::state::GameState;

/// Which checks before priority were found done in this state.
#[derive(Debug, Default)]
pub(crate) struct Checked {
    /// Every one of them.
    all: OnceLock<()>,
    /// Those that look at every permanent.
    permanents: OnceLock<()>,
}

// A clone may be changed by hand, so it makes the checks anew; `GameState::twin` keeps them.
impl Clone for Checked {
    fn clone(&self) -> Self {
        Checked::default()
    }
}

impl Checked {
    /// Whether the checks were made since the last event they read.
    pub(crate) fn holds(&self) -> bool {
        self.all.get().is_some()
    }

    /// Notes that the checks found nothing to do.
    pub(crate) fn note(&self) {
        self.all.get_or_init(|| ());
    }

    /// Whether the checks that look at every permanent were made since the last event they read.
    pub(crate) fn holds_permanents(&self) -> bool {
        self.permanents.get().is_some()
    }

    /// Notes that the checks that look at every permanent found nothing to do.
    pub(crate) fn note_permanents(&self) {
        self.permanents.get_or_init(|| ());
    }

    /// Has the checks made again.
    pub(crate) fn reset(&mut self) {
        self.all.take();
        self.permanents.take();
    }

    /// Has the checks made again but those that look at every permanent.
    pub(crate) fn reset_queue(&mut self) {
        self.all.take();
    }
}

/// Whether `event` changes nothing the checks before priority read.
pub(crate) fn keeps(event: &Event) -> bool {
    matches!(
        event,
        Event::PriorityPassed { .. } | Event::PriorityGranted { .. }
    )
}

/// Whether `event`, about to happen in `state`, only moves a triggered ability from the queue onto the stack, which the
/// checks that look at every permanent do not read while the layers and the rules in force read nothing of it: the layers
/// stay as they are (`left`, or nothing to derive), and no rule is made by a resolved effect, whose condition may name anything.
pub(crate) fn puts(state: &GameState, event: &Event, left: &Left) -> bool {
    matches!(event, Event::AbilityPutOnStack(put) if put.cause.is_some())
        && (*left == Left::LayersAndLists || state.derives_nothing())
        && state.rule_effects().is_empty()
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
        twin.checked = Checked {
            all: self.checked.all.clone(),
            permanents: self.checked.permanents.clone(),
        };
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
