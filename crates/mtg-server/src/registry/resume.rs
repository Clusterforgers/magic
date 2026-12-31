//! Boot: bringing the games an earlier process left unfinished back to life.

use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::GameSetup;
use tokio::task::JoinSet;

use super::again::slots_of;
use super::{Cause, Entry, Parts, Registry, SeatSlot};
use crate::actor::{StartError, resume_named};
use crate::game_id::GameId;
use crate::recipe::{Catalog, FormatKind, GameRecipe, RecipeError};
use crate::recorder::Recorder;
use crate::records::{GameRecord, GameRecords, RecordError, RecordStatus, SeatState};
use crate::seat_deck::SeatDecks;
use crate::secret::TokenDigest;

/// What [`Registry::resume`] did with the games it found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResumeReport {
    /// Games running again, lobbies included.
    pub resumed: usize,
    /// Of those, the games that are back in their lobby (nothing was stored of them).
    pub lobbies: usize,
    /// Games whose log shows they ended; their record was corrected and they were not loaded.
    pub finished: usize,
    /// Lobbies older than the retention rule, dropped instead of resumed.
    pub expired: usize,
    /// Games that could not be loaded; each is marked failed in its record.
    pub failed: Vec<GameId>,
    /// Games still being rebuilt when the boot went on without them; each joins the others once it is, or fails.
    pub late: Vec<GameId>,
}

/// How many games a boot waits a fair time for before it only glances at each.
const FAIR_WAITS: usize = 3;

/// What became of one stored game.
enum Outcome {
    Live { lobby: bool },
    Finished,
    Expired,
    Failed,
}

/// A recipe turned back into what the registry needs.
struct Unpacked {
    setup: GameSetup,
    format: FormatKind,
    seats: Vec<SeatSlot>,
    /// Whether the decks were compared with fingerprints stored in the recipe; false for a recipe
    /// that predates them.
    checked: bool,
    /// The decks of the seats if the game turns out to be in its lobby.
    decks: SeatDecks,
    /// The seats bots play, with the seed their choices come from.
    bots: (Vec<crate::bots::BotSeat>, u64),
}

/// Why a stored game cannot be loaded: the `detail` for the log and the record's `failure`, the
/// `cause` its players read, and the seat it is about when it is about one.
pub(super) struct Unloadable {
    pub(super) detail: String,
    cause: Cause,
    seat: Option<usize>,
}

impl Unloadable {
    fn new(detail: String, cause: Cause) -> Self {
        Unloadable {
            detail,
            cause,
            seat: None,
        }
    }
}

impl Registry {
    /// Loads every game that is still in its lobby or running and starts its actor from its log,
    /// keeping the seat tokens valid, so a client that comes back with its old token lands in the
    /// same game.
    ///
    /// A lobby has no log: it returns to its lobby (everybody must send `Ready` again) and keeps
    /// its age, so a lobby older than the retention rule is dropped instead. A game whose recipe or
    /// log does not load is marked failed and skipped, and so is one whose deck no longer matches
    /// the fingerprint stored at its creation (no event is replayed under other cards); a recipe
    /// that predates the fingerprints resumes unchecked, with a warning. Only an unreachable
    /// database is an error.
    /// Games already resumed count against the cap, which limits creation only. Without a database
    /// this does nothing.
    pub async fn resume(&self) -> Result<ResumeReport, RecordError> {
        let (report, _late) = self.resume_and_late().await?;
        Ok(report)
    }

