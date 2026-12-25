//! The windows of a live table ([`crate::windows`]) for one brain. A bot that waits for a moment it is never asked at never plays what it kept for it, so
//! the games that measure bots are played with these windows ([`Seated`]).

use std::time::Instant;

use mtg_engine::decision::{Answer, PriorityAction};
use mtg_engine::{Decision, Engine, GameState};

use super::SeatBrain;

/// At which priorities a seat is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Windows {
    /// At those of a live table.
    #[default]
    Live,
    /// At every one.
    All,
}

impl Windows {
    /// The windows called `name` (`live`, `all`), as the measuring programs take them.
    pub fn named(name: &str) -> Option<Windows> {
        match name {
            "live" => Some(Windows::Live),
            "all" => Some(Windows::All),
            _ => None,
        }
    }
}

/// Whether the holder of `decision` in `state` is asked under `windows`; every question but a priority is.
pub fn asked(state: &GameState, decision: &Decision, windows: Windows) -> bool {
    windows == Windows::All || crate::windows::asks(state, decision)
}

/// A brain at a table with [`Windows`]: where the table does not ask, the seat passes unasked.
pub struct Seated {
    /// The brain.
    pub inner: Box<dyn SeatBrain>,
    /// The table's windows.
    pub windows: Windows,
}

impl SeatBrain for Seated {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        if table.is_some_and(|engine| !asked(engine.state(), decision, self.windows)) {
            return Answer::Priority(PriorityAction::Pass);
        }
        self.inner.choose(decision, table)
    }

    fn set_budget(&mut self, share: f64) {
        self.inner.set_budget(share);
    }

    fn set_asked(&mut self, at: Instant) {
        self.inner.set_asked(at);
    }
}
