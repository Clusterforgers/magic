//! The live games: creation with per-seat tokens, the cap on concurrent games, and the janitor.
//!
//! A registry made with [`Registry::with_database`] also records every game it creates (recipe,
//! seats, status) and brings the unfinished ones back with [`Registry::resume`]; one made with
//! [`Registry::new`] keeps everything in memory.
//!
//! A seat can belong to an account. The token still opens the seat; the account is a second way
//! in ([`Registry::authenticate_user`]) and puts the game on the account's list
//! ([`Registry::games_of`]). A seat is bound once, to the first account that claims it
//! ([`Registry::bind_seat`]), and an account holds one seat per game.
//!
//! A game is also made [`Visibility::Public`] or [`Visibility::Invite`], and each of its seats is
//! held from the start (its token is in the create response) or open ([`SeatState`]).

mod admin;
mod again;
mod cause;
mod claims;
mod departure;
mod fill;
mod invites;
mod listing;
mod play_on;
mod practice;
mod replays;
mod resume;
mod stats;
mod watching;

use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::GameSetup;
use mtg_engine::state::GameResult;
use sqlx::PgPool;
use thiserror::Error;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::actor::{GameConfig, StartError, spawn_named};
use crate::cards::Reads;
use crate::cards::{CardSource, CatalogError};
use crate::choice_times::ChoiceCounts;
use crate::config::{Retention, ServerConfig};
use crate::demo::DemoDeck;
use crate::films::Films;
use crate::game_id::GameId;
use crate::game_pool::{GamePool, PoolHealth};
use crate::handle::{GameHandle, GameStatus};
use crate::images::Warmer;
use crate::join_code::JoinCode;
use crate::pace::Pace;
use crate::recipe::{Catalog, FormatKind, GameRecipe, RecipeError, merged_reads};
use crate::recorder::Recorder;
use crate::records::{
    Binding, GameRecords, NewGame, NewSeat, Origin, RecordError, RecordStatus, SeatState, UserGame,
    Visibility,
};
use crate::seat_deck::SeatDecks;
use crate::seats::Watcher;
use crate::secret::{RandomError, SeatToken, TokenDigest, looks_like_token, random_seed};
use crate::store::MemoryStore;
use crate::throttle::{Blocked, Throttle};
use crate::user_id::UserId;

/// Most games `Registry::games_of` returns: the newest ones.
pub const MAX_LISTED_GAMES: usize = 100;

pub use admin::AdminEnd;
use again::Carried;
pub use again::{AgainError, Holder, NextTable};

pub use claims::{ClaimError, Entrance, HOST, SeatClaim, Seated, TableError};
pub use departure::Departure;
pub use invites::{InviteLink, Invites};
pub use listing::{ListedGame, MAX_LISTED_LOBBIES};
use play_on::Opening;
pub use play_on::{PlayOn, PlayOnError, PlayOnOffer, PlayOnSeat};
use practice::Practice;
pub use replays::{ReplayBody, ReplayRefusal, ReplayView};
pub use resume::ResumeReport;

pub(crate) use cause::Cause;

pub use crate::seat_deck::ChosenDeck;

/// Why a game could not be created.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CreateError {
    /// The server already runs its maximum number of games.
    #[error("the server is running its maximum number of games")]
    Full,
    /// The operating system could not supply random bytes.
    #[error(transparent)]
    Random(#[from] RandomError),
    /// The actor refused the setup.
    #[error(transparent)]
    Start(#[from] StartError),
    /// The requested decks and seats do not make a playable game.
    #[error(transparent)]
    Recipe(#[from] RecipeError),
    /// The game could not be recorded, so it was not started.
    #[error(transparent)]
    Record(#[from] RecordError),
    /// The cards of a deck of oracle ids could not be had.
    #[error(transparent)]
    Cards(#[from] CatalogError),
}

/// One seat of a game to create.
#[derive(Debug, Clone)]
pub struct SeatRequest {
    /// Display name, already validated by the caller.
    pub name: String,
    /// The deck the seat plays.
    pub deck: &'static DemoDeck,
}

/// What a new game is made with besides its seats.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameOptions {
    /// Who may find and join the game; invite-only unless said otherwise.
    pub visibility: Visibility,
    /// How many seats, counted from seat 0, are held from the start: each gets its token in the
    /// create response and the names of the request. The rest are open for a join to claim, their
    /// requested names are ignored, and the decks are the ones requested. `None` holds them all,
    /// as [`Registry::create`] does. The creator plays seat 0, so at least that one is held.
    pub held: Option<usize>,
    /// What the creator sets in place of the format's values; a game made with [`Registry::create_decked`]
    /// plays under them, one made from a recipe under the recipe's.
    pub house_rules: HouseRules,
    /// The format of a game made with [`Registry::create_decked`]; a game made from a recipe plays
    /// the recipe's.
    pub format: FormatKind,
    /// The pace this game plays at in place of the server's; `None` for the server's.
    pub pace: Option<Pace>,
    /// The held seats a server-side bot plays ([`crate::bots`]); never seat 0, which the creator plays.
    pub bots: Vec<crate::bots::BotSeat>,
    /// The account each held seat is bound to, by seat, for a game the server makes for its players
    /// (a tournament match); empty binds only the creator to seat 0.
    pub accounts: Vec<Option<UserId>>,
    /// The Delves fight a game made with [`Registry::create_decked`] is: laid over its decks and kept in its recipe.
    pub campaign: Option<mtg_campaign::FightPlan>,
}

/// A new game and the secret credential of each seat that is held.
#[derive(Debug)]
pub struct Created {
    /// The game.
    pub id: GameId,
    /// Every held seat with its token, in seat order; open seats have none. Beside this answer only
    /// [`Registry::invites`] gives any of them out, to the host.
    pub seats: Vec<(PlayerId, SeatToken)>,
    /// The code that lets anybody who has it into the game's open seats, the host's to hand out.
    pub code: JoinCode,
}

/// A seat as everybody may see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatSummary {
    /// The seat.
    pub seat: PlayerId,
    /// Its display name; empty while the seat is open.
    pub name: String,
    /// How the seat is held: its token was made with the game, a join claimed it, or a join may.
    pub state: SeatState,
}

/// What anybody may learn about a game: no tokens, no cards, no seed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicGame {
    /// The format the game is played under.
    pub format: FormatKind,
    /// Who may find and join the game.
    pub visibility: Visibility,
    /// Whether every seat is ready and the game began.
    pub started: bool,
    /// The seats and their names.
    pub seats: Vec<SeatSummary>,
    /// Seats with a live connection.
    pub connected: Vec<PlayerId>,
    /// Seats that pressed Ready and did not take it back; every seat once the game began.
    pub ready: Vec<PlayerId>,
    /// How the game ended, once it did.
    pub result: Option<GameResult>,
    /// Whether the table plays with manual cards (the roster says so in the lobby, the start does once the game runs).
    pub manual_play: bool,
    /// What the creator set in place of the format's values.
    pub house_rules: HouseRules,
    /// The Delves run the game is a boss fight of.
    pub delve: Option<String>,
    /// The replay it was played on from.
    pub origin: Option<Origin>,
}

/// Why a game left the registry, as the sockets of its seats learn it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// The janitor dropped the game, or its actor ended.
    Dropped,
    /// The host closed the game while it was in its lobby.
    ClosedByHost,
    /// An admin ended the game, in its lobby or running.
    EndedByAdmin,
}

