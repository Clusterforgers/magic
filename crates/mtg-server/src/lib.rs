//! Game server: one actor per game, fed through cheap-clone handles, behind an axum transport.
//!
//! [`spawn_game`] starts a game in its lobby and [`resume_game`] rebuilds a running one from an
//! [`EventStore`]. Either returns a [`GameHandle`]; the transport ([`Server`]) joins a seat,
//! forwards the client's [`ClientMessage`](mtg_protocol::ClientMessage)s and relays what arrives on
//! the seat's queue. The [`Registry`] owns the live games and the per-seat tokens.
//!
//! How a game behaves:
//! - **Lobby.** Until every seat has sent `Ready` there is no engine; joins, readiness (`Ready`,
//!   and `NotReady` to take it back) and chat are all the actor handles. Every connected seat is
//!   kept told who is at the table (`ServerMessage::Lobby`: names, who is connected, who is ready)
//!   after its `Welcome` and at each change. The last `Ready` creates the engine, saves its opening
//!   events and shows them to every seat from seq 0 like any other batch. If that fails the lobby
//!   stays as it was and a repeated `Ready` retries. A game resumed from a non-empty log goes
//!   straight to running; one with nothing stored never started and returns to its lobby, where
//!   nobody is ready (readiness is not stored).
//! - **Persist first.** A step (an answer or a concession) is applied to the engine, projected for
//!   the connected seats, saved, and only then sent. If the save fails the engine is rolled back
//!   (`Engine::restore`), the sender gets `Error{Internal}` and nobody else hears of it.
//! - **Decisions.** Each decision gets a fresh [`DecisionId`](mtg_protocol::DecisionId) and goes
//!   only to the seat it names. Answers from another seat, with another id, or after the decision
//!   was answered get `StaleDecision`; answers the engine rejects get `IllegalAnswer`; neither
//!   changes the game. A concession that leaves the pending decision untouched keeps its id.
//! - **Connections.** `join` replaces whatever connection the seat had and sends `Welcome`, then
//!   the lobby roster, or (once running) a snapshot, the seat's pending decision and the result if
//!   the game is over;
//!   `Resync` repeats the last two. Queues are bounded: a client that stops reading is dropped and
//!   must join again. The game waits for absent seats, with the exceptions of the next bullet.
//! - **Pace.** A seat is asked for priority only at its windows (`windows.rs`): its own main phases, the
//!   declare attackers and declare blockers steps and any moment an object of another seat is on the stack
//!   (each when the seat can act), and the steps where it holds a stop (`ClientMessage::SetStop`). Anywhere
//!   else it is passed for ([`Pace`], `ClientMessage::AutoPass`) through the same path as an answer, and its
//!   client is never sent that decision. At a window of the table that it cannot use (a combat declaration, a
//!   spell on the stack; not its own main phase with an empty stack), the pass waits a short dwell first
//!   (`Pace::dwell`, `MTG_DWELL_MS`) and is a step of its own, so the pace does not show what the seat holds. A seat in Full Control (`ClientMessage::FullControl`; turning
//!   auto-pass off is the same as `Held`) is asked at every window. A seat that yields is passed for as well
//!   (`ClientMessage::Yield`: until the stack is empty, the turn ends or its own turn begins; an
//!   opponent's new object, whatever the seat could do about it, or a stop of its own ends it), and so is a
//!   seat whose yield to an ability (`ClientMessage::AutoYield`) names the top of the stack. A seat's rules for its own triggers
//!   (`ClientMessage::AutoSkip`) answer their yes-or-no questions and their order. Stops, modes, yields and
//!   rules are held in memory per seat and reported back.
//!   A seat that is not the active player has a clock on every priority decision, on the targets of a spell
//!   or ability, on ordering triggers and on the questions of effects (yes or no, an option, modes, cards, an
//!   order of cards) (30 s, or 10 s with Quick timers)
//!   and, at a table whose `blocker_timer` house rule is on, on declaring blockers (90 s, or 45 s); a table with the `timers` house rule off has no clock at all; at the deadline the server answers for the seat (a pass, no blocks,
//!   the safe answer to the question) the same way, so a late answer is stale. Every other decision waits
//!   as long as it takes, unless `MTG_ACTIVE_SECS` gives the active player a clock. A seat that finishes
//!   three turns of its own without a clock running out earns an extension (at most three, `Pace::extension`
//!   long); at a deadline it spends one instead of being answered for. The countdown shows after
//!   `Pace::grace`.
//! - **Chat** goes to every seat and spectator; the latest lines are kept in memory for whoever joins, never stored.
//! - **Previews** (`ClientMessage::Preview`) are advice about a pending attack or block: the actor answers
//!   each with one `Forecast` (empty when there is none or the seat is over its rate limit), never an
//!   error, and writes nothing.
//!
//! Event logs live in memory ([`MemoryStore`]) or in Postgres ([`PgEventStore`], whose schema
//! [`migrate`] applies and tracks in its own table so `mtg-db` can share the database).
//!
//! With a database ([`Server::open`]) every game the REST path creates is also recorded: a
//! [`GameRecipe`] that rebuilds its `GameSetup` (and fingerprints each seat's deck, so a deck that
//! a deploy changed fails the game instead of replaying its log under other cards), its seats with
//! the SHA-256 of each token, and its status ([`RecordStatus`]). On boot [`Registry::resume`]
//! brings back every game that is not finished, so a client that returns with its old token lands
//! in the same game. A recipe can name a deck by the oracle ids of its cards: [`CardSource`]
//! assembles them from the card database and the rules files, and the same fingerprint covers the
//! result.
//!
//! The same database holds the accounts: usernames with Argon2id password hashes and browser
//! sessions kept as the SHA-256 of the `mtg_session` cookie's token (`/api/auth/*`). A seat can
//! belong to an account ([`Registry::bind_seat`]): its token keeps opening it, and the account
//! adds a socket without the token (`/ws/{game}` with the cookie) and a list of its games
//! (`/api/me/games`). Without a database there are no accounts and every game is guest-only.
//!
//! A game is [`Visibility::Public`] (listed while it is in its lobby, [`Registry::lobbies`]) or
//! invite-only, and each of its seats is held from the start or open for a visitor to claim
//! ([`Registry::claim`], [`Registry::release`]). A join code per game
//! ([`join_code::JoinCode`], [`Registry::find_by_code`]) lets anybody who has it claim a seat. The
//! host can close a game that is still in its lobby ([`Registry::close`]), which ends every socket of
//! the game with close code 4002.

