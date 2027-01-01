//! Bodies of the account endpoints of `mtg-server` (`/api/auth/*`), of the signed-in user's game
//! list (`/api/me/games`), of the card endpoints (`/api/cards`), of card support (`/api/card-support`), of the deck endpoints
//! (`/api/decks`), of the fix-mark endpoints (`/api/fix-marks`), of the read endpoints
//! (`/api/reads`), of the precon endpoints
//! (`/api/precons`), of the game browser (`/api/lobbies`, joining) and of tournaments
//! (`/api/tournaments`), of Delves (`/api/delves`) of the player statistics (`/api/stats`) and of the admin's games (`/api/admin/games`) and of players' feedback (`/api/feedback`), with TypeScript bindings.
//!
//! These are the REST types the web takes from the generated bindings. The body of
//! `POST /api/games` is still written by hand on both sides.

mod admin_games;
mod bulk_reads;
mod card_support;
mod cards;
mod client_errors;
mod deck_groups;
mod decks;
mod delves;
mod favourites;
mod feedback;
mod fix_marks;
mod lobbies;
mod precons;
mod prefs;
mod reads;
mod stats;
mod tournaments;

use std::fmt;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::state::GameResult;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::chat::ChatPerson;

pub use admin_games::{AdminGame, AdminGameList, AdminGameSeat, EndGameBody, MAX_END_REASON_CHARS};
pub use bulk_reads::{
    BulkApproval, BulkApprovalBody, BulkApprovalResult, BulkCard, BulkClause, BulkReads, BulkRule,
    MAX_BULK_APPROVALS,
};
pub use card_support::{
    CardSupport, FeedEvent, MAX_FEED_EVENTS, MAX_FEED_NAMES, MAX_SUPPORT_HISTORY, MissingCardView,
    MissingCards, MissingState, RefreshCheck, RefreshState, SupportBucket, SupportPoint,
    SupportSnapshot, SupportStates,
};
pub use cards::{
    CardColor, CardDetail, CardFaceView, CardHit, CardImages, CardSearchPage, DEFAULT_PER_PAGE,
    ImageLinks, MAX_PAGE, MAX_PER_PAGE, PreferredPrintingBody, PreferredPrintings, PrintingList,
    PrintingView, RulingView,
};
pub use client_errors::{
    ClientErrorReport, MAX_CLIENT_ERROR_FIELD_CHARS, MAX_CLIENT_ERROR_MESSAGE_CHARS,
    MAX_CLIENT_ERROR_STACK_CHARS,
};
pub use deck_groups::{
    DeckGroupChange, DeckGroupOrder, DeckGroupView, DeckGroups, MAX_DECK_GROUP_NAME_CHARS,
    MAX_DECK_GROUPS_PER_USER, NewDeckGroup,
};
pub use decks::{
    CardSuggestion, CheckRequest, DeckBody, DeckErrorCode, DeckLineBody, DeckLineView, DeckList,
    DeckListItem, DeckPicture, DeckView, IgnoredCards, ImportRequest, ImportResult, ImportSource,
    LinePrintingBody, ListProblem, MAX_DECK_CARDS, MAX_DECK_LINES, MAX_DECK_NAME_CHARS,
    MAX_DECK_NOTES_CHARS, MAX_DECK_PICTURES, MAX_DECKS_PER_USER, MAX_IMPORT_CHARS,
    MAX_IMPORT_LINES, TableRules, UnresolvedLine, UnresolvedReason,
};
pub use delves::{
    BossArtView, CreateDelve, CustomCardView, DeckOrigin, DelveAction, DelveBoard, DelveBoardEntry,
    DelveBossView, DelveContent, DelveDeckProblem, DelveEventView, DelveFightView,
    DelveLeaderboard, DelveList, DelveOptionView, DelveSummary, DelveView,
};
pub use favourites::{FavouriteGif, FavouriteGifs, FavouritePrecons};
pub use feedback::{
    AccountCardMarks, AccountCardMarksList, AdminFeedback, AdminFeedbackList, AdminPlan,
    AdminPlanList, FEEDBACK_PAGE_ROWS, FeedbackBody, FeedbackContext, FeedbackCounts,
    FeedbackErrorCode, FeedbackKind, FeedbackMark, FeedbackPage, FeedbackReview, FeedbackState,
    MAX_FEEDBACK_CHARS, MAX_FEEDBACK_OPEN, MAX_FEEDBACK_OPEN_PER_USER, MAX_FEEDBACK_PER_DAY,
    MAX_FEEDBACK_REASON_CHARS, MAX_FEEDBACK_TITLE_CHARS, MAX_FEEDBACK_VERSION_CHARS,
    MIN_FEEDBACK_TITLE_CHARS, MyFeedback, MyFeedbackList, NotNowBody, PlanDoneBody,
    PlanFeedbackBody, PlannedFeedback, PlannedFeedbackList,
};
pub use fix_marks::{
    FixMarkBody, FixMarkList, FixMarkView, MAX_FIX_MARKS_PER_DAY, MAX_FIX_MARKS_PER_USER,
    MAX_FIX_NOTE_CHARS,
};
pub use lobbies::{
    ChooseDeck, DeckBlockedBody, DeckChoiceErrorCode, FillWithBot, GameInfo, GameOrigin, GameSeat,
    HostInvite, HostInvites, JoinCodeRequest, JoinRequest, Joined, LobbyCommander, LobbyErrorCode,
    LobbyGame, LobbyList, LookCodeRequest, NextGame, NextGameBody, PlayOnOffer, PlayOnRequest,
    PlayOnSeat, SeatTeamBody, StartedBody, TeamsBody, Visibility, VisibilityBody,
};
pub use precons::{
    PRECON_DECK_PREFIX, PreconBoard, PreconCardView, PreconErrorCode, PreconList, PreconListItem,
    PreconView, RANDOM_OWN_DECK, RANDOM_PRECON_DECK,
};
pub use prefs::{
    HAND_GROUPS, HandGroup, HandSort, HandSortBy, MAX_AUTO_YIELDS, MAX_DEFAULT_STOPS, UserPrefs,
    WatchingSetting, default_stops,
};
pub use reads::{
    CardDraft, MyRead, PassBody, ReadBody, ReadCard, ReadQueue, ReadQueueCard, ReadShare,
    ReadVerdict, ShareAwayBody,
};
pub use stats::{
    BestMoment, BestMoments, BetweenSide, CircleStats, GameStats, MAX_STATS_CARDS, MAX_STATS_DECKS,
    MAX_STATS_GAMES, PlayerStats, RecordKey, SeatAgainst, SeatStats, StatFigure, StatKey,
    StatsBetween, StatsCard, StatsCardCount, StatsCardDamage, StatsCircle, StatsDeck, StatsGame,
    StatsGames, StatsPlayer, StatsRecord, StatsRival, StatsSharing, StatsStyle, StatsTable,
    StyleKey, StyleValue,
};
pub use tournaments::{
    CreateTournament, EntrantView, JoinTournament, MAX_ENTRANTS, MAX_SWISS_ROUNDS,
    MAX_TOURNAMENT_NAME_CHARS, MatchOutcome, MatchView, RoundView, SetMatchOutcome, StandingView,
    TournamentCreated, TournamentErrorCode, TournamentFormat, TournamentInvite, TournamentList,
    TournamentStatus, TournamentStructure, TournamentSummary, TournamentView,
};

