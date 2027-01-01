//! How much one game may hold and one effect may do (`docs/engine.md`, Bounds): more is left to the table, so no game takes
//! the memory of the others. Tokens that double tokens pass any number within a few turns.

use crate::error::EngineError;
use crate::state::GameState;
use crate::zones::Zone;

/// The permanents a battlefield may hold once an effect has made its tokens.
pub const MAX_PERMANENTS: usize = 20_000;

/// How many times one effect may do its thing at once: the cards drawn, the dice rolled, the mana added, the copies made.
pub const MAX_AT_ONCE: usize = 20_000;

/// The events one answer may set off: what it makes is held whole until it is stored and told. The answer that passes it is
/// refused and changes nothing.
pub const MAX_EVENTS_AT_ONCE: usize = 100_000;

/// More than a game may hold or do at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} at once is more than a game holds")]
pub struct TooMany(pub u64);

impl From<TooMany> for EngineError {
    fn from(error: TooMany) -> Self {
        EngineError::TooMany(error)
    }
}

/// `count` when one effect may do as much at once.
pub(crate) fn at_once(count: usize) -> Result<usize, TooMany> {
    if count > MAX_AT_ONCE {
        return Err(TooMany(count as u64));
    }
    Ok(count)
}

/// `count` tokens when the battlefield has room for them.
pub(crate) fn tokens(state: &GameState, count: usize) -> Result<usize, TooMany> {
    let held = state.zone(Zone::Battlefield).len();
    if held.saturating_add(count) > MAX_PERMANENTS && count > 1 {
        return Err(TooMany(count as u64));
    }
    Ok(count)
}
