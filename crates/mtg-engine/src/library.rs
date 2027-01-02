//! Looking at libraries: what the `LibraryLooked`, `CardsFound`, `Scried`, `Surveilled` and `Revealed` events say.
//!
//! They tell what a player learned; `Scried` and `Surveilled` also change the game, by putting the cards looked at
//! back (`fold/zones.rs`). The first three are private to the player who looked, so the protocol shows other seats counts
//! only; a reveal is public.

use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::state::GameState;
use crate::zones::Zone;

/// The top `count` cards of a player's library, the top card first; fewer when the library is shorter.
pub(crate) fn top_cards(state: &GameState, player: PlayerId, count: usize) -> Vec<ObjectId> {
    state
        .zone(Zone::Library(player))
        .iter()
        .rev()
        .take(count)
        .copied()
        .collect()
}

/// A player looked at cards in a library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LibraryLooked {
    /// Who looked.
    pub player: PlayerId,
    /// The cards, top first.
    pub cards: Vec<ObjectId>,
}

/// A player looked at the whole hand of a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HandLooked {
    /// Who looked.
    pub player: PlayerId,
    /// Whose hand.
    pub of: PlayerId,
    /// The cards, in the order of the hand.
    pub cards: Vec<ObjectId>,
}

/// A player found cards by searching a zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CardsFound {
    /// Who searched.
    pub player: PlayerId,
    /// The zone searched.
    pub zone: Zone,
    /// The cards found.
    pub cards: Vec<ObjectId>,
    /// The search one effect began goes on ("search your library for a Forest card and a Plains card"): the library is
    /// searched once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub goes_on: bool,
}

/// A player scried: some of the cards looked at stay on top, the others go to the bottom (CR 701.22).
///
/// Together the two lists are the top cards of the library, so the event reorders it. Both read from the top down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Scried {
    /// Who scried.
    pub player: PlayerId,
    /// The cards that stay on top, the next card drawn first.
    pub top: Vec<ObjectId>,
    /// The cards put on the bottom, the last of them the bottom card.
    pub bottom: Vec<ObjectId>,
}

/// A player surveilled: some of the cards looked at stay on top, the others are to be put into the graveyard
/// (CR 701.25).
///
/// Together the two lists are the top cards of the library. The event puts the cards that stay on top in their order
/// and leaves the others just beneath them; the moves to the graveyard follow as `ZoneChanged` events, so the
/// replacement effects see each one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Surveilled {
    /// Who surveilled.
    pub player: PlayerId,
    /// The cards that stay on top, the next card drawn first.
    pub top: Vec<ObjectId>,
    /// The cards that go into the graveyard.
    pub graveyard: Vec<ObjectId>,
}

/// A player revealed cards to every player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Revealed {
    /// Who revealed them.
    pub player: PlayerId,
    /// The cards.
    pub cards: Vec<ObjectId>,
}
