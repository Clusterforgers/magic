//! The options a playout reads: a search answers most priority decisions with a pass whatever they offer, so it says
//! which ones it looks at and the engine works out no others.

use mtg_core::ids::PlayerId;

use super::Engine;
use crate::state::GameState;
use crate::zones::Zone;

/// Which priority decisions have their options read.
#[derive(Debug, Clone, Copy)]
pub struct Reading {
    /// The seat the playout is for.
    pub seat: PlayerId,
    /// Whether the options are read when the player named last gets priority in a state; the player before it is
    /// [`seat`](Reading::seat).
    pub reads: fn(&GameState, PlayerId, PlayerId) -> bool,
}

/// The permanents one answer of a playout may add before the playout ends between two steps: what so many more are worth
/// is known, and what each of them sets off is not worth the time.
const MORE: usize = 1_000;

impl Engine {
    /// Has the priority decisions that `reading` does not read offer a pass alone, for a playout on a copy of a game;
    /// `None` works every one out again. A pass is always legal, so the game goes on as it would with every option
    /// worked out: options a loop is judged by are worked out whatever `reading` says.
    pub fn set_reading(&mut self, reading: Option<Reading>) {
        self.reading = reading;
        self.crowd = self.reading.map(|_| self.permanents() + MORE);
    }

    fn permanents(&self) -> usize {
        self.state.zone(Zone::Battlefield).len()
    }

    /// Whether the battlefield of a playout has grown past what its answers may add: it ends there with no decision, in
    /// the state between two steps.
    pub(super) fn outgrown(&self) -> bool {
        self.crowd.is_some_and(|most| self.permanents() > most)
    }

    /// Works out the options of the pending priority decision if a playout may have left them out, and of every later
    /// one.
    pub fn read_all(&mut self) {
        if self.reading.take().is_some() && self.held.is_none() && self.pending.is_none() {
            self.full_priority();
        }
    }

    /// Whether the player who has priority now is asked without their options worked out. They are where a loop may be
    /// found, whose passes count as choices when the player could have acted (CR 732), and for a player another one
    /// controls.
    pub(super) fn unread(&self) -> bool {
        let Some((reading, priority)) = self.reading.as_ref().zip(self.state.priority()) else {
            return false;
        };
        let holder = priority.holder();
        let watched = !self.state.stack().is_empty()
            && self.watch.may_repeat(self.state.alive_players().count());
        !watched
            && self.state.player_controller(holder) == holder
            && !(reading.reads)(&self.state, reading.seat, holder)
    }
}