/// What a valid token opens: one seat of one game.
#[derive(Debug, Clone)]
pub struct SeatAccess {
    /// The game.
    pub game: GameId,
    /// Its actor.
    pub handle: GameHandle,
    /// The only seat the token grants.
    pub seat: PlayerId,
    /// Reports an error, or a change, once the registry drops the game; the value says why.
    pub removed: watch::Receiver<Removal>,
    /// Who watches, for a spectator's socket: the seat is then the spectator viewer, which holds no seat.
    pub watcher: Option<Watcher>,
}

/// What the registry knows about one seat.
#[derive(Debug, Clone)]
struct SeatSlot {
    state: SeatState,
    /// What the lobby calls the seat; empty while it is open.
    name: String,
    /// The token's digest; none while the seat is open.
    digest: Option<TokenDigest>,
    /// The account the seat is bound to; guests' seats have none.
    user: Option<UserId>,
}

impl SeatSlot {
    /// A seat whose token was made with the game.
    fn issued(name: String, digest: TokenDigest, user: Option<UserId>) -> SeatSlot {
        SeatSlot {
            state: SeatState::Issued,
            name,
            digest: Some(digest),
            user,
        }
    }

    /// A seat nobody holds.
    fn open() -> SeatSlot {
        SeatSlot {
            state: SeatState::Open,
            name: String::new(),
            digest: None,
            user: None,
        }
    }
}

impl Seating {
    /// A table of guests called `names`.
    fn guests(names: Vec<String>) -> Seating {
        Seating {
            names,
            host: None,
            carried: None,
            opening: None,
        }
    }
}

/// The invites of a new game: its code and the link of each seat with a token, but the host's and the bots' ones.
fn invites_of(code: &JoinCode, tokens: &[SeatToken], bots: &[crate::bots::BotSeat]) -> Invites {
    let handed_out = |seat: PlayerId| seat != HOST && !bots.iter().any(|bot| bot.seat == seat);
    Invites {
        code: code.clone(),
        links: tokens
            .iter()
            .enumerate()
            .map(|(seat, token)| (PlayerId::from_index(seat), token.clone()))
            .filter(|(seat, _)| handed_out(*seat))
            .collect(),
    }
}

/// The slots of a new game with `seats` seats: a seat with a token is issued under its name (a
/// missing or blank name becomes "Seat N", since an empty name marks an open seat) and bound to its
/// entry of `users`; the others are open.
fn seat_slots(
    mut names: Vec<String>,
    tokens: &[SeatToken],
    seats: usize,
    users: &[Option<UserId>],
) -> Vec<SeatSlot> {
    names.truncate(seats);
    while names.len() < seats {
        names.push(format!("Seat {}", names.len() + 1));
    }
    names
        .into_iter()
        .enumerate()
        .map(|(seat, name)| match tokens.get(seat) {
            Some(token) => {
                let name = if name.trim().is_empty() {
                    format!("Seat {}", seat + 1)
                } else {
                    name
                };
                SeatSlot::issued(name, token.digest(), users.get(seat).copied().flatten())
            }
            None => SeatSlot::open(),
        })
        .collect()
}

/// What an entry starts from.
struct Parts {
    visibility: Visibility,
    format: FormatKind,
    house_rules: HouseRules,
    code: Option<TokenDigest>,
    invites: Option<Invites>,
    /// Whether the game is in the database, so changes to its seats are written there too.
    recorded: bool,
    seats: Vec<SeatSlot>,
    /// The seats bots play.
    bots: Vec<PlayerId>,
    /// The Delves run the game is a boss fight of.
    delve: Option<String>,
    /// The games whose table it goes on from (`again.rs`).
    follows: Vec<GameId>,
    /// The replay it was played on from (`play_on.rs`).
    origin: Option<Origin>,
    /// The account that sat at each seat in that game, whose seat is kept for it while others are free.
    sat: Vec<Option<UserId>>,
}

/// Who sits at a new table.
struct Seating {
    /// The names of the seats; a missing one becomes "Seat N".
    names: Vec<String>,
    /// The account that owns seat 0.
    host: Option<UserId>,
    /// The seats of the table it goes on from, in place of new ones: no token is made for them.
    carried: Option<Carried>,
    /// What it goes on from in place of a new deal.
    opening: Option<Opening>,
}

