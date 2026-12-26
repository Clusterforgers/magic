//! The replays of recorded games that ended: read from their films, and which game is filmed when (`docs/replays.md`).

use std::sync::Arc;
use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_engine::state::GameResult;
use mtg_protocol::film;
use mtg_protocol::rest::ReplayHead;
use serde::Serialize;
use serde_json::value::RawValue;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::Registry;
use super::resume::decode;
use crate::cards::{CatalogError, off_runtime};
use crate::films::{Awaited, Films, Making, Outline, Reel, Take, unpack};
use crate::game_id::GameId;
use crate::recipe::{Catalog, RecipeError};
use crate::records::{GameRecord, RecordError, RecordStatus};
use crate::replay::PAGE_STEPS;
use crate::store::EventStore as _;
use crate::user_id::UserId;

/// The pause before the next film nobody waits for.
const QUIET_PAUSE: Duration = Duration::from_millis(200);
/// How often it is looked whether the players are gone before such a film is begun.
const BUSY_PAUSE: Duration = Duration::from_secs(10);
/// The same for one under way.
const WHILE_PLAYED: Duration = Duration::from_millis(500);
/// The pause after the database could not be read.
const RETRY_PAUSE: Duration = Duration::from_mins(1);

/// How often a page is looked for in the store and among the films being made before the asker is told that it failed.
const LOOKS: usize = 3;

/// Why a replay was not given.
#[derive(Debug, PartialEq, Eq)]
pub enum ReplayRefusal {
    /// No recorded game of that id has ended (or the server keeps no records), nothing of its log folds, or it has no
    /// such seat or page.
    NotFound,
    /// The film could not be made or read; the detail went to the log.
    Failed,
}

/// Whose eyes a replay is seen through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReplayView {
    /// The seat the asker held, else the first.
    #[default]
    Own,
    /// This seat's.
    Seat(usize),
    /// A spectator's: the table without any hand.
    Table,
}

/// One page of a replay ready to send: the body of [`mtg_protocol::Replay`] with its steps as stored JSON.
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
    pub steps: Box<RawValue>,
}

/// Why a game has no reel.
enum NoReel {
    /// The database could not be read; another try may do.
    Later(String),
    /// Its record builds no game this server could show.
    Never(String),
}

impl From<RecordError> for NoReel {
    fn from(error: RecordError) -> NoReel {
        match error {
            RecordError::Unavailable(detail) => NoReel::Later(detail),
            other => NoReel::Never(other.to_string()),
        }
    }
}

fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

/// The seat `user` held in the game of `record`.
fn seat_of(record: &GameRecord, user: Option<UserId>) -> Option<PlayerId> {
    let user = user?;
    let held = record.seats.iter().find(|seat| seat.user == Some(user))?;
    Some(PlayerId::from_index(held.seat))
}

fn names_of(record: &GameRecord) -> Vec<String> {
    record.seats.iter().map(|seat| seat.name.clone()).collect()
}

impl Registry {
    /// Page `page` of the replay of game `id` seen as `view` says: a game that ended hides nothing, so any account sees
    /// any seat's hand and every card that seat knew. Only a recorded game that ended has one. It comes from the game's
    /// film; one without is filmed now and a page is answered as soon as it is made.
    pub async fn replay(
        &self,
        id: GameId,
        user: Option<UserId>,
        view: ReplayView,
        page: usize,
    ) -> Result<ReplayBody, ReplayRefusal> {
        let (films, record) = self.ended_record(id).await?;
        let own = seat_of(&record, user);
        let viewer = match view {
            ReplayView::Seat(seat) if seat < record.seats.len() => seat,
            ReplayView::Seat(_) => return Err(ReplayRefusal::NotFound),
            ReplayView::Own => own.map_or(0, PlayerId::index),
            ReplayView::Table => record.seats.len(),
        };
        let (format, packed, total) = self.page_of(&films, id, viewer, page).await?;
        let steps = off_runtime(move || {
            let json = unpack(&packed).map_err(|error| error.to_string())?;
            film::page_of_today(format, json)
                .and_then(RawValue::from_string)
                .map_err(|error| error.to_string())
        })
        .await
        .map_err(|error| replay_failed(id, &error.to_string()))?
        .map_err(|error| replay_failed(id, &error))?;
        Ok(ReplayBody {
            seat: own,
            viewer: PlayerId::from_index(viewer),
            names: names_of(&record),
            result: record.result,
            total,
            first: count(page * PAGE_STEPS),
            steps,
        })
    }