    /// [`Registry::resume`] with the tasks that still rebuild the [`late`](ResumeReport::late) games.
    pub(crate) async fn resume_and_late(&self) -> Result<(ResumeReport, JoinSet<()>), RecordError> {
        let mut late = JoinSet::new();
        let mut report = ResumeReport::default();
        let Some(records) = self.shared.records.clone() else {
            return Ok((report, late));
        };
        for record in records.unfinished().await? {
            let id = record.id;
            let (registry, its_records) = (self.clone(), records.clone());
            let mut reviving =
                tokio::spawn(async move { registry.revive(&its_records, record).await });
            let limits = self.shared.pool.limits();
            // The first late games get a fair wait each; a boot that meets many does not add them all up.
            let wait = if report.late.len() < FAIR_WAITS {
                limits.limit / 3
            } else {
                limits.notice
            };
            let outcome = match tokio::time::timeout(wait, &mut reviving).await {
                Ok(Ok(outcome)) => outcome,
                Ok(Err(error)) => {
                    tracing::error!(game = %id, %error, "loading a stored game failed");
                    Outcome::Failed
                }
                Err(_) => {
                    tracing::warn!(game = %id, "a stored game takes long to rebuild; the boot goes on without it");
                    report.late.push(id);
                    // A set dropped by the caller stops the waiting, not the task that rebuilds.
                    late.spawn(async move {
                        let _ = reviving.await;
                    });
                    continue;
                }
            };
            match outcome {
                Outcome::Live { lobby } => {
                    report.resumed += 1;
                    report.lobbies += usize::from(lobby);
                }
                Outcome::Finished => report.finished += 1,
                Outcome::Expired => report.expired += 1,
                Outcome::Failed => report.failed.push(id),
            }
        }
        Ok((report, late))
    }