mod accounts;
mod actor;
mod admin_games;
mod again;
mod ahead;
mod api;
mod asked;
mod auth;
mod auto_skips;
mod auto_yields;
mod bank;
pub mod bots;
mod bulk_reads;
mod card_api;
mod card_marks;
mod card_support;
mod cards;
pub mod choice_times;
mod client_errors;
pub mod config;
mod cookie;
mod credentials;
mod deck_cards;
mod deck_choice;
mod deck_groups;
mod deck_import;
mod decks;
mod delves;
pub mod demo;
mod dwell;
mod favourite_gifs;
mod favourites;
mod feedback;
mod films;
mod fix_marks;
mod game_id;
mod game_pool;
mod go_backs;
mod handle;
mod idle_stops;
mod images;
pub mod join_code;
mod judging;
mod limit;
mod lobbies;
mod lobby;
mod migrations;
mod move_times;
mod my_games;
mod origin;
mod pace;
mod passwords;
mod pg_store;
mod play;
mod play_on;
mod precon_api;
mod precons;
mod prefs;
mod presence;
mod preview;
mod printings;
mod random_deck;
mod read_share;
mod reads;
mod recipe;
mod recorder;
mod records;
pub mod registry;
mod reload;
pub mod replay;
mod running;
mod seat_deck;
mod seats;
mod secret;
mod server;
mod session;
mod show_hand;
mod stack_stops;
mod stats;
mod stops;
mod store;
mod table;
mod take_backs;
pub mod talk;
mod throttle;
mod tm1d_consult;
mod tournaments;
mod turn_time;
pub mod tutorial;
mod user_id;
mod watching;
mod windows;
mod words_ahead;
mod ws;
mod yields;

pub use actor::{
    GameConfig, StartError, resume_game, resume_game_with, spawn_game, spawn_game_on,
    spawn_game_with,
};
pub use api::{BODY_LIMIT, GAME_BODY_LIMIT, MAX_NAME_CHARS, MIN_SEATS};
pub use cards::{CardSource, CatalogError, printed_card};
pub use config::{AuthConfig, ConfigError, ServerConfig};
pub use dwell::{Dwell, MAX_DWELL_MS};
pub use game_id::GameId;
pub use game_pool::{GamePool, PoolHealth, Probe, WorkLimits};
pub use handle::{GameClosed, GameHandle, GameStatus, JoinError};
pub use images::{
    DEFAULT_CACHE_MIB, FetchError, IN_FLIGHT, ImageConfig, ImageError, ImageLink, Images,
    LinkError, MAX_CACHE_MIB, MIN_GAP,
};
pub use migrations::{MIGRATIONS_TABLE, migrate, migrator};
pub use move_times::SLOW_MOVE;
pub use pace::{Clocks, MAX_CLOCK_SECS, Pace};
pub use passwords::{HashCost, HashCostError};
pub use pg_store::PgEventStore;
pub use preview::{PREVIEW_BURST, PREVIEWS_PER_SECOND};
pub use recipe::{
    AttractionRef, CardArt, Catalog, DeckFingerprint, DeckRef, FINGERPRINT_VERSION,
    FingerprintError, FormatKind, GameRecipe, RecipeError,
};
pub use records::{
    Binding, GameRecord, GameRecords, RecordError, RecordStatus, SeatRecord, SeatState, UserGame,
    UserGameSeat, Visibility,
};
pub use registry::{Registry, ResumeReport};
pub use seats::{MIN_QUEUE, WatchId, Watcher};
pub use secret::{RandomError, SeatToken};
pub use server::Server;
pub use store::{EventStore, MemoryStore, StoreError};
pub use throttle::Blocked;
pub use user_id::UserId;