/// Fewest characters in a username.
pub const USERNAME_MIN_CHARS: usize = 3;
/// Most characters in a username.
pub const USERNAME_MAX_CHARS: usize = 32;
/// Fewest characters in a password.
pub const PASSWORD_MIN_CHARS: usize = 10;
/// Most characters in a password.
pub const PASSWORD_MAX_CHARS: usize = 128;

/// A username and a password: the body of `POST /api/auth/register` and `POST /api/auth/login`.
///
/// `Debug` never prints the password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    /// 3 to 32 ASCII letters, digits, `_` or `-`; unique ignoring case, shown as typed.
    pub username: String,
    /// 10 to 128 characters, compared exactly as sent.
    pub password: String,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// The body of `POST /api/auth/password`: the password in force and the one to replace it.
///
/// `Debug` never prints either password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PasswordChange {
    /// The account's password now, compared exactly as sent.
    pub current_password: String,
    /// 10 to 128 characters, like any password.
    pub new_password: String,
}

impl fmt::Debug for PasswordChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordChange")
            .field("current_password", &"<redacted>")
            .field("new_password", &"<redacted>")
            .finish()
    }
}

/// The body of `DELETE /api/auth/account`: the password that confirms the deletion.
///
/// `Debug` never prints the password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AccountDeletion {
    /// The account's password, compared exactly as sent.
    pub password: String,
}

