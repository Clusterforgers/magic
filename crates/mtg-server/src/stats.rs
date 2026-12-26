//! The player statistics (`docs/player-stats.md`): what finished games say about each player, counted by `mtg-stats`,
//! kept per game and seat, and told to the account itself and to those it finished a game with.

mod api;
mod count;
mod store;
mod writer;

pub(crate) use api::{between, circle, everybody, game, moments, player, set_sharing, sharing};
pub(crate) use writer::spawn_writer;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mtg_stats::GameFacts;
use sqlx::PgPool;

use crate::game_id::GameId;
pub(crate) use count::{Counted, NotCounted, count};
use store::StatsStore;

/// Games whose facts stay in memory; past it all are dropped and read again as they are asked for.
const MAX_KEPT: usize = 5_000;

/// The statistics of a server with a database.
#[derive(Debug)]
pub(crate) struct Stats {
    store: StatsStore,
    /// The facts read so far: those of one version never change.
    kept: Mutex<HashMap<GameId, Arc<GameFacts>>>,
}

impl Stats {
    /// The statistics kept in `pool`.
    pub(crate) fn new(pool: PgPool) -> Stats {
        Stats {
            store: StatsStore::new(pool),
            kept: Mutex::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, HashMap<GameId, Arc<GameFacts>>> {
        // Nothing here can leave the map half-updated, so a poisoned lock is still sound.
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