    // One straight path from the stored record to the live entry, each step a few lines.
    #[allow(clippy::too_many_lines)]
    async fn revive(&self, records: &GameRecords, record: GameRecord) -> Outcome {
        let id = record.id;
        let decoded = decode(&record);
        let delve = decoded.as_ref().ok().and_then(delve_of);
        let reads = decoded
            .as_ref()
            .map_or_default(|recipe| recipe.reads.clone());
        let unpacked = match decoded {
            Ok(recipe) => match self.catalog_of(&recipe).await {
                Ok(catalog) => unpack(&record, &recipe, &catalog),
                Err(unloadable) => Err(unloadable),
            },
            Err(unloadable) => Err(unloadable),
        };
        let Unpacked {
            setup,
            format,
            seats,
            checked,
            decks,
            bots,
        } = match unpacked {
            Ok(unpacked) => unpacked,
            Err(unloadable) => return give_up(records, id, unloadable).await,
        };
        // A lobby that was to go on from a replay goes back to it.
        let (decks, sat) = match self.opening_again(&record, &setup).await {
            Ok((opening, sat)) => (decks.with_opening(opening), sat),
            Err(detail) => return give_up(records, id, replay_failed(detail)).await,
        };
        let house_rules = setup.house_rules.clone();
        let names: Vec<String> = seats.iter().map(|slot| slot.name.clone()).collect();
        let joined = record.seats.iter().map(|seat| seat.joined).collect();
        let recorder = Recorder::new(records.clone(), id, joined, record.manual_play)
            .with_warmer(self.warmer(), Vec::new())
            .with_reads(self.read_repo(), reads)
            .with_ended(self.shared.ended.clone())
            .with_films(self.shared.films.clone());
        // Replaying a log is where a bug would panic or never end; that must cost one game, not the boot, so it runs on the
        // game's threads.
        let resuming = resume_named(
            records.store(),
            id,
            setup,
            self.shared.game,
            Some(recorder),
            names,
            Some(decks),
            self.shared.pool.for_game(id),
        );
        let handle = match Box::pin(resuming).await {
            Ok(handle) => handle,
            Err(StartError::TooLong) => {
                let detail = StartError::TooLong.to_string();
                return give_up(records, id, Unloadable::new(detail, Cause::TooLong)).await;
            }
            Err(error) => {
                return give_up(records, id, replay_failed(error.to_string())).await;
            }
        };
        if record.origin.is_none() {
            handle.time_choices(self.shared.choices.clone()).await;
        }
        for seat in record.seats.iter().filter(|seat| seat.hides_hand) {
            // A game that stopped is found out right below.
            let _ = handle
                .start_hidden(PlayerId::from_index(seat.seat), true)
                .await;
        }
        let Ok(status) = handle.status().await else {
            let detail = "the game's task stopped while resuming".to_owned();
            return give_up(records, id, replay_failed(detail)).await;
        };

        if let Some(result) = status.result {
            // The game ended but its record never heard; dropping the handle stops the actor.
            note(records.mark_finished(id, result).await, id);
            return Outcome::Finished;
        }
        if !status.started && record.age >= self.shared.retention.lobby_after {
            note(records.mark_expired(id).await, id);
            return Outcome::Expired;
        }
        // A game cannot begin while a seat is open, because nobody there can press Ready.
        if status.started && seats.iter().any(|slot| slot.state == SeatState::Open) {
            let detail = "the game began with a seat nobody holds".to_owned();
            return give_up(records, id, Unloadable::new(detail, Cause::EmptySeat)).await;
        }
        if status.started && record.status == RecordStatus::Lobby {
            note(records.mark_running(id).await, id);
        }
        let invites = if status.started {
            None
        } else {
            records.invites(id).await.unwrap_or_else(|error| {
                tracing::warn!(game = %id, %error, "could not load the invites of a lobby");
                None
            })
        };
        // A resumed game keeps the age it had, so the lobby clock does not restart with the boot.
        let now = Instant::now();
        let created = now.checked_sub(record.age).unwrap_or(now);
        let parts = Parts {
            visibility: record.visibility,
            format,
            house_rules,
            code: record.code_digest.map(TokenDigest::from_bytes),
            invites,
            recorded: true,
            seats,
            bots: bots.0.iter().map(|bot| bot.seat).collect(),
            delve,
            follows: record.follows.clone(),
            origin: record.origin,
            sat,
        };
        let holders = records
            .holders(id)
            .await
            .inspect_err(
                |error| tracing::warn!(game = %id, %error, "could not load who held a seat"),
            )
            .ok();
        let mut entry = Entry::new(handle.clone(), parts, created);
        entry.holders = holders;
        self.games().insert(id, entry);
        self.spawn_bots(id, &handle, &bots.0, bots.1);
        if checked {
            tracing::info!(game = %id, started = status.started, events = status.events, "game resumed");
        } else {
            tracing::warn!(
                game = %id,
                started = status.started,
                events = status.events,
                "game resumed without a deck check: its recipe has no deck fingerprints (stored before they existed)"
            );
        }
        Outcome::Live {
            lobby: !status.started,
        }
    }
}

impl Registry {
    /// The definitions of the cards a recipe names by oracle id, assembled from the database as it
    /// is now; none (and no database access) for a recipe that names none.
    pub(super) async fn catalog_of(&self, recipe: &GameRecipe) -> Result<Catalog, Unloadable> {
        let ids = recipe.oracle_ids();
        match (&self.shared.cards, ids.is_empty()) {
            (_, true) => Ok(Catalog::default()),
            (Some(cards), false) => cards.catalog_for(recipe).await.map_err(|error| {
                let detail = format!("the cards of its decks cannot be had: {error}");
                Unloadable::new(detail, Cause::Cards)
            }),
            (None, false) => Err(Unloadable::new(
                "its decks name cards by oracle id and this server has no card database".to_owned(),
                Cause::Cards,
            )),
        }
    }
}

/// The log of a game cannot be loaded or replayed.
fn replay_failed(detail: String) -> Unloadable {
    Unloadable::new(detail, Cause::Replay)
}

/// Decodes the stored recipe.
pub(super) fn decode(record: &GameRecord) -> Result<GameRecipe, Unloadable> {
    GameRecipe::from_stored(record.recipe.clone()).map_err(|error| {
        let detail = format!("the recipe does not decode: {error}");
        Unloadable::new(detail, Cause::Setup)
    })
}

