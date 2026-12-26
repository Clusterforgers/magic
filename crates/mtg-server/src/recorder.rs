//! What a persistent game's actor writes to its records as the game moves on.
//!
//! The records never decide anything: a failed write is logged and the game goes on, because the
//! event log is the truth and boot repairs a status that lags behind it.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_core::ids::PlayerId;
use mtg_db::{DraftKey, MAX_NOTE_CHARS, ReadRepo, Verdict};
use mtg_engine::GameSetup;
use mtg_engine::state::GameResult;
use mtg_import::ids::OracleId;

use crate::films::{Films, Shown};
use crate::game_id::GameId;
use crate::images::Warmer;
use crate::recipe::CardArt;
use crate::recipe::GameRecipe;
use crate::records::{GameRecords, RecordError};

/// The actor's hook into the `games` and `seats` tables.
#[derive(Debug, Clone)]
pub(crate) struct Recorder {
    records: GameRecords,
    game: GameId,
    /// Seats already noted as joined, so each is written once.
    joined: Vec<bool>,
    /// Whether the records showed the table as playing with manual cards when the recorder was made.
    manual_play: bool,
    /// Fetches the pictures of the cards a game starts with; none without a picture cache.
    warmer: Option<Warmer>,
    /// The cards of the decks the game was made with, for a game whose seats do not choose.
    art: Arc<[CardArt]>,
    /// Where the server's own verdicts go; none without a card database.
    verdicts: Option<ReadRepo>,
    /// The draft each card that runs on a read plays on in this game, by oracle id.
    reads: Arc<BTreeMap<String, String>>,
    /// Told the game's id once its end is written.
    ended: Option<tokio::sync::broadcast::Sender<GameId>>,
    /// Makes the film of the game once it has ended; none without a database.
    films: Option<Arc<Films>>,
}

impl Recorder {
    /// A recorder for `game`; `joined` says which seats the records already show as joined and
    /// `manual_play` whether they show the table as playing with manual cards.
    pub(crate) fn new(
        records: GameRecords,
        game: GameId,
        joined: Vec<bool>,
        manual_play: bool,
    ) -> Recorder {
        Recorder {
            records,
            game,
            joined,
            manual_play,
            warmer: None,
            art: Arc::default(),
            verdicts: None,
            reads: Arc::default(),
            ended: None,
            films: None,
        }
    }

    /// The same recorder that tells `ended` the game's id once its end is written.
    #[must_use]
    pub(crate) fn with_ended(mut self, ended: tokio::sync::broadcast::Sender<GameId>) -> Recorder {
        self.ended = Some(ended);
        self
    }

    /// The same recorder that has the game filmed by `films` once it has ended.
    #[must_use]
    pub(crate) fn with_films(mut self, films: Option<Arc<Films>>) -> Recorder {
        self.films = films;
        self
    }

    /// The same recorder that starts the fetching of a game's pictures with `warmer` when the game
    /// starts; `art` are the cards of the decks it was made with.
    #[must_use]
    pub(crate) fn with_warmer(mut self, warmer: Option<Warmer>, art: Vec<CardArt>) -> Recorder {
        self.warmer = warmer;
        self.art = art.into();
        self
    }

    /// The same recorder that writes the server's `wrong` verdict on the draft a card plays on (`reads`, by oracle id)
    /// when one of its abilities is left to the table.
    #[must_use]
    pub(crate) fn with_reads(
        mut self,
        verdicts: Option<ReadRepo>,
        reads: BTreeMap<String, String>,
    ) -> Recorder {
        self.verdicts = verdicts;
        self.reads = Arc::new(reads);
        self
    }

    /// Replaces the pinned drafts, for a game whose seats chose other decks than it was made with.
    pub(crate) fn set_reads(&mut self, reads: BTreeMap<String, String>) {
        self.reads = Arc::new(reads);
    }

    /// Starts fetching the pictures of the cards in the background: those of the decks the seats
    /// `chose`, else those of the decks the game was made with.
    pub(crate) fn warm_images(&self, chosen: Option<Vec<CardArt>>) {
        if let Some(warmer) = &self.warmer {
            warmer.warm(chosen.unwrap_or_else(|| self.art.to_vec()));
        }
    }

