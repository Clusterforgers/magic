//! Player statistics from the logs of finished games (`docs/player-stats.md`, Facts): a pure fold from a log to facts
//! per seat, and the pure sums over many games that the `/api/stats` answers are made of. Nothing here does IO.

mod facts;
mod fold;
mod style;
mod sums;
mod table;

pub use facts::{Against, CardFacts, FACTS_VERSION, GameFacts, SeatFacts, StyleFacts};
pub use fold::{Fold, fold, fold_stored};
pub use style::{GAMES_FOR_A_STYLE, axis_of_game, style};
pub use sums::{Played, Seat, between, circle, game_stats, player_stats};
pub use table::{Table, TableError};
