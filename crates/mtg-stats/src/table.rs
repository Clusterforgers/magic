//! What the fold knows of a table before the first event: the cards by object id, the commanders, the teams.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::teams::Teams;
use mtg_engine::error::SetupError;
use mtg_engine::zones::Zone;
use mtg_engine::{GameSetup, GameState};
use mtg_protocol::rest::StatsCard;
use thiserror::Error;

/// Why a table could not be read from a setup.
#[derive(Debug, Error)]
pub enum TableError {
    /// The setup cannot be played.
    #[error("the setup does not start: {0}")]
    Setup(#[from] SetupError),
}

/// One object of the table before the game starts.
#[derive(Debug, Clone)]
pub(crate) struct Card {
    pub(crate) owner: usize,
    pub(crate) definition: Arc<CardDefinition>,
    pub(crate) commander: bool,
    pub(crate) zone: Zone,
}

/// A table as it is laid out before the first event.
#[derive(Debug, Clone)]
pub struct Table {
    pub(crate) cards: BTreeMap<ObjectId, Card>,
    pub(crate) lives: Vec<i32>,
    pub(crate) teams: Option<Teams>,
    pub(crate) commanders: Vec<Vec<StatsCard>>,
    pub(crate) colors: Vec<Vec<Color>>,
}

/// The card as the statistics name it.
pub(crate) fn named(card: &CardDefinition) -> StatsCard {
    StatsCard {
        name: card.name.clone(),
        oracle_id: card.identity.as_ref().map(|card| card.oracle_id.clone()),
    }
}

impl Table {
    /// The table of `setup`, with the object ids the engine gives its cards.
    pub fn from_setup(setup: &GameSetup) -> Result<Table, TableError> {
        let state = GameState::from_setup(setup)?;
        let seats = state.players().len();
        let mut commanders = vec![Vec::new(); seats];
        let mut colors = vec![Vec::new(); seats];
        for id in state.commanders() {
            let Some(object) = state.object(id) else {
                continue;
            };
            let seat = object.owner().index();
            let card = object.whole_card();
            if let (Some(list), Some(all)) = (commanders.get_mut(seat), colors.get_mut(seat)) {
                list.push(named(card));
                all.extend(card.color_identity().iter());
            }
        }
        for all in &mut colors {
            all.sort_by_key(|color: &Color| color.index());
            all.dedup();
        }
        let mut cards: BTreeMap<ObjectId, Card> = state
            .objects()
            .map(|object| {
                let card = Card {
                    owner: object.owner().index(),
                    definition: Arc::new(object.whole_card().clone()),
                    commander: state.is_commander(object.id()),
                    zone: object.zone(),
                };
                (object.id(), card)
            })
            .collect();
        // A companion is no object before it is put into a hand; it takes the ids after every other card.
        let mut next = cards.keys().next_back().map_or(0, |id| id.0 + 1);
        for (owner, player) in setup.players.iter().enumerate() {
            if let Some(card) = &player.companion {
                let card = Card {
                    owner,
                    definition: Arc::clone(card),
                    commander: false,
                    zone: Zone::Command(PlayerId::from_index(owner)),
                };
                cards.insert(ObjectId(next), card);
                next += 1;
            }
        }
        Ok(Table {
            cards,
            lives: state
                .players()
                .iter()
                .map(mtg_engine::player::Player::life)
                .collect(),
            teams: state.teams().cloned(),
            commanders,
            colors,
        })
    }

    /// How many seats the table has.
    pub fn seats(&self) -> usize {
        self.lives.len()
    }

    /// Whether the table plays in teams.
    pub fn in_teams(&self) -> bool {
        self.teams.is_some()
    }

    /// The team of `seat`; a seat of its own without teams.
    pub(crate) fn team_of(&self, seat: usize) -> u32 {
        self.teams
            .as_ref()
            .and_then(|teams| teams.seats.get(seat).copied())
            .unwrap_or_else(|| u32::try_from(seat).unwrap_or(u32::MAX))
    }

    /// Whether `other` is an opponent of `seat`.
    pub(crate) fn opposed(&self, seat: usize, other: usize) -> bool {
        self.team_of(seat) != self.team_of(other)
    }
}
