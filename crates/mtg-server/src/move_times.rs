//! How long a move takes in its game's actor, by stage, and the log line that names a slow one.
//!
//! Every command or clock pass that stores events is logged at debug level under the target `mtg_server::moves`, with
//! each stage in microseconds; one that takes [`SLOW_MOVE`] or more is also logged as a warning in milliseconds, so the
//! live logs show where a slow move spent its time (`docs/performance.md`, Profile).

use std::time::Duration;

use crate::game_id::GameId;

/// A move that takes this long or longer in its actor is logged as a warning.
pub const SLOW_MOVE: Duration = Duration::from_millis(250);

/// The time one move spent in each measured stage; the engine and the bookkeeping around it are the rest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct MoveTimes {
    /// Working out what asks the next decision: the words of its options.
    pub(crate) asking: Duration,
    /// Projecting the events for every viewer.
    pub(crate) views: Duration,
    /// Writing the events to the store (or cutting the log back).
    pub(crate) append: Duration,
    /// The records besides the log: abilities left to the table and the result.
    pub(crate) records: Duration,
    /// Queueing the batches, notices and decisions for the seats and spectators.
    pub(crate) announce: Duration,
    /// Events stored.
    pub(crate) events: usize,
    /// Viewers the events were projected for.
    pub(crate) viewers: usize,
}

impl MoveTimes {
    /// The part of `total` outside the measured stages: the engine (the answer, the passes for idle seats and the next
    /// decisions) and the actor's bookkeeping.
    pub(crate) fn engine(&self, total: Duration) -> Duration {
        total.saturating_sub(self.asking + self.views + self.append + self.records + self.announce)
    }

    /// Logs a move of `game` that took `total` in all, if it stored events: at debug level always, and as a warning
    /// once it takes [`SLOW_MOVE`] or more.
    pub(crate) fn log(&self, game: GameId, total: Duration) {
        if self.events == 0 {
            return;
        }
        let engine = self.engine(total);
        let us = |time: Duration| u64::try_from(time.as_micros()).unwrap_or(u64::MAX);
        tracing::debug!(
            target: "mtg_server::moves",
            %game,
            total_us = us(total),
            engine_us = us(engine),
            asking_us = us(self.asking),
            views_us = us(self.views),
            append_us = us(self.append),
            records_us = us(self.records),
            announce_us = us(self.announce),
            events = self.events,
            viewers = self.viewers,
            "move"
        );
        if total >= SLOW_MOVE {
            let ms = |time: Duration| u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
            tracing::warn!(
                target: "mtg_server::moves",
                %game,
                total_ms = ms(total),
                engine_ms = ms(engine),
                asking_ms = ms(self.asking),
                views_ms = ms(self.views),
                append_ms = ms(self.append),
                records_ms = ms(self.records),
                announce_ms = ms(self.announce),
                events = self.events,
                viewers = self.viewers,
                "slow move"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the engine's share of a move is what the measured stages leave, never below zero.
    use super::*;

    #[test]
    fn the_engine_is_the_rest_of_the_move() {
        let times = MoveTimes {
            asking: Duration::from_millis(4),
            views: Duration::from_millis(3),
            append: Duration::from_millis(200),
            records: Duration::from_millis(1),
            announce: Duration::from_millis(2),
            events: 4,
            viewers: 5,
        };
        assert_eq!(
            times.engine(Duration::from_millis(256)),
            Duration::from_millis(46)
        );
        assert_eq!(times.engine(Duration::from_millis(100)), Duration::ZERO);
    }
}
