//! Player statistics from the logs of finished games (`docs/player-stats.md`, Facts): a pure fold from a log to facts
//! per seat, and the pure sums over many games that the `/api/stats` answers are made of. The same fold finds a replay's moments
//! (`docs/replays.md`, Moments). Nothing here does IO.

mod agree;
mod facts;
mod fold;
mod moments;
mod notes;
mod steps;
mod style;
mod sums;
mod table;

pub use agree::{Agreement, Filmed, agree};
pub use facts::{Against, CardFacts, FACTS_VERSION, GameFacts, SeatFacts, StyleFacts};
pub use fold::{Fold, fold, fold_stored};
pub use moments::{MOST_MOMENTS, facts_and_moments, moments, moments_reacted};
pub use steps::{StepCounter, cut, goes_on_after, stood_at};
pub use style::{GAMES_FOR_A_STYLE, axis_of_game, style};
pub use sums::{Played, Seat, between, circle, game_stats, player_stats};
pub use table::{Table, TableError};