struct Entry {
    handle: GameHandle,
    visibility: Visibility,
    format: FormatKind,
    /// What the creator set in place of the format's values.
    house_rules: HouseRules,
    /// The digest of the join code; none for a game stored before codes existed.
    code: Option<TokenDigest>,
    /// The code and seat links in clear, for the host while the game is in its lobby.
    invites: Option<Invites>,
    recorded: bool,
    /// Every seat in seat order.
    seats: Vec<SeatSlot>,
    /// Held while the seats of the game change hands, which spans the database and the actor, so
    /// two changes to one table never interleave.
    turn: Arc<tokio::sync::Mutex<()>>,
    created: Instant,
    /// When a sweep first saw the game finished.
    finished: Option<Instant>,
    /// Last time a sweep saw a person at a seat; a bot holding its seat does not count.
    last_connected: Instant,
    /// Events in the log when a sweep last looked; none before the first sweep.
    events_seen: Option<u64>,
    /// Last time a sweep found the log longer than before: an answer was taken.
    last_action: Instant,
    /// The seats bots play.
    bots: Vec<PlayerId>,
    /// What keeps those bots playing.
    bot_lives: Vec<crate::bots::BotLife>,
    /// Dropped with the entry, which tells every socket of the game to close; a game closed by its
    /// host says so first.
    alive: watch::Sender<Removal>,
    /// A Learn course game (`practice.rs`): never in the game browser, one per learner, ended soon after its learner
    /// left.
    practice: Option<Practice>,
    /// The Delves run the game is a boss fight of.
    delve: Option<String>,
    /// The games whose table it goes on from (`again.rs`).
    follows: Vec<GameId>,
    /// The replay it was played on from (`play_on.rs`).
    origin: Option<Origin>,
    /// The account that sat at each seat in that game.
    sat: Vec<Option<UserId>>,
    /// The accounts that took a seat of the game or opened the link of one, whether or not they still hold it; none while
    /// the records could not say.
    holders: Option<BTreeSet<UserId>>,
    /// The accounts that watched the game, or one whose table it goes on from: they may hear of the next one.
    watched: BTreeSet<UserId>,
}

impl Entry {
    /// An entry for a game created at `created` that nobody has connected to yet.
    fn new(handle: GameHandle, parts: Parts, created: Instant) -> Entry {
        let (alive, _) = watch::channel(Removal::Dropped);
        Entry {
            handle,
            visibility: parts.visibility,
            format: parts.format,
            house_rules: parts.house_rules,
            delve: parts.delve,
            follows: parts.follows,
            origin: parts.origin,
            sat: parts.sat,
            holders: Some(BTreeSet::new()),
            watched: BTreeSet::new(),
            code: parts.code,
            invites: parts.invites,
            recorded: parts.recorded,
            seats: parts.seats,
            turn: Arc::new(tokio::sync::Mutex::new(())),
            created,
            finished: None,
            last_connected: Instant::now(),
            events_seen: None,
            last_action: Instant::now(),
            bots: parts.bots,
            bot_lives: Vec::new(),
            alive,
            practice: None,
        }
    }

    /// The seat whose holder runs the table: who opened the game.
    fn host(&self) -> PlayerId {
        self.origin.map_or(HOST, |origin| origin.host)
    }

    /// Whether a seat of `connected` is held by a person: bots join their seats too and never leave.
    fn person_at(&self, connected: &[PlayerId]) -> bool {
        connected.iter().any(|seat| !self.bots.contains(seat))
    }

    /// Updates the entry from a fresh status; false once the game is due for removal.
    fn keep(&mut self, status: &GameStatus, now: Instant, rules: &Retention) -> bool {
        let age = |since: Instant| now.saturating_duration_since(since);
        if status.result.is_some() {
            let since = *self.finished.get_or_insert(now);
            return age(since) < rules.finished_after;
        }
        if !status.started {
            return age(self.created) < rules.lobby_after;
        }
        if self.person_at(&status.connected) {
            self.last_connected = now;
        }
        // Bots answer on their own, so their moves never count as a person using the table: a game with bot and person
        // seats ends once no person has been connected for a while, a practice game after a short grace.
        let alone = if self.practice.is_some() {
            rules.practice_alone_after
        } else {
            rules.bots_alone_after
        };
        if !self.bots.is_empty()
            && self.bots.len() < self.seats.len()
            && age(self.last_connected) >= alone
        {
            return false;
        }
        if self
            .events_seen
            .replace(status.events)
            .is_some_and(|before| before != status.events)
        {
            self.last_action = now;
        }
        age(self.last_connected.max(self.last_action)) < rules.abandoned_after
    }
}

struct Shared {
    games: Mutex<HashMap<GameId, Entry>>,
    /// Held while a game is created, so the cap holds even when recording takes a while.
    creating: tokio::sync::Mutex<()>,
    /// Held while a table is opened again, so two players who press at once meet at one table.
    again: tokio::sync::Mutex<()>,
    max_games: usize,
    fixed_seed: Option<u64>,
    game: GameConfig,
    /// The threads the games compute on.
    pool: GamePool,
    retention: Retention,
    /// Where games are recorded; `None` keeps everything in memory.
    records: Option<GameRecords>,
    /// Where the cards of a deck of oracle ids come from; present with a database.
    cards: Option<CardSource>,
    /// Join code lookups that missed, per client address.
    throttle: Throttle,
    /// How bot seats answer: their delay and the server's thinking slots.
    bots: crate::bots::BotPace,
    /// The id of each recorded game once its end is written, for whoever settles what hangs on it.
    ended: tokio::sync::broadcast::Sender<GameId>,
    /// The films of the ended games; present with a database.
    films: Option<Arc<Films>>,
    /// How far today's code plays the finished games somebody asked to play on.
    checks: play_on::Checks,
    /// How long people take over their choices in the recorded games.
    choices: ChoiceCounts,
    /// The release the choices are counted for.
    release: String,
}

/// Ended games a listener may fall behind by before it misses some.
const ENDED: usize = 64;

/// The games of one server, by id. Cheap to clone.
#[derive(Clone)]
pub struct Registry {
    shared: Arc<Shared>,
}

impl Registry {
    /// An empty registry following `config`; games live in memory and end with the process.
    pub fn new(config: &ServerConfig) -> Registry {
        Registry::build(config, None, None, None)
    }

    /// An empty registry that records its games in `pool` (already migrated). Call
    /// [`Registry::resume`] to bring back the games an earlier process left unfinished. Decks of
    /// oracle ids are built from the `cards` table of the same database.
    pub fn with_database(config: &ServerConfig, pool: PgPool) -> Registry {
        let cards = CardSource::new(pool.clone());
        Registry::with_card_source(config, pool, cards)
    }

