//! What the player statistics need of the registry: a recorded game counted under its cards, and whether anybody plays.

use super::Registry;
use super::resume::decode;
use crate::cards::{CatalogError, off_runtime};
use crate::game_id::GameId;
use crate::records::{RecordError, RecordStatus};
use crate::stats::{Counted, NotCounted, count};

impl Registry {
    /// Counts recorded game `id` from its stored recipe and log, the work on the blocking pool; the record is only read.
    pub(crate) async fn count_game(&self, id: GameId) -> Result<Counted, NotCounted> {
        let gone = || NotCounted::Failed("no finished game of that id is on record".to_owned());
        let records = self.shared.records.clone().ok_or_else(gone)?;
        let record = records
            .get(id)
            .await
            .map_err(|error| match error {
                RecordError::Unavailable(detail) => NotCounted::Later(detail),
                other => NotCounted::Failed(other.to_string()),
            })?
            .filter(|record| record.status == RecordStatus::Finished)
            .ok_or_else(gone)?;
        if record.origin.is_some() {
            return Err(NotCounted::PlayedOn);
        }
        let recipe = decode(&record).map_err(|error| NotCounted::Failed(error.detail))?;
        let catalog = match &self.shared.cards {
            _ if recipe.oracle_ids().is_empty() => crate::recipe::Catalog::default(),
            Some(cards) => cards
                .catalog_for(&recipe)
                .await
                .map_err(|error| match error {
                    CatalogError::Database(detail) => NotCounted::Later(detail),
                    other => NotCounted::Failed(other.to_string()),
                })?,
            None => return Err(NotCounted::Failed("the server has no cards".to_owned())),
        };
        let events = records
            .store()
            .read_raw(id)
            .await
            .map_err(|error| NotCounted::Later(error.to_string()))?;
        off_runtime(move || count(recipe, &catalog, events))
            .await
            .map_err(|error| NotCounted::Failed(error.to_string()))?
    }

    /// Whether any table is being played: a game that runs with somebody connected.
    pub(crate) fn anybody_plays(&self) -> bool {
        self.games().values().any(|entry| {
            entry.handle.glance().is_some_and(|status| {
                status.started && status.result.is_none() && !status.connected.is_empty()
            })
        })
    }
}