impl fmt::Debug for AccountDeletion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountDeletion")
            .field("password", &"<redacted>")
            .finish()
    }
}

/// The body of `POST /api/admin/users/{id}/password`: the password the admin sets for an account.
///
/// `Debug` never prints the password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PasswordReset {
    /// 10 to 128 characters, like any password.
    pub password: String,
}

impl fmt::Debug for PasswordReset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordReset")
            .field("password", &"<redacted>")
            .finish()
    }
}

/// The signed-in account, as `register`, `login` and `GET /api/auth/me` answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UserView {
    /// The account's id (a UUID).
    pub id: String,
    /// The username as it was registered.
    pub username: String,
    /// Whether this is an admin account, one of those that make accounts; read from the database on every
    /// request, so the client may show an Accounts page on it but the server stays the judge.
    pub is_admin: bool,
}

/// The account `POST /api/admin/users` made; it is not signed in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CreatedAccount {
    /// The new account's id (a UUID).
    pub id: String,
    /// The username as it was registered.
    pub username: String,
}

/// One row of `GET /api/admin/users`; never a password hash or a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountRow {
    /// The account's id (a UUID).
    pub id: String,
    /// The username as it was registered.
    pub username: String,
    /// When the account was made, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub created_at: String,
    /// Whether this is an admin account.
    pub is_admin: bool,
}

/// The answer of `GET /api/admin/users`: every account, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountList {
    /// The accounts.
    pub users: Vec<AccountRow>,
}

/// The answer of `GET /api/auth/options`, which anybody may ask: what a visitor can do before signing in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountOptions {
    /// Whether `POST /api/auth/register` accepts new accounts (`MTG_REGISTRATION=open`).
    pub registration_open: bool,
}

/// The `error` code of a failed account request; the body is `{error, message}`.
///
/// `message` is for people and may change, the code is for programs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AuthErrorCode {
    /// 400: the body is not the object the request takes (it never quotes what was sent).
    InvalidRequest,
    /// 400: the username breaks the rules above.
    InvalidUsername,
    /// 400: the password breaks the rules above.
    InvalidPassword,
    /// 409: the username is taken (ignoring case).
    UsernameTaken,
    /// 403: the server does not accept new accounts.
    RegistrationClosed,
    /// 403: the signed-in account is not the admin, which the route needs.
    Forbidden,
    /// 404: no account has the id an admin route names.
    UnknownAccount,
    /// 409: the admin account cannot be deleted, and its password changes only in Account settings.
    AdminAccount,
    /// 401: the username and password do not match an account; the same answer for an unknown
    /// username and a wrong password. Also the answer to a wrong password that confirms a
    /// password change or an account deletion.
    InvalidCredentials,
    /// 429: too many failed attempts; `Retry-After` says when to try again.
    TooManyAttempts,
    /// 401: no valid session cookie.
    Unauthenticated,
    /// 403: the request comes from another site.
    ForbiddenOrigin,
    /// 413: the body is too large.
    PayloadTooLarge,
    /// 415: the body is not `application/json`.
    UnsupportedMediaType,
    /// 503: the server runs without a database, so it has no accounts.
    AccountsUnavailable,
    /// 503: the database or the server is not available right now.
    Unavailable,
    /// 500: the server failed; the details stay in its log.
    Internal,
}