    /// Like [`Registry::with_database`], with the cards of decks of oracle ids coming from `cards`
    /// (other rules or capabilities than the ones of this build, for tests).
    pub fn with_card_source(config: &ServerConfig, pool: PgPool, cards: CardSource) -> Registry {
        let films = Films::new(pool.clone());
        Registry::build(
            config,
            Some(GameRecords::new(pool)),
            Some(cards),
            Some(Arc::new(films)),
        )
    }

    fn build(
        config: &ServerConfig,
        records: Option<GameRecords>,
        cards: Option<CardSource>,
        films: Option<Arc<Films>>,
    ) -> Registry {
        Registry {
            shared: Arc::new(Shared {
                games: Mutex::new(HashMap::new()),
                creating: tokio::sync::Mutex::new(()),
                again: tokio::sync::Mutex::new(()),
                max_games: config.max_games,
                fixed_seed: config.fixed_seed,
                game: config.game,
                pool: GamePool::new(config.work.clone()),
                retention: config.retention,
                records,
                cards,
                throttle: Throttle::new(config.auth.limits),
                bots: crate::bots::BotPace {
                    delay: config.bot_delay,
                    thinkers: crate::bots::Thinkers::new(config.bot_thinkers),
                },
                ended: tokio::sync::broadcast::channel(ENDED).0,
                films,
                checks: play_on::Checks::default(),
                choices: ChoiceCounts::default(),
                release: config.release.clone(),
            }),
        }
    }

    /// Hears of each recorded game whose end is written from now on (a Delves fight settles its run by it).
    pub(crate) fn ended_games(&self) -> tokio::sync::broadcast::Receiver<GameId> {
        self.shared.ended.subscribe()
    }

    /// What starts the fetching of a game's pictures; none without a card database.
    pub(crate) fn warmer(&self) -> Option<Warmer> {
        self.shared.cards.as_ref().and_then(CardSource::warmer)
    }

    fn games(&self) -> MutexGuard<'_, HashMap<GameId, Entry>> {
        // Nothing here can leave the map half-updated, so a poisoned lock is still sound.
        self.shared
            .games
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// What the threads the games compute on do right now.
    pub fn pool_health(&self) -> PoolHealth {
        self.shared.pool.health()
    }

    /// Number of games alive.
    pub fn len(&self) -> usize {
        self.games().len()
    }

    /// Whether no game is alive.
    pub fn is_empty(&self) -> bool {
        self.games().is_empty()
    }

    /// Creates a Normal game with one seat per request; the seed is server-chosen.
    ///
    /// With a database the game is recorded (recipe, seats, token digests) before it exists, so a
    /// failed write creates nothing. Needs a tokio runtime.
    pub async fn create(&self, seats: &[SeatRequest]) -> Result<Created, CreateError> {
        self.create_for(seats, None).await
    }

    /// Like [`Registry::create`] for a signed-in creator, who owns seat 0 from the start. A
    /// registry without a database has no accounts, so `host` is ignored there.
    pub async fn create_for(
        &self,
        seats: &[SeatRequest],
        host: Option<UserId>,
    ) -> Result<Created, CreateError> {
        self.create_with(seats, GameOptions::default(), host).await
    }

    /// Like [`Registry::create_for`] with the game's visibility and open seats from `options`.
    pub async fn create_with(
        &self,
        seats: &[SeatRequest],
        options: GameOptions,
        host: Option<UserId>,
    ) -> Result<Created, CreateError> {
        let names = seats.iter().map(|s| s.name.clone()).collect();
        let decks = seats
            .iter()
            .map(|seat| ChosenDeck::demo(seat.deck).map(Some))
            .collect::<Result<Vec<_>, _>>()
            .map_err(RecipeError::from)?;
        self.create_decked(names, decks, options, host).await
    }

    /// Creates a game of `options.format` whose seats start with `decks`, one entry per seat: the deck a seat
    /// plays until its holder chooses another, which is also the deck it returns to when a player
    /// gives it back. A seat with `None` has no deck and cannot press Ready until it chooses one;
    /// the recipe holds [`ChosenDeck::stand_in`] for it meanwhile.
    ///
    /// The recipe names the decks as given, with the fingerprint of their cards, and the seed is
    /// server-chosen. A game made this way tells the table each seat's deck and holds back a `Ready`
    /// without one.
    pub async fn create_decked(
        &self,
        names: Vec<String>,
        decks: Vec<Option<ChosenDeck>>,
        options: GameOptions,
        host: Option<UserId>,
    ) -> Result<Created, CreateError> {
        let seating = Seating {
            names,
            host,
            carried: None,
            opening: None,
        };
        self.create_seated(seating, decks, options).await
    }