    /// Whether the records showed the table as playing with manual cards when the recorder was made.
    pub(crate) fn manual_play(&self) -> bool {
        self.manual_play
    }

    /// Records the server's own `wrong` verdict on the draft `oracle_id` plays on in this game, with the words of the
    /// ability the game could not run as the note, so the card is played by hand from the next game. A card that
    /// is pinned to no draft, or a failed write, is only logged.
    pub(crate) async fn left_to_table(&self, oracle_id: &str, text: &str) {
        let (Some(repo), Some(hash)) = (&self.verdicts, self.reads.get(oracle_id)) else {
            return;
        };
        let note: String = text.trim().chars().take(MAX_NOTE_CHARS).collect();
        let note = if note.is_empty() {
            "an ability could not be run in a game"
        } else {
            note.as_str()
        };
        let draft = DraftKey {
            oracle_id: OracleId(oracle_id.to_owned()),
            read_hash: hash.clone(),
        };
        if let Err(error) = repo.append(None, &draft, Verdict::Wrong, Some(note)).await {
            tracing::warn!(game = %self.game, %error, "could not record a read that failed");
        }
    }

    /// Notes the first connection to `seat`.
    pub(crate) async fn joined(&mut self, seat: PlayerId) {
        let Some(flag) = self.joined.get_mut(seat.index()) else {
            return;
        };
        if std::mem::replace(flag, true) {
            return;
        }
        if let Err(error) = self.records.mark_joined(self.game, seat).await {
            // Try again at the seat's next join.
            *flag = false;
            tracing::warn!(game = %self.game, %error, "could not record a seat joining");
        }
    }

    /// Keeps an emoji somebody showed the table, behind the table's back.
    pub(crate) fn reacted(&self, shown: Shown) {
        let (Some(films), game) = (self.films.clone(), self.game) else {
            return;
        };
        tokio::spawn(async move {
            if let Err(error) = films.store().react(game, &shown).await {
                tracing::warn!(%game, %error, "could not keep a reaction to the table");
            }
        });
    }

    /// Notes whether `seat` keeps its hand from spectators, which a restart must not forget.
    pub(crate) async fn hides_hand(&self, seat: PlayerId, on: bool) {
        if let Err(error) = self.records.set_hides_hand(self.game, seat, on).await {
            tracing::warn!(game = %self.game, %error, "could not record whether a seat hides its hand");
        }
    }

    /// Forgets that `seat` ever joined, for a seat given up in the lobby that somebody else may take.
    pub(crate) fn forget(&mut self, seat: PlayerId) {
        if let Some(flag) = self.joined.get_mut(seat.index()) {
            *flag = false;
        }
    }

    /// Stores what the game starts with: the recipe when the seats chose other decks than it names,
    /// and whether the table plays with manual cards. Unlike the notes below, the game must not
    /// start without it: a stored log replays under the recipe and a resumed game keeps the flag, so
    /// the caller refuses the start when this fails.
    pub(crate) async fn start_with(
        &self,
        recipe: Option<&GameRecipe>,
        manual_play: bool,
    ) -> Result<(), RecordError> {
        self.records.set_start(self.game, recipe, manual_play).await
    }

    /// Stores the recipe of the lobby as its seats chose it. The lobby already plays with it: a failed write is logged
    /// and only a restart before the start loses it.
    pub(crate) async fn lobby_recipe(&self, recipe: &GameRecipe) {
        if let Err(error) = self.records.set_lobby_recipe(self.game, recipe).await {
            tracing::warn!(game = %self.game, %error, "could not store a lobby's decks");
        }
    }

    /// Notes that the lobby is over.
    pub(crate) async fn started(&self) {
        if let Err(error) = self.records.mark_running(self.game).await {
            tracing::warn!(game = %self.game, %error, "could not record the game starting");
        }
    }

    /// Notes how the game played under `setup` ended.
    pub(crate) async fn finished(&self, result: GameResult, setup: &GameSetup) {
        if let Err(error) = self.records.mark_finished(self.game, result).await {
            tracing::warn!(game = %self.game, %error, "could not record the game ending");
        }
        if let Some(ended) = &self.ended {
            // Nobody listening is no error.
            let _ = ended.send(self.game);
        }
        if let Some(films) = &self.films {
            films.ended(self.game, setup.clone());
        }
    }
}
