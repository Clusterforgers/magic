//! What one finished game says about each seat, as it is stored.

use std::collections::BTreeMap;

use mtg_core::color::Color;
use mtg_protocol::rest::{StatKey, StatsCard};
use serde::{Deserialize, Serialize};

/// The version of the definitions; raised with every change to what the fold counts, so stored facts of an older one
/// are counted again.
pub const FACTS_VERSION: u32 = 1;

/// The facts of one finished game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameFacts {
    /// The definitions they were counted with ([`FACTS_VERSION`]).
    pub version: u32,
    /// Whether the log reaches the end of the game.
    pub ended: bool,
    /// Turns of the table.
    pub turns: u32,
    /// Events of the log that were not understood and left out.
    pub skipped: u32,
    /// The team of each seat, at a table with teams.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teams: Option<Vec<u32>>,
    /// The seats in seat order.
    pub seats: Vec<SeatFacts>,
}

/// The facts of one seat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatFacts {
    /// Its place, 1 for the winner; a team's place for its members.
    pub place: u32,
    /// Whether it won, alone or with its team.
    pub won: bool,
    /// The table's turn it went out on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_on_turn: Option<u32>,
    /// The seat that knocked it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_by: Option<usize>,
    /// The table's turn an opponent first dealt it damage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hurt_on_turn: Option<u32>,
    /// The counted things; one that is 0 is left out, but `lowest_life` never is.
    pub values: BTreeMap<StatKey, i32>,
    /// What it did to each opponent, in seat order; those it did nothing to while they were in are left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub against: Vec<Against>,
    /// The cards it cast or dealt damage to players with, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<CardFacts>,
    /// The source of its biggest hit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_card: Option<StatsCard>,
    /// Its commanders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commanders: Vec<StatsCard>,
    /// The color identity of its commanders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<Color>,
    /// What only the style reads.
    #[serde(default)]
    pub style: StyleFacts,
}

impl SeatFacts {
    /// The value of `key`, 0 when it was left out.
    pub fn value(&self, key: StatKey) -> i32 {
        self.values.get(&key).copied().unwrap_or(0)
    }

    /// What it did to `seat`, when it did anything.
    pub fn against(&self, seat: usize) -> Option<&Against> {
        self.against.iter().find(|one| one.seat == seat)
    }
}

/// What one seat did to an opponent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Against {
    /// The opponent.
    pub seat: usize,
    /// Damage dealt to it.
    pub damage: u32,
    /// Creatures it was attacked with.
    pub attacks: u32,
    /// Creatures anybody was attacked with while it was in the game.
    pub attacks_all: u32,
    /// Thousandths of the creatures an even split over the opponents then in the game would have sent at it.
    pub attacks_even: u32,
    /// Its permanents and spells removed or countered.
    pub removal: u32,
}

/// What a seat did with one card, by name; a face-down one is never here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFacts {
    /// The card.
    #[serde(flatten)]
    pub card: StatsCard,
    /// Times it was cast.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub casts: u32,
    /// Damage it dealt to opponents.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damage: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// Counts that only the playing style reads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleFacts {
    /// The damage to opponents, each point times the seat's own turn it was dealt on.
    pub damage_turns: u32,
    /// Times an attacking creature dealt combat damage to an opponent.
    pub hits: u32,
}