    /// What the replay of game `id` holds, for the page to lay out before any step is loaded.
    pub async fn replay_head(
        &self,
        id: GameId,
        user: Option<UserId>,
    ) -> Result<ReplayHead, ReplayRefusal> {
        let (films, record) = self.ended_record(id).await?;
        let Outline {
            source,
            steps,
            head,
        } = self.outline_of(&films, id).await?;
        Ok(ReplayHead {
            seat: seat_of(&record, user),
            names: names_of(&record),
            result: record.result,
            total: count(steps),
            turns: head.turns,
            life: head.life,
            moments: head.moments,
            reactions: head.reactions,
            source,
            cut_short: head.cut_short,
        })
    }

    /// The films of this server and the record of game `id`, once it ended.
    async fn ended_record(&self, id: GameId) -> Result<(Arc<Films>, GameRecord), ReplayRefusal> {
        let (Some(records), Some(films)) = (&self.shared.records, &self.shared.films) else {
            return Err(ReplayRefusal::NotFound);
        };
        let record = records
            .get(id)
            .await
            .map_err(|error| replay_failed(id, &error.to_string()))?
            .filter(|record| record.status == RecordStatus::Finished)
            .ok_or(ReplayRefusal::NotFound)?;
        Ok((Arc::clone(films), record))
    }

    /// The film of `id` while it is made, now begun if there is none to be had.
    fn awaited(&self, films: &Arc<Films>, id: GameId) -> Option<Arc<Making>> {
        let making = if let Some(take) = films.begin(id) {
            let making = Arc::clone(take.making());
            tokio::spawn(self.clone().film_asked(id, take));
            making
        } else {
            films.making(id)?
        };
        making.await_it();
        Some(making)
    }

    /// Page `page` of the film of `id` for viewer `viewer`: its format, the packed page and how many steps the film has.
    async fn page_of(
        &self,
        films: &Arc<Films>,
        id: GameId,
        viewer: usize,
        page: usize,
    ) -> Result<(u32, Arc<[u8]>, u32), ReplayRefusal> {
        for _ in 0..LOOKS {
            if let Some(making) = films.making(id) {
                making.await_it();
                match making.page(viewer, page).await {
                    Awaited::Page(packed, steps) => {
                        return Ok((film::FILM_FORMAT, packed, count(steps)));
                    }
                    Awaited::Missing => return Err(ReplayRefusal::NotFound),
                    Awaited::Over => {}
                }
            }
            let stored = films
                .store()
                .page(id, viewer, page)
                .await
                .map_err(|error| replay_failed(id, &error.to_string()))?;
            if let Some(stored) = stored {
                let packed = stored.packed.ok_or(ReplayRefusal::NotFound)?;
                return Ok((stored.format, Arc::from(packed), stored.steps));
            }
            self.awaited(films, id);
        }
        Err(replay_failed(id, "its film was not made"))
    }

    /// The outline of the film of `id`.
    async fn outline_of(&self, films: &Arc<Films>, id: GameId) -> Result<Outline, ReplayRefusal> {
        for _ in 0..LOOKS {
            if let Some(making) = films.making(id) {
                making.await_it();
                if let Some(outline) = making.outline().await {
                    return Ok(outline);
                }
            }
            let stored = films
                .store()
                .get(id)
                .await
                .map_err(|error| replay_failed(id, &error.to_string()))?;
            if let Some(stored) = stored {
                let head = stored.head.ok_or(ReplayRefusal::NotFound)?;
                return Ok(Outline {
                    source: stored.source,
                    steps: usize::try_from(stored.steps).unwrap_or(usize::MAX),
                    head: film::head_of_today(stored.format, head)
                        .map_err(|error| replay_failed(id, &error.to_string()))?,
                });
            }
            self.awaited(films, id);
        }
        Err(replay_failed(id, "its film was not made"))
    }
}

impl Registry {
    /// Films game `id`, which somebody waits for.
    async fn film_asked(self, id: GameId, take: Take) {
        let films = self.shared.films.clone();
        let Some(films) = films else {
            return;
        };
        let _lane = films.lane().await;
        self.film_stored(id, take, || {}).await;
    }