    /// [`Registry::create_decked`] for whoever `seating` puts at the table.
    async fn create_seated(
        &self,
        seating: Seating,
        decks: Vec<Option<ChosenDeck>>,
        options: GameOptions,
    ) -> Result<Created, CreateError> {
        let seed = match self.shared.fixed_seed {
            Some(seed) => seed,
            None => random_seed()?,
        };
        let stand_in = ChosenDeck::stand_in(options.format, &options.house_rules)
            .map_err(RecipeError::from)?;
        let mut decks = decks;
        crate::seat_deck::unify_reads(decks.iter_mut().flatten()).map_err(RecipeError::from)?;
        let held: Vec<&ChosenDeck> = decks
            .iter()
            .map(|deck| deck.as_ref().unwrap_or(&stand_in))
            .collect();
        let seeds: Vec<Arc<mtg_cards::CardDefinition>> = held
            .iter()
            .flat_map(|deck| {
                deck.cards()
                    .iter()
                    .chain(deck.commanders())
                    .chain(deck.companion())
            })
            .cloned()
            .collect();
        let (conjured, conjured_reads) = match &self.shared.cards {
            Some(cards) => cards.conjured_for(&seeds).await?,
            None => Default::default(),
        };
        let mut reads = merged_reads(held.iter().map(|deck| deck.reads()));
        for (card, hash) in conjured_reads {
            reads.entry(card).or_insert(hash);
        }
        // The decks as they are now, kept so that a later boot can tell when a deploy changed one.
        let recipe = GameRecipe {
            format: options.format,
            house_rules: options.house_rules.clone(),
            seed,
            decks: held.iter().map(|deck| deck.recorded()).collect(),
            fingerprints: held.iter().map(|deck| *deck.fingerprint()).collect(),
            reads,
            conjured: crate::recipe::fingerprints_of(&conjured).map_err(RecipeError::from)?,
            bots: options.bots.clone(),
            campaign: options.campaign.clone(),
        };
        let libraries = held.iter().map(|deck| deck.cards().to_vec()).collect();
        let commanders = held.iter().map(|deck| deck.commanders().to_vec()).collect();
        let companions = held.iter().map(|deck| deck.companion().cloned()).collect();
        let attractions = held
            .iter()
            .map(|deck| deck.attractions().to_vec())
            .collect();
        let contraptions = held
            .iter()
            .map(|deck| deck.contraptions().to_vec())
            .collect();
        let stickers = held.iter().map(|deck| deck.stickers().to_vec()).collect();
        let satchels = held.iter().map(|deck| deck.satchel().to_vec()).collect();
        let mut setup = GameSetup::new(options.format.rules(), seed, libraries)
            .with_commanders(commanders)
            .with_companions(companions)
            .with_attractions(attractions)
            .with_contraptions(contraptions)
            .with_stickers(stickers)
            .with_satchels(satchels)
            .with_house_rules(options.house_rules.clone())
            .with_conjurable(conjured);
        // Legality only warns (`docs/deck-check.md`), so the engine does not judge the decks.
        setup.validate_decks = false;
        if let Some(plan) = &options.campaign {
            setup = crate::delves::fight_setup(plan, setup).map_err(RecipeError::from)?;
        }
        // Refused like a recipe that does not build: too few seats, a command zone in a Normal game.
        setup.validate().map_err(RecipeError::from)?;
        let (bots, seed) = (options.bots.clone(), recipe.seed);
        let (created, handle) = self
            .admit(setup, seating, Some(recipe), options, Some(decks))
            .await?;
        self.spawn_bots(created.id, &handle, &bots, seed);
        Ok(created)
    }

    /// Creates a game from a recipe the caller made, whose decks may name cards by oracle id: their
    /// definitions are assembled from the card database first, the recipe takes the fingerprint of
    /// every deck as assembled now, and the game is recorded with it. The seed is the recipe's own.
    /// A registry without a database cannot have the cards of a deck of oracle ids.
    pub async fn create_from_recipe(
        &self,
        recipe: GameRecipe,
        names: Vec<String>,
        host: Option<UserId>,
    ) -> Result<Created, CreateError> {
        self.create_from_recipe_with(recipe, names, host, GameOptions::default())
            .await
    }

    /// Like [`Registry::create_from_recipe`] with the game's visibility and open seats from `options`.
    pub async fn create_from_recipe_with(
        &self,
        recipe: GameRecipe,
        names: Vec<String>,
        host: Option<UserId>,
        options: GameOptions,
    ) -> Result<Created, CreateError> {
        let ids = recipe.oracle_ids();
        let (catalog, reads) = match &self.shared.cards {
            Some(cards) if !ids.is_empty() => {
                let (catalog, reads) = cards.catalog_pinned(&ids).await?;
                let manual = cards.by_hand(&recipe.by_hand_ids()).await?;
                (catalog.with_by_hand(manual), reads)
            }
            _ => (Catalog::default(), Reads::new()),
        };
        let mut recipe = recipe.with_fingerprints_from(&catalog)?;
        recipe.reads = reads;
        let setup = recipe.build_with(&catalog)?;
        let seating = Seating {
            names,
            host,
            carried: None,
            opening: None,
        };
        self.admit(setup, seating, Some(recipe), options, None)
            .await
            .map(|(created, _)| created)
    }

    /// Registers a game built by the caller (a missing name becomes "Seat N"). Needs a tokio runtime.
    ///
    /// Such a game has no recipe, so it is never recorded and does not survive a restart, even on a
    /// registry with a database. Meant for tests that need a setup no request can describe.
    pub async fn register(
        &self,
        setup: GameSetup,
        names: Vec<String>,
    ) -> Result<Created, CreateError> {
        self.admit(
            setup,
            Seating::guests(names),
            None,
            GameOptions::default(),
            None,
        )
        .await
        .map(|(created, _)| created)
    }

