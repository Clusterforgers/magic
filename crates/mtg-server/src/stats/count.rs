//! Counting one recorded game: its recipe and log in, its facts out.

use std::collections::BTreeMap;

use mtg_protocol::rest::StatsGames;
use mtg_stats::{GameFacts, Table, fold_stored};
use serde_json::Value;

use crate::demo;
use crate::recipe::{Catalog, DeckRef, GameRecipe};

/// A counted game as it is stored.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Counted {
    pub(crate) kind: StatsGames,
    pub(crate) facts: GameFacts,
    /// What the recipe says of each seat, in seat order.
    pub(crate) seats: Vec<CountedSeat>,
}

/// What a recipe says of one seat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CountedSeat {
    pub(crate) bot: bool,
    pub(crate) deck: Option<String>,
    pub(crate) deck_public: bool,
}

/// Why a game was not counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotCounted {
    /// The database could not be read; it is worth another try soon.
    Later(String),
    /// The game itself cannot be counted by this server.
    Failed(String),
}

/// Which kind of game a recipe makes.
pub(crate) fn kind_of(recipe: &GameRecipe) -> StatsGames {
    if recipe.campaign.is_some() {
        StatsGames::Delves
    } else if recipe.decks.len().saturating_sub(recipe.bots.len()) >= 2 {
        StatsGames::People
    } else {
        StatsGames::Bots
    }
}

fn seats_of(recipe: &GameRecipe) -> Vec<CountedSeat> {
    recipe
        .decks
        .iter()
        .enumerate()
        .map(|(seat, deck)| {
            let (name, public) = match deck {
                DeckRef::Demo { id } => (demo::find(id).map(|deck| deck.name.to_owned()), true),
                DeckRef::Oracle { note, .. } => note.as_ref().map_or((None, false), |note| {
                    let name = note.hidden.as_ref().unwrap_or(&note.name);
                    (Some(name.clone()), note.public)
                }),
            };
            CountedSeat {
                bot: recipe.bots.iter().any(|bot| bot.seat.index() == seat),
                deck: name,
                deck_public: public,
            }
        })
        .collect()
}

/// Counts the game `recipe` made with the cards of `catalog` from its stored `events`. A card that changed since is no
/// hindrance: the facts read names, types and who did what, which the log fixes.
pub(crate) fn count(
    mut recipe: GameRecipe,
    catalog: &Catalog,
    events: Vec<Value>,
) -> Result<Counted, NotCounted> {
    recipe.fingerprints = Vec::new();
    recipe.conjured = BTreeMap::new();
    let failed = |error: &dyn std::fmt::Display| NotCounted::Failed(error.to_string());
    let setup = recipe.build_with(catalog).map_err(|error| failed(&error))?;
    let table = Table::from_setup(&setup).map_err(|error| failed(&error))?;
    let facts = fold_stored(&table, events);
    if !facts.ended {
        return Err(NotCounted::Failed("its log does not end".to_owned()));
    }
    Ok(Counted {
        kind: kind_of(&recipe),
        facts,
        seats: seats_of(&recipe),
    })
}