impl AuthErrorCode {
    /// Every code, in declaration order.
    pub const ALL: [AuthErrorCode; 17] = [
        AuthErrorCode::InvalidRequest,
        AuthErrorCode::InvalidUsername,
        AuthErrorCode::InvalidPassword,
        AuthErrorCode::UsernameTaken,
        AuthErrorCode::RegistrationClosed,
        AuthErrorCode::Forbidden,
        AuthErrorCode::UnknownAccount,
        AuthErrorCode::AdminAccount,
        AuthErrorCode::InvalidCredentials,
        AuthErrorCode::TooManyAttempts,
        AuthErrorCode::Unauthenticated,
        AuthErrorCode::ForbiddenOrigin,
        AuthErrorCode::PayloadTooLarge,
        AuthErrorCode::UnsupportedMediaType,
        AuthErrorCode::AccountsUnavailable,
        AuthErrorCode::Unavailable,
        AuthErrorCode::Internal,
    ];

    /// The text on the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            AuthErrorCode::InvalidRequest => "invalid_request",
            AuthErrorCode::InvalidUsername => "invalid_username",
            AuthErrorCode::InvalidPassword => "invalid_password",
            AuthErrorCode::UsernameTaken => "username_taken",
            AuthErrorCode::RegistrationClosed => "registration_closed",
            AuthErrorCode::Forbidden => "forbidden",
            AuthErrorCode::UnknownAccount => "unknown_account",
            AuthErrorCode::AdminAccount => "admin_account",
            AuthErrorCode::InvalidCredentials => "invalid_credentials",
            AuthErrorCode::TooManyAttempts => "too_many_attempts",
            AuthErrorCode::Unauthenticated => "unauthenticated",
            AuthErrorCode::ForbiddenOrigin => "forbidden_origin",
            AuthErrorCode::PayloadTooLarge => "payload_too_large",
            AuthErrorCode::UnsupportedMediaType => "unsupported_media_type",
            AuthErrorCode::AccountsUnavailable => "accounts_unavailable",
            AuthErrorCode::Unavailable => "unavailable",
            AuthErrorCode::Internal => "internal",
        }
    }
}

/// Where a game in the user's list stands. Games the server dropped are not listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MyGameStatus {
    /// Created; not every seat has pressed ready yet.
    Lobby,
    /// Being played.
    Running,
    /// Over; `result` says how it ended.
    Finished,
    /// The server could not bring it back after a restart; `reason` says why and the user can
    /// remove it from the list.
    Failed,
}

/// One seat of a listed game, as the user may know it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MyGameSeat {
    /// The seat number.
    pub seat: PlayerId,
    /// The name the seat was given when the game was made.
    pub name: String,
    /// The username of the account sitting there; null for a guest seat.
    pub user: Option<String>,
    /// The seat's team, counted from 0, at a table with teams; left out where every player plays for themself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<u32>,
}

/// One game in the signed-in user's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MyGame {
    /// The game's id; `GET /api/games/{id}` and the socket `/ws/{id}` take it.
    pub game: String,
    /// The user's own seat.
    pub seat: PlayerId,
    /// The user's own seat's name.
    pub name: String,
    /// Where the game stands.
    pub status: MyGameStatus,
    /// When the game was created, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub created_at: String,
    /// The other seats in seat order, each with its name and, when an account sits there, the
    /// username.
    pub others: Vec<MyGameSeat>,
    /// How the game ended; null until it has.
    pub result: Option<GameResult>,
    /// Why a failed game could not be restored, in words for a player; null for every other status.
    pub reason: Option<String>,
    /// The user's own seat's team, counted from 0, so a team's win counts for its members; left out without teams.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<u32>,
    /// The name of the deck the user's own seat plays; left out before one is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deck: Option<String>,
    /// Whether the game ended and can be watched again; left out while not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub replay: bool,
    /// The replay the game was played on from; left out for any other game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<GameOrigin>,
}

/// The answer of `GET /api/me/games`: the user's games, newest first, at most 100.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MyGames {
    /// The games.
    pub games: Vec<MyGame>,
}