    /// Gives a validated setup its tokens, records it when it has a recipe and starts its actor.
    /// The host of `seating` owns seat 0 when the game is recorded. `decks`, one entry per seat, makes the game
    /// one whose seats choose their decks in the lobby.
    async fn admit(
        &self,
        setup: GameSetup,
        seating: Seating,
        recipe: Option<GameRecipe>,
        options: GameOptions,
        decks: Option<Vec<Option<ChosenDeck>>>,
    ) -> Result<(Created, GameHandle), CreateError> {
        let Seating {
            names,
            host,
            carried,
            opening,
        } = seating;
        let origin = opening.as_ref().map(|opening| opening.origin);
        let (sat, opening) = opening.map(|new| (new.sat, new.events)).unzip();
        let seats = setup.players.len();
        let held = match &carried {
            // They come with their own credentials.
            Some(_) => 0,
            None => options.held.map_or(seats, |held| held.max(1).min(seats)),
        };
        let config = GameConfig {
            pace: options.pace.unwrap_or(self.shared.game.pace),
            ..self.shared.game
        };
        let tokens = (0..held)
            .map(|_| SeatToken::generate())
            .collect::<Result<Vec<_>, _>>()?;
        // Before anything is written, so a setup the actor would refuse leaves no record.
        setup.validate().map_err(StartError::Setup)?;

        let _creating = self.shared.creating.lock().await;
        let (id, code) = self.unused_id_and_code()?;
        // Bound only where it is recorded: a game without a database has no accounts to bind.
        let persistent = self.shared.records.is_some() && recipe.is_some();
        let users: Vec<Option<UserId>> = match &carried {
            Some(carried) => carried.seats.iter().map(|slot| slot.user).collect(),
            None if options.accounts.is_empty() => vec![host],
            None => options.accounts.clone(),
        };
        let users: Vec<Option<UserId>> = users
            .into_iter()
            .map(|user| user.filter(|_| persistent))
            .collect();
        let played = carried.is_some();
        let (slots, follows) = match carried {
            Some(carried) => (carried.seats, carried.follows),
            None => (seat_slots(names, &tokens, seats, &users), Vec::new()),
        };
        let invites = invites_of(&code, &tokens, &options.bots);
        let meta = NewGame {
            visibility: options.visibility,
            code_digest: Some(*code.digest().as_bytes()),
            invites: invites.clone(),
            follows: follows.clone(),
            origin,
        };
        let house_rules = setup.house_rules.clone();
        // The seed is the whole game: with it and the recipe's decks a failing run replays exactly.
        tracing::info!(game = %id, seed = setup.seed, seats, "game created");
        let format = recipe
            .as_ref()
            .map_or(options.format, |recipe| recipe.format);
        let decks = decks.map(|defaults| {
            SeatDecks::new(format, setup.seed, defaults)
                .of_players(played)
                .with_house_rules(house_rules.clone())
                .with_bots(options.bots.clone())
                .with_campaign(recipe.as_ref().and_then(|recipe| recipe.campaign.clone()))
                .with_opening(opening)
        });
        let handle = self
            .start(
                id,
                setup,
                recipe.as_ref().map(|recipe| (recipe, &meta)),
                &slots,
                decks,
                config,
            )
            .await?;
        let parts = Parts {
            visibility: options.visibility,
            format,
            house_rules,
            code: Some(code.digest()),
            invites: Some(invites),
            recorded: persistent,
            seats: slots,
            bots: options.bots.iter().map(|bot| bot.seat).collect(),
            delve: recipe
                .as_ref()
                .and_then(|recipe| recipe.campaign.as_ref())
                .and_then(|plan| plan.run.clone()),
            follows,
            origin,
            sat: sat.unwrap_or_default(),
        };
        self.enter(id, handle.clone(), parts);
        for (seat, user) in users.iter().enumerate() {
            if let Some(user) = user {
                self.sits_down(id, PlayerId::from_index(seat), *user).await;
            }
        }
        let seats = tokens
            .into_iter()
            .enumerate()
            .map(|(seat, token)| (PlayerId::from_index(seat), token))
            .collect();
        Ok((Created { id, seats, code }, handle))
    }

    /// Lists a game that runs, with those who watched the one it follows.
    fn enter(&self, id: GameId, handle: GameHandle, parts: Parts) {
        let mut games = self.games();
        let watched = parts
            .follows
            .iter()
            .filter_map(|before| games.get(before))
            .flat_map(|before| before.watched.iter().copied())
            .collect();
        let mut entry = Entry::new(handle, parts, Instant::now());
        entry.watched = watched;
        games.insert(id, entry);
    }

    /// An id and a join code no live game has, if the cap leaves room for one more game.
    fn unused_id_and_code(&self) -> Result<(GameId, JoinCode), CreateError> {
        let games = self.games();
        if games.len() >= self.shared.max_games {
            return Err(CreateError::Full);
        }
        let id = loop {
            let id = GameId::random();
            if !games.contains_key(&id) {
                break id;
            }
        };
        // No two live games share a code, so a code names one game.
        let code = loop {
            let code = JoinCode::generate()?;
            let digest = code.digest();
            let taken = games
                .values()
                .any(|entry| entry.code.as_ref().is_some_and(|c| c.matches(&digest)));
            if !taken {
                break code;
            }
        };
        Ok((id, code))
    }

    /// Starts the task that writes the choice times until `stop` fires; none without a database.
    pub(crate) fn spawn_choice_writer(
        &self,
        stop: watch::Receiver<bool>,
    ) -> Option<JoinHandle<()>> {
        let cards = self.shared.cards.as_ref()?;
        let repo = cards.database().choice_times();
        let release = self.shared.release.clone();
        Some(self.shared.choices.spawn_writer(repo, release, stop))
    }

    /// Writes the choice times counted since the last write; without a database there are none.
    pub(crate) async fn write_choice_times(&self) {
        if let Some(cards) = &self.shared.cards {
            let repo = cards.database().choice_times();
            self.shared.choices.write(&repo, &self.shared.release).await;
        }
    }

    /// Where the server's own read verdicts go; none without a card database.
    pub(crate) fn read_repo(&self) -> Option<mtg_db::ReadRepo> {
        self.shared
            .cards
            .as_ref()
            .map(|cards| cards.database().reads())
    }

    /// Records the game when it has a recipe and a database, and starts its actor.
    async fn start(
        &self,
        id: GameId,
        setup: GameSetup,
        recipe: Option<(&GameRecipe, &NewGame)>,
        slots: &[SeatSlot],
        decks: Option<SeatDecks>,
        config: GameConfig,
    ) -> Result<GameHandle, CreateError> {
        let names: Vec<String> = slots.iter().map(|slot| slot.name.clone()).collect();
        let (Some(records), Some((recipe, meta))) = (&self.shared.records, recipe) else {
            return Ok(spawn_named(
                id,
                setup,
                MemoryStore::new(),
                config,
                None,
                names,
                decks,
                self.shared.pool.for_game(id),
            )?);
        };
        let rows: Vec<NewSeat> = slots
            .iter()
            .map(|slot| NewSeat {
                name: slot.name.clone(),
                digest: slot.digest.as_ref().map(|digest| *digest.as_bytes()),
                state: slot.state,
                user: slot.user,
            })
            .collect();
        records.insert(id, recipe, meta, &rows).await?;
        let recorder = Recorder::new(records.clone(), id, vec![false; slots.len()], false)
            .with_warmer(self.warmer(), recipe.card_art())
            .with_reads(self.read_repo(), recipe.reads.clone())
            .with_ended(self.shared.ended.clone())
            .with_films(self.shared.films.clone());
        let spawned = spawn_named(
            id,
            setup,
            records.store(),
            config,
            Some(recorder),
            names,
            decks,
            self.shared.pool.for_game(id),
        );
        match spawned {
            Ok(handle) => {
                // What people choose in a game played on from a replay says nothing of a real one.
                if meta.origin.is_none() {
                    handle.time_choices(self.shared.choices.clone()).await;
                }
                Ok(handle)
            }
            Err(error) => {
                // Not reachable after `validate`, but a record must not outlive its game.
                let reason = Cause::Unknown.reason();
                let _ = records.mark_failed(id, &error.to_string(), &reason).await;
                Err(error.into())
            }
        }
    }