    /// Films the finished games that have no film, newest first and one at a time while nobody plays, until `stop` fires:
    /// those that ended before films were kept, and those whose filming a stop of the server cut off.
    pub(crate) fn spawn_filmer(&self, stop: watch::Receiver<bool>) -> JoinHandle<()> {
        let registry = self.clone();
        let mut stopped = stop.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = stopped.wait_for(|stopping| *stopping) => {}
                () = registry.film_missing(&stop) => {}
            }
        })
    }

    async fn film_missing(&self, stop: &watch::Receiver<bool>) {
        let Some(films) = &self.shared.films else {
            return;
        };
        let missing = loop {
            match films.store().missing().await {
                Ok(missing) => break missing,
                Err(error) => {
                    tracing::warn!(%error, "the games to film could not be listed");
                    tokio::time::sleep(RETRY_PAUSE).await;
                }
            }
        };
        loop {
            match films.store().list_moments().await {
                Ok(0) => break,
                Ok(games) => tracing::info!(games, "the moments of older games were listed"),
                Err(error) => {
                    // The next start tries again.
                    tracing::warn!(%error, "the moments of older games could not be listed");
                    break;
                }
            }
        }
        if missing.is_empty() {
            return;
        }
        tracing::info!(games = missing.len(), "filming the games without a film");
        for game in missing {
            while self.anybody_plays() {
                tokio::time::sleep(BUSY_PAUSE).await;
            }
            self.film_unasked(films, game, stop.clone()).await;
            tokio::time::sleep(QUIET_PAUSE).await;
        }
        tracing::info!("every finished game was filmed");
    }

    /// Films game `id` for nobody in particular and returns once that is done. It waits while anybody plays, unless
    /// somebody asks for the film meanwhile.
    async fn film_unasked(&self, films: &Arc<Films>, id: GameId, stop: watch::Receiver<bool>) {
        let Some(take) = films.begin(id) else {
            return;
        };
        // Somebody may have asked for it since it was listed.
        if !matches!(films.store().get(id).await, Ok(None)) {
            return;
        }
        let (registry, making) = (self.clone(), Arc::clone(take.making()));
        let pause = move || {
            // A sender that is gone is a server that is gone.
            while !*stop.borrow()
                && stop.has_changed().is_ok()
                && registry.anybody_plays()
                && !making.awaited()
            {
                std::thread::sleep(WHILE_PLAYED);
            }
        };
        self.film_stored(id, take, pause).await;
    }

    /// Films game `id` from its record and log.
    async fn film_stored(&self, id: GameId, take: Take, pause: impl Fn() + Send + 'static) {
        match self.reel_of(id).await {
            Ok(reel) => take.make(reel, pause).await,
            Err(NoReel::Never(detail)) => take.none(detail).await,
            Err(NoReel::Later(detail)) => {
                tracing::warn!(game = %id, %detail, "a finished game waits to be filmed");
            }
        }
    }

    /// The setup and log of recorded game `id`. A film is made of facts, so a card that changed since is no hindrance:
    /// the game is laid out with the cards as they were when they are still to be had, else with those of today.
    async fn reel_of(&self, id: GameId) -> Result<Reel, NoReel> {
        let gone = || NoReel::Never("no finished game of that id is on record".to_owned());
        let records = self.shared.records.clone().ok_or_else(gone)?;
        let record = records
            .get(id)
            .await?
            .filter(|record| record.status == RecordStatus::Finished)
            .ok_or_else(gone)?;
        let recipe = decode(&record).map_err(|error| NoReel::Never(error.detail))?;
        let catalog = match &self.shared.cards {
            _ if recipe.oracle_ids().is_empty() => Catalog::default(),
            Some(cards) => {
                cards
                    .catalog_then_or_now(&recipe)
                    .await
                    .map_err(|error| match error {
                        CatalogError::Database(detail) => NoReel::Later(detail),
                        other => NoReel::Never(other.to_string()),
                    })?
            }
            None => return Err(NoReel::Never("the server has no cards".to_owned())),
        };
        let log = records
            .store()
            .read_raw(id)
            .await
            .map_err(|error| NoReel::Later(error.to_string()))?;
        let shown = match &self.shared.films {
            Some(films) => films.store().reactions(id).await?,
            None => Vec::new(),
        };
        // Fingerprinting a deck and reading a log are too long for the runtime's workers.
        off_runtime(move || {
            let (setup, same_cards) = match recipe.build_with(&catalog) {
                Ok(setup) => (setup, recipe.is_fingerprinted()),
                Err(_) => (recipe.unchecked().build_with(&catalog)?, false),
            };
            Ok(Reel::new(setup, log, same_cards).with_reactions(shown))
        })
        .await
        .map_err(|error| NoReel::Never(error.to_string()))?
        .map_err(|error: RecipeError| {
            NoReel::Never(format!("its table cannot be laid out: {error}"))
        })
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