/// The answer of `GET /api/games/{id}/replay/head`: what a replay holds, before any of its steps is loaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReplayHead {
    /// The seat the asking account held; null when it held none.
    pub seat: Option<PlayerId>,
    /// Every seat's name, in seat order.
    pub names: Vec<String>,
    /// How the game ended.
    pub result: Option<GameResult>,
    /// How many steps the replay has; a step has the same number for every viewer.
    pub total: u32,
    /// Where each turn begins, in order.
    pub turns: Vec<ReplayTurn>,
    /// Each seat's life where it changed, in seat order; the first entry of a seat is its life at the start.
    pub life: Vec<Vec<ReplayLife>>,
    /// The stretches worth seeing again, in order.
    pub moments: Vec<ReplayMoment>,
    /// What people showed the table while they played, in order; left out while nobody did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ReplayReaction>>", optional)]
    pub reactions: Vec<ReplayReaction>,
    /// Where the steps come from.
    pub source: ReplaySource,
    /// Why the replay stops before the game's end; null when it is whole.
    pub cut_short: Option<String>,
}

/// An emoji somebody showed the table of a game, where the replay shows it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReplayReaction {
    /// The step the table stood at.
    pub step: u32,
    /// The emoji.
    pub emoji: String,
    /// Who showed it.
    pub by: ChatPerson,
    /// The object on the stack it was about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub about: Option<ObjectId>,
}

/// The start of a turn in a replay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReplayTurn {
    /// The number of the turn.
    pub turn: u32,
    /// Whose turn it is.
    pub seat: PlayerId,
    /// The step it begins at.
    pub step: u32,
}

/// A seat's life from a step on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReplayLife {
    /// The step it stands from.
    pub step: u32,
    /// The life.
    pub life: i32,
}

/// Where the steps of a replay come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum ReplaySource {
    /// They were stored as the game ended, or later under the very cards it was played with.
    Recorded,
    /// They were folded later, under the cards of that day.
    Rebuilt,
}

/// A stretch of a replay worth seeing again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReplayMoment {
    /// What it was.
    pub kind: MomentKind,
    /// The step it begins at.
    pub from: u32,
    /// The step it ends at.
    pub to: u32,
    /// Whose moment it is.
    pub seat: PlayerId,
    /// The seat it happened to, when it was one other seat.
    pub against: Option<PlayerId>,
    /// How much: damage, life, cards, permanents or mana, as the kind says.
    pub amount: Option<u32>,
    /// The card that did it, by name.
    pub card: Option<String>,
    /// Whether other cards did part of `amount` beside it; left out while not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub others: bool,
    /// The card it happened to, by name: the spell countered or the permanent taken.
    pub on: Option<String>,
    /// How much it is worth seeing, 0 to 100.
    pub weight: u32,
}

/// What a moment of a replay was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum MomentKind {
    /// The end of the game.
    End,
    /// A player was put out of the game.
    Knockout,
    /// Damage dealt at once, the most of the game.
    BigHit,
    /// Many permanents left the battlefield at once.
    BoardWipe,
    /// A player came back from little life.
    Comeback,
    /// A player was one hit from losing and lived.
    CloseCall,
    /// A turn of many spells.
    SpellStorm,
    /// Many creatures entered at once.
    Swarm,
    /// Many cards were drawn at once.
    BigDraw,
    /// A spell that mattered was countered.
    Denied,
    /// A permanent of another player was taken.
    Theft,
    /// A commander entered for the first time.
    Commander,
}

/// The answer of `GET /api/games/{id}/replay?seat=N&page=P`: one page of a finished game step by step, as one seat knew it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Replay {
    /// The seat the asking account held; null when it held none.
    pub seat: Option<PlayerId>,
    /// The seat the steps are seen from: its hand and every card it knew are in them.
    pub viewer: PlayerId,
    /// Every seat's name, in seat order.
    pub names: Vec<String>,
    /// How the game ended.
    pub result: Option<GameResult>,
    /// How many steps the whole replay has.
    pub total: u32,
    /// The index of the first of `steps` in the whole replay: a page of `?page=P` starts at `P` times the page size.
    pub first: u32,
    /// One page of the game in steps, each one batch of the log; the replay's first step is at `from_seq` 0 and starts
    /// the view, each other folds into the view before it (`StateView::apply`).
    pub steps: Vec<crate::events::EventBatch>,
}