    /// The game whose join code `typed` is, or `None`; a code that finds nothing and a text that
    /// cannot be a code are the same answer. Misses are counted per client `address` at time `now`
    /// (`AttemptLimits::code_misses_per_ip` in `code_window`); an address over the limit is turned
    /// away with [`Blocked`], even for a right code, until the window passes. Games are compared
    /// by digest without stopping at the first match.
    pub fn find_by_code(
        &self,
        typed: &str,
        address: IpAddr,
        now: Instant,
    ) -> Result<Option<GameId>, Blocked> {
        let attempt = self.shared.throttle.begin_code(now, address)?;
        let found = JoinCode::parse(typed).and_then(|code| {
            let presented = code.digest();
            let games = self.games();
            let mut found = None;
            for (id, entry) in games.iter() {
                if entry
                    .code
                    .as_ref()
                    .is_some_and(|stored| stored.matches(&presented))
                {
                    found = Some(*id);
                }
            }
            found
        });
        if found.is_some() {
            self.shared.throttle.succeeded(attempt);
        } else if attempt.exhausted() {
            tracing::warn!("a client has used up its join code misses; more are turned away");
        }
        Ok(found)
    }

    /// Hands `seats` of game `id`, which the registry holds, to bots that stop when it lets the game go.
    fn spawn_bots(
        &self,
        id: GameId,
        handle: &GameHandle,
        seats: &[crate::bots::BotSeat],
        seed: u64,
    ) {
        let lives = crate::bots::spawn_bot_seats(handle, seats, seed, &self.shared.bots);
        // A game that left meanwhile drops the lives, and with them the bots.
        if let Some(entry) = self.games().get_mut(&id) {
            entry.bot_lives.extend(lives);
        }
    }

    /// The actor of a game, for tests and admin views.
    pub fn handle(&self, id: GameId) -> Option<GameHandle> {
        self.games().get(&id).map(|entry| entry.handle.clone())
    }

    /// Who may find and join a live game; `None` if there is no such game.
    pub fn visibility(&self, id: GameId) -> Option<Visibility> {
        self.games().get(&id).map(|entry| entry.visibility)
    }

    /// Maps a presented token to its seat; `None` for an unknown game and a wrong token alike.
    pub fn authenticate(&self, id: GameId, token: &str) -> Option<SeatAccess> {
        if !looks_like_token(token) {
            return None;
        }
        let presented = TokenDigest::of(token);
        let games = self.games();
        let entry = games.get(&id)?;
        // Check every seat so the time taken does not say which one matched.
        let mut found = None;
        for (seat, slot) in entry.seats.iter().enumerate() {
            if slot
                .digest
                .as_ref()
                .is_some_and(|digest| digest.matches(&presented))
            {
                found = Some(seat);
            }
        }
        Some(SeatAccess {
            game: id,
            handle: entry.handle.clone(),
            seat: PlayerId::from_index(found?),
            removed: entry.alive.subscribe(),
            watcher: None,
        })
    }

    /// Maps an account to its seat in a live game; `None` for an unknown game and for an account
    /// that holds no seat there alike. The caller has already checked who the account is.
    pub fn authenticate_user(&self, id: GameId, user: UserId) -> Option<SeatAccess> {
        let games = self.games();
        let entry = games.get(&id)?;
        let seat = entry
            .seats
            .iter()
            .position(|slot| slot.user == Some(user))?;
        Some(SeatAccess {
            game: id,
            handle: entry.handle.clone(),
            seat: PlayerId::from_index(seat),
            removed: entry.alive.subscribe(),
            watcher: None,
        })
    }

    /// Binds `seat` of a live game to `user` if the seat is nobody's and the user holds no other
    /// seat of the game; a bound seat never changes hands. The database decides and memory
    /// follows, so racing accounts get one winner.
    pub async fn bind_seat(
        &self,
        game: GameId,
        seat: PlayerId,
        user: UserId,
    ) -> Result<Binding, RecordError> {
        let Some(records) = &self.shared.records else {
            return Ok(Binding::Missing);
        };
        let Some(turn) = self.games().get(&game).map(|entry| Arc::clone(&entry.turn)) else {
            return Ok(Binding::Missing);
        };
        // Seats do not change hands while an account is being bound.
        let _turn = turn.lock().await;
        {
            let games = self.games();
            let Some(entry) = games.get(&game) else {
                return Ok(Binding::Missing);
            };
            match entry.seats.get(seat.index()) {
                // An open seat has no token to bring anybody to it.
                None => return Ok(Binding::Missing),
                Some(slot) if slot.state == SeatState::Open => return Ok(Binding::Missing),
                Some(SeatSlot {
                    user: Some(holder), ..
                }) => {
                    return Ok(if *holder == user {
                        Binding::Already
                    } else {
                        Binding::Taken
                    });
                }
                Some(_) if entry.seats.iter().any(|slot| slot.user == Some(user)) => {
                    return Ok(Binding::Elsewhere);
                }
                Some(_) => {}
            }
        }
        let outcome = records.bind_user(game, seat, user).await?;
        if outcome == Binding::Bound {
            if let Some(entry) = self.games().get_mut(&game)
                && let Some(slot) = entry.seats.get_mut(seat.index())
            {
                slot.user = Some(user);
            }
            self.sits_down(game, seat, user).await;
        }
        Ok(outcome)
    }

    /// The games `user` has a seat in, newest first, at most [`MAX_LISTED_GAMES`]: those in their
    /// lobby, running and finished, whether or not they are still in memory. Empty for a
    /// registry without a database.
    pub async fn games_of(&self, user: UserId) -> Result<Vec<UserGame>, RecordError> {
        match &self.shared.records {
            Some(records) => records.list_for_user(user, MAX_LISTED_GAMES).await,
            None => Ok(Vec::new()),
        }
    }

