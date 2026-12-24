//! The replay of a recorded game that ended, built from its recipe and log as any seat knew it, page by page, and kept.

use mtg_core::ids::PlayerId;
use mtg_engine::state::GameResult;
use serde::Serialize;

use super::Registry;
use super::resume::decode;
use crate::cards::off_runtime;
use crate::game_id::GameId;
use crate::records::{GameRecord, RecordStatus};
use crate::replay::{Page, ReplayBuild};
use crate::store::EventStore;
use crate::user_id::UserId;

/// Why a replay was not given.
#[derive(Debug, PartialEq, Eq)]
pub enum ReplayRefusal {
    /// No recorded game of that id has ended (or the server keeps no records), or it has no such seat or page.
    NotFound,
    /// The game could not be rebuilt or read; the detail went to the log.
    Failed,
}

/// One page of a replay ready to send: the body of [`mtg_protocol::Replay`] with its steps as built JSON.
#[derive(Debug, Serialize)]
pub struct ReplayBody {
    /// The seat the asking account held.
    pub seat: Option<PlayerId>,
    /// The seat the steps are seen from.
    pub viewer: PlayerId,
    /// Every seat's name, in seat order.
    pub names: Vec<String>,
    /// How the game ended.
    pub result: Option<GameResult>,
    /// How many steps the whole replay has.
    pub total: u32,
    /// The index of the page's first step.
    pub first: u32,
    /// The page's steps as JSON.
    pub steps: Page,
}

/// How many threads build one replay: half the machine at most, so the games being played keep theirs.
fn workers() -> usize {
    std::thread::available_parallelism().map_or(1, |cores| (cores.get() / 2).clamp(1, 4))
}

impl Registry {
    /// Page `page` of the replay of game `id` seen from `seat` (the seat `user` held when absent, else the first): a
    /// game that ended hides nothing, so any account sees any seat's hand and every card that seat knew. Only a recorded
    /// game that ended has one. Each seat's replay is built once in the background and kept
    /// ([`crate::replay::ReplayCache`]); a page is answered as soon as it is built.
    pub async fn replay(
        &self,
        id: GameId,
        user: Option<UserId>,
        seat: Option<usize>,
        page: usize,
    ) -> Result<ReplayBody, ReplayRefusal> {
        let records = self.shared.records.clone().ok_or(ReplayRefusal::NotFound)?;
        let record = records
            .get(id)
            .await
            .map_err(|error| replay_failed(id, &error.to_string()))?
            .filter(|record| record.status == RecordStatus::Finished)
            .ok_or(ReplayRefusal::NotFound)?;
        let own = user.and_then(|user| {
            record
                .seats
                .iter()
                .find(|seat| seat.user == Some(user))
                .map(|seat| PlayerId::from_index(seat.seat))
        });
        let viewer = match seat {
            Some(seat) if seat < record.seats.len() => PlayerId::from_index(seat),
            Some(_) => return Err(ReplayRefusal::NotFound),
            None => own.unwrap_or(PlayerId::from_index(0)),
        };
        let build = if let Some(build) = self.shared.replays.get(id, viewer) {
            build
        } else {
            let (setup, events) = self.rebuild(id, &record).await?;
            self.shared.replays.get_or_start(id, viewer, || {
                ReplayBuild::start(setup, events, viewer, workers())
            })
        };
        if page >= build.pages() {
            return Err(ReplayRefusal::NotFound);
        }
        let steps = build
            .page(page)
            .await
            .ok_or_else(|| replay_failed(id, "the build failed"))?;
        Ok(ReplayBody {
            seat: own,
            viewer,
            names: record.seats.iter().map(|seat| seat.name.clone()).collect(),
            result: record.result,
            total: u32::try_from(build.total()).unwrap_or(u32::MAX),
            first: u32::try_from(page * crate::replay::PAGE_STEPS).unwrap_or(u32::MAX),
            steps,
        })
    }

    /// The setup and log of recorded game `id`, under the cards it was played with.
    async fn rebuild(
        &self,
        id: GameId,
        record: &GameRecord,
    ) -> Result<(mtg_engine::GameSetup, Vec<mtg_engine::Event>), ReplayRefusal> {
        let records = self.shared.records.clone().ok_or(ReplayRefusal::NotFound)?;
        let recipe = decode(record).map_err(|unloadable| replay_failed(id, &unloadable.detail))?;
        let catalog = self
            .catalog_of(&recipe)
            .await
            .map_err(|unloadable| replay_failed(id, &unloadable.detail))?;
        let setup = recipe
            .build_with(&catalog)
            .map_err(|error| replay_failed(id, &error.to_string()))?;
        let events = records
            .store()
            .load(id)
            .await
            .map_err(|error| replay_failed(id, &error.to_string()))?;
        Ok((setup, events))
    }
}

/// Logs why the replay of `id` failed.
fn replay_failed(id: GameId, detail: &str) -> ReplayRefusal {
    tracing::error!(game = %id, %detail, "replay failed");
    ReplayRefusal::Failed
}

impl Registry {
    /// Each seat's life at the end of recorded game `id` and whether it ended as a Spirit; `None` until the game has
    /// ended, or on a server that keeps no records.
    pub(crate) async fn final_seats(
        &self,
        id: GameId,
    ) -> Result<Option<Vec<(i32, bool)>>, ReplayRefusal> {
        let Some(records) = self.shared.records.clone() else {
            return Ok(None);
        };
        let failed = |detail: String| {
            tracing::error!(game = %id, %detail, "the end of a game could not be read");
            ReplayRefusal::Failed
        };
        let Some(record) = records
            .get(id)
            .await
            .map_err(|error| failed(error.to_string()))?
            .filter(|record| record.status == RecordStatus::Finished)
        else {
            return Ok(None);
        };
        let recipe = decode(&record).map_err(|unloadable| failed(unloadable.detail))?;
        let catalog = self
            .catalog_of(&recipe)
            .await
            .map_err(|unloadable| failed(unloadable.detail))?;
        let setup = recipe
            .build_with(&catalog)
            .map_err(|error| failed(error.to_string()))?;
        let events = records
            .store()
            .load(id)
            .await
            .map_err(|error| failed(error.to_string()))?;
        // A whole game is played again here, so it leaves the runtime's workers alone.
        let ended = off_runtime(move || {
            mtg_engine::replay(&setup, &events).map(|state| {
                state
                    .players()
                    .iter()
                    .map(|player| (player.life(), player.is_spirit()))
                    .collect()
            })
        })
        .await
        .map_err(|error| failed(error.to_string()))?;
        ended.map(Some).map_err(|error| failed(error.to_string()))
    }
}