/// Rebuilds the setup (which refuses a deck that changed since the game was created) and checks the
/// seat rows against it.
fn unpack(
    record: &GameRecord,
    recipe: &GameRecipe,
    catalog: &Catalog,
) -> Result<Unpacked, Unloadable> {
    // A lobby's teams may be a draft that only the start checks whole, so they are built without and set back after.
    let draft = if record.status == RecordStatus::Lobby {
        recipe.house_rules.teams.clone()
    } else {
        None
    };
    let built = if draft.is_some() {
        let mut whole = recipe.clone();
        whole.house_rules.teams = None;
        whole.build_with(catalog)
    } else {
        recipe.build_with(catalog)
    };
    let mut setup = built.map_err(|error| match error {
        // The detail leads with what happened to the game, and the log names the seat.
        RecipeError::DeckChanged { seat, .. } => Unloadable {
            detail: error.to_string(),
            cause: Cause::DeckChanged {
                player: player_of(record, seat),
            },
            seat: Some(seat),
        },
        RecipeError::UnknownDeck { .. }
        | RecipeError::UnknownCards { .. }
        | RecipeError::ConjuredChanged { .. } => {
            Unloadable::new(format!("the recipe does not build: {error}"), Cause::Cards)
        }
        _ => Unloadable::new(format!("the recipe does not build: {error}"), Cause::Setup),
    })?;
    if draft.is_some() {
        setup.house_rules.teams = draft;
    }
    let seats = setup.players.len();
    let numbered = record
        .seats
        .iter()
        .enumerate()
        .all(|(index, seat)| seat.seat == index);
    if record.seats.len() != seats || !numbered {
        let found: Vec<usize> = record.seats.iter().map(|seat| seat.seat).collect();
        return Err(Unloadable::new(
            format!("the recipe has {seats} seats but the records hold seats {found:?}"),
            Cause::Seats,
        ));
    }
    // A lobby's seats come back on the decks the recipe names, so Ready starts the game the recipe describes.
    let decks = SeatDecks::of_recipe(recipe, catalog, &setup.conjurable).map_err(|error| {
        Unloadable::new(
            format!("the decks of its lobby do not build: {error}"),
            Cause::Setup,
        )
    })?;
    Ok(Unpacked {
        checked: recipe.is_fingerprinted(),
        decks,
        bots: (recipe.bots.clone(), recipe.seed),
        format: recipe.format,
        seats: slots_of(record),
        setup,
    })
}

/// Who plays `seat`, as the players know them: the seat's name, else its place at the table.
fn player_of(record: &GameRecord, seat: usize) -> String {
    match record.seats.iter().find(|row| row.seat == seat) {
        Some(row) if !row.name.is_empty() => row.name.clone(),
        _ => format!("seat {}", seat + 1),
    }
}

/// Logs why a game cannot come back, with the seat when the reason is about one, and marks it
/// failed so the next boot skips it. The record keeps the detail for the operator and the cause in
/// words for the players.
async fn give_up(records: &GameRecords, id: GameId, unloadable: Unloadable) -> Outcome {
    let Unloadable {
        detail,
        cause,
        seat,
    } = unloadable;
    tracing::error!(game = %id, seat, reason = %detail, "game cannot be resumed; marked failed");
    note(records.mark_failed(id, &detail, &cause.reason()).await, id);
    Outcome::Failed
}

/// Logs a record update that failed; boot goes on, because the next one repeats the repair.
fn note(result: Result<(), RecordError>, id: GameId) {
    if let Err(error) = result {
        tracing::warn!(game = %id, %error, "could not update a game record while resuming");
    }
}

/// The Delves run a recipe's game is a boss fight of.
fn delve_of(recipe: &GameRecipe) -> Option<String> {
    recipe.campaign.as_ref().and_then(|plan| plan.run.clone())
}