    /// Takes a game that failed to resume off `user`'s list; the other players keep it. False when
    /// the user holds no seat in such a game or removed it already, and for a registry without a
    /// database, which holds no list.
    pub async fn remove_failed(&self, user: UserId, game: GameId) -> Result<bool, RecordError> {
        match &self.shared.records {
            Some(records) => records.remove_failed(game, user).await,
            None => Ok(false),
        }
    }

    /// The stored status and result of a game; `None` for a game that is not recorded, and for a
    /// registry without a database.
    pub(crate) async fn record_result(
        &self,
        id: GameId,
    ) -> Result<Option<(RecordStatus, Option<GameResult>)>, RecordError> {
        match &self.shared.records {
            Some(records) => Ok(records
                .get(id)
                .await?
                .map(|record| (record.status, record.result))),
            None => Ok(None),
        }
    }

    /// The format and house rules a game judges its decks by; `None` if there is no such game. They
    /// are what the creator chose and the seats see in the table, so the id of the game is all a
    /// visitor needs to ask which decks it takes.
    pub fn deck_rules(&self, id: GameId) -> Option<(FormatKind, HouseRules)> {
        let games = self.games();
        let entry = games.get(&id)?;
        Some((entry.format, entry.house_rules.clone()))
    }

    /// Every live Delves fight with the run it belongs to.
    pub fn delve_games(&self) -> Vec<(GameId, String)> {
        self.games()
            .iter()
            .filter_map(|(id, entry)| entry.delve.clone().map(|run| (*id, run)))
            .collect()
    }

    /// The seat whose holder runs the table of `id`; none for an unknown game.
    pub fn host_of(&self, id: GameId) -> Option<PlayerId> {
        self.games().get(&id).map(Entry::host)
    }

    /// The Delves run `id` is a boss fight of; none for any other game or an unknown one.
    pub fn delve_of(&self, id: GameId) -> Option<String> {
        self.games().get(&id).and_then(|entry| entry.delve.clone())
    }

    /// The public facts of a game; `None` if there is no such game or its actor is gone.
    pub async fn describe(&self, id: GameId) -> Option<PublicGame> {
        let (handle, format, visibility, house_rules, seats, delve, origin) = {
            let games = self.games();
            let entry = games.get(&id)?;
            let seats: Vec<SeatSummary> = entry
                .seats
                .iter()
                .enumerate()
                .map(|(seat, slot)| SeatSummary {
                    seat: PlayerId::from_index(seat),
                    name: slot.name.clone(),
                    state: slot.state,
                })
                .collect();
            (
                entry.handle.clone(),
                entry.format,
                entry.visibility,
                entry.house_rules.clone(),
                seats,
                entry.delve.clone(),
                entry.origin,
            )
        };
        let status = handle.status_within(listing::STATUS_WAIT).await.ok()?;
        Some(PublicGame {
            format,
            visibility,
            started: status.started,
            seats,
            connected: status.connected,
            ready: status.ready,
            result: status.result,
            manual_play: status.manual_play,
            house_rules,
            delve,
            origin,
        })
    }

    /// Drops what has outlived its retention at time `now`; returns how many games went.
    pub async fn sweep(&self, now: Instant) -> usize {
        let handles: Vec<(GameId, GameHandle)> = self
            .games()
            .iter()
            .map(|(id, entry)| (*id, entry.handle.clone()))
            .collect();
        let mut statuses = Vec::with_capacity(handles.len());
        for (id, handle) in handles {
            statuses.push((id, handle.status_within(listing::STATUS_WAIT).await.ok()));
        }
        let mut due = Vec::new();
        {
            let mut games = self.games();
            for (id, status) in statuses {
                let Some(entry) = games.get_mut(&id) else {
                    continue;
                };
                // A game whose actor stopped can never be played again.
                let keep = status
                    .as_ref()
                    .is_some_and(|s| entry.keep(s, now, &self.shared.retention));
                if !keep {
                    due.push((id, status));
                }
            }
        }
        let mut dropped = Vec::new();
        for (id, status) in due {
            if let Some(result) = self.drop_if_due(id, status, now).await {
                dropped.push((id, result));
            }
        }
        if let Some(records) = &self.shared.records {
            // A dropped game must not come back on the next boot. A finished one is noted again in
            // case its own write failed; both updates leave games that already ended alone.
            for (id, result) in &dropped {
                let noted = match result {
                    Some(result) => records.mark_finished(*id, *result).await,
                    None => records.mark_expired(*id).await,
                };
                if let Err(error) = noted {
                    tracing::warn!(game = %id, %error, "could not record a dropped game");
                }
            }
        }
        dropped.len()
    }

    /// Removes a game a sweep found due unless it is not due after all, and returns the result it ended with, if any.
    /// Asking every game took a while, so a started game without a result is asked once more: a person who sat
    /// down meanwhile keeps it.
    async fn drop_if_due(
        &self,
        id: GameId,
        status: Option<GameStatus>,
        now: Instant,
    ) -> Option<Option<GameResult>> {
        let running = |s: &GameStatus| s.started && s.result.is_none();
        let status = match (status.as_ref().is_some_and(running), self.handle(id)) {
            (true, Some(handle)) => handle.status_within(listing::STATUS_WAIT).await.ok(),
            _ => status,
        };
        let mut games = self.games();
        let entry = games.get_mut(&id)?;
        if status
            .as_ref()
            .is_some_and(|s| entry.keep(s, now, &self.shared.retention))
        {
            return None;
        }
        games.remove(&id);
        if status.as_ref().is_some_and(running) {
            tracing::info!(game = %id, "closed an abandoned game: no person at a seat for too long");
        }
        Some(status.and_then(|s| s.result))
    }

    /// Runs [`Registry::sweep`] every `sweep_every` until `stop` fires or its sender is dropped.
    pub fn spawn_janitor(&self, mut stop: watch::Receiver<bool>) -> JoinHandle<()> {
        let registry = self.clone();
        let every = self
            .shared
            .retention
            .sweep_every
            .max(Duration::from_millis(1));
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(every);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        let dropped = registry.sweep(Instant::now()).await;
                        if dropped > 0 {
                            tracing::info!(dropped, alive = registry.len(), "janitor dropped games");
                        }
                    }
                    _ = stop.changed() => break,
                }
            }
        })
    }
}
