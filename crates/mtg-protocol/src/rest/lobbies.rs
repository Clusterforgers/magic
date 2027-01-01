//! Bodies of the game browser's endpoints of `mtg-server`: the public listing (`GET /api/lobbies`),
//! joining by a game's id or its join code, the look-up of one game (`GET /api/games/{id}`), the
//! host's visibility switch (`PATCH /api/games/{id}`) and the error codes of all of them, with
//! TypeScript bindings.

use std::fmt;

use mtg_cards::CardIdentity;
use mtg_cards::deck::Issue;
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::Teams;
use mtg_engine::state::GameResult;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Who may find and join a game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    /// Listed in the game browser while it is in its lobby; its join code works too.
    Public,
    /// Reached only through its seat links and its join code; never listed.
    #[default]
    Invite,
}

impl Visibility {
    /// Every visibility, in declaration order.
    pub const ALL: [Visibility; 2] = [Visibility::Public, Visibility::Invite];

    /// The text on the wire and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Invite => "invite",
        }
    }
}

/// One public game in its lobby, as `GET /api/lobbies` lists it. It holds no seat token, join code
/// or seat link: the id is all a visitor needs to ask to join.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LobbyGame {
    /// The game's id; `POST /api/games/{id}/join` takes it.
    pub game: String,
    /// What the host, who holds seat 0, is called.
    pub host: String,
    /// The format key the game is played under: `normal` or `commander`.
    pub format: String,
    /// What the host set in place of the format's values; left out when nothing is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub house_rules: Option<HouseRules>,
    /// Whether some seat plays a deck with cards the game does not run whole.
    pub manual_play: bool,
    /// Seats somebody holds, the host's included.
    pub filled: u32,
    /// Seats in all; a lobby with `filled == total` is full and waits for everybody to be ready.
    pub total: u32,
    /// When the game was created, as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub created_at: String,
    /// Whole seconds since the game was created, at the moment of the answer.
    pub age_secs: u64,
    /// Whether the game runs: a signed-in visitor watches it (`GET /ws/{game}/watch`) instead of joining. Left out
    /// while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub running: bool,
    /// The commanders the seats lead, in seat order: public in a Commander game, so the list can show their art. Left
    /// out for any other format and while no seat has chosen a deck.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<LobbyCommander>>", optional)]
    pub commanders: Vec<LobbyCommander>,
    /// Whether the signed-in visitor holds a seat of the game: they open it (`GET /ws/{game}`) instead of joining, even
    /// while it is full. Left out while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub seated: bool,
}

/// One commander of a listed Commander game.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct LobbyCommander {
    /// The seat that leads it.
    pub seat: PlayerId,
    /// The card's name.
    pub name: String,
    /// Which printed card it is, for its art; left out for a card the database does not know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub identity: Option<CardIdentity>,
}

/// The answer of `GET /api/lobbies`: the public games still in their lobby and the running games, newest first, at
/// most 50 of each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LobbyList {
    /// The games.
    pub games: Vec<LobbyGame>,
}

/// One seat of a game, as `GET /api/games/{id}` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GameSeat {
    /// The seat number.
    pub seat: PlayerId,
    /// What the table calls the seat; empty while nobody holds it.
    pub name: String,
}

/// The answer of `GET /api/games/{id}`: what anybody who knows a game's id may learn. It holds no
/// seat token, join code or link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GameInfo {
    /// The format key the game is played under: `normal` or `commander`.
    pub format: String,
    /// Whether every seat was ready and the game began.
    pub started: bool,
    /// Every seat, in seat order.
    pub seats: Vec<GameSeat>,
    /// The seats with a live connection.
    pub connected: Vec<PlayerId>,
    /// The seats that pressed Ready and did not take it back; every seat once the game began.
    pub ready: Vec<PlayerId>,
    /// How the game ended; null until it has.
    pub result: Option<GameResult>,
    /// Who may find the game; the host changes it with `PATCH /api/games/{id}` before the start.
    pub visibility: Visibility,
    /// Whether some seat plays a deck with cards the game does not run whole; fixed when the game begins.
    pub manual_play: bool,
    /// What the creator set in place of the format's values; left out when nothing is set, so an invite-only lobby can name them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub house_rules: Option<HouseRules>,
    /// The Delves run the game is a boss fight of (`/delves/{id}`); left out for any other game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub delve: Option<String>,
    /// Whether the game is a tournament match: it has no player host, so seat 0 gets no host controls. Left out when not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub tournament_match: bool,
    /// The host's seat when it is not seat 0: a game played on from a replay is hosted from the seat its player had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub host: Option<PlayerId>,
    /// The replay the game was played on from; left out for any other game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<GameOrigin>,
}

/// Where a game played on from a replay comes from; it counts in no statistics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GameOrigin {
    /// The finished game, whose replay is at `/replay/{id}`.
    pub game: String,
    /// The step of that replay it went on after.
    pub step: u32,
    /// The turn of the table there.
    pub turn: u32,
}

/// A seat of a replay somebody may play on: part of [`PlayOnOffer`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlayOnSeat {
    /// The seat.
    pub seat: PlayerId,
    /// Its name in the finished game.
    pub name: String,
    /// Whether only a bot can play it: one did, or it is the boss of a Delves fight.
    pub bot: bool,
    /// The first step after which it was out of the game, so no friend can take it from there on.
    pub until: u32,
}

/// The answer of `GET /api/games/{id}/play-on`: from which steps of its replay a player may play the game on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlayOnOffer {
    /// The asker's seat, which stays theirs.
    pub seat: PlayerId,
    /// Every step before this one can be played on from.
    pub until: u32,
    /// Why not this one and the later ones, in a sentence for the player.
    pub why: String,
    /// The level the game's bots had, else the usual one.
    #[ts(type = "\"easy\" | \"normal\" | \"hard\" | \"very_hard\"")]
    pub level: String,
    /// Every seat, in seat order.
    pub seats: Vec<PlayOnSeat>,
}

/// The body of `POST /api/games/{id}/play-on`, answered with a [`NextGame`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PlayOnRequest {
    /// The step of the replay the game goes on after.
    pub step: u32,
    /// The seats kept open for friends; bots play every other one but the asker's.
    #[serde(default)]
    pub friends: Vec<PlayerId>,
    /// How well the bots play.
    #[ts(type = "\"easy\" | \"normal\" | \"hard\" | \"very_hard\"")]
    pub level: String,
}

/// The body of `POST /api/games/{id}/join`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct JoinRequest {
    /// The name the table sees, 1 to 32 characters. A guest needs one; a signed-in visitor is named
    /// after the account when it is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// The deck the seat plays: the id of a built-in deck, `precon:<code>` (`GET /api/precons`) or the id of one of the signed-in visitor's stored
    /// decks. Absent, the seat keeps the deck it was made with, if any, and its holder chooses one with
    /// `PUT /api/games/{id}/seats/{n}/deck`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deck: Option<String>,
}

/// The body of `POST /api/join`: a join code and, like [`JoinRequest`], a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct JoinCodeRequest {
    /// The code as typed: eight symbols, case, spaces and hyphens do not matter.
    pub code: String,
    /// The name the table sees; see [`JoinRequest::name`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// The deck the seat plays; see [`JoinRequest::deck`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deck: Option<String>,
}

/// The body of `PUT /api/games/{id}/seats/{n}/bot`, with which the host gives an open seat to a bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct FillWithBot {
    /// The deck the bot plays; see [`JoinRequest::deck`].
    pub deck: String,
}

/// The body of `POST /api/join/look`, which answers the [`LobbyGame`] a join code names and takes no seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LookCodeRequest {
    /// The code as typed; see [`JoinCodeRequest::code`].
    pub code: String,
}

/// The seat a join gives the visitor, and the game it is in.
///
/// `Debug` never prints the token.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Joined {
    /// The id of the game the seat is in. A join by code is the one way to learn it from the code,
    /// and only a right code answers it.
    pub game: String,
    /// The seat.
    pub seat: PlayerId,
    /// The seat's token, shown here and never again. Null when the signed-in visitor already held
    /// a seat of the game: it is handed that seat back and opens it through its session.
    pub token: Option<String>,
}

impl fmt::Debug for Joined {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Joined")
            .field("game", &self.game)
            .field("seat", &self.seat)
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

/// What the host of a lobby may hand out: `GET /api/games/{id}/invites`.
///
/// `Debug` never prints the code.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HostInvites {
    /// The join code; null where every seat has a link of its own, and for a game stored before invites were kept.
    pub code: Option<String>,
    /// The links of the seats made with the game that no account has taken yet.
    pub seats: Vec<HostInvite>,
}

impl fmt::Debug for HostInvites {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostInvites")
            .field("code", &self.code.as_ref().map(|_| "<redacted>"))
            .field("seats", &self.seats)
            .finish()
    }
}

/// One seat link the host may hand out.
///
/// `Debug` never prints the token.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HostInvite {
    /// The seat.
    pub seat: PlayerId,
    /// What the lobby calls it.
    pub name: String,
    /// The token that opens it.
    pub token: String,
}

impl fmt::Debug for HostInvite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostInvite")
            .field("seat", &self.seat)
            .field("name", &self.name)
            .field("token", &"<redacted>")
            .finish()
    }
}

/// The table a player finds when a finished game of theirs is played again: the answer of `POST /api/games/{id}/again`.
/// The token or session of the old seat opens the new one, so it holds no secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NextGame {
    /// The id of the game to open.
    pub game: String,
    /// The asker's seat there.
    pub seat: PlayerId,
    /// What the other people who are at the table now are called, in seat order; bots are left out.
    pub here: Vec<String>,
    /// Whether the game there has begun.
    pub started: bool,
}

/// The answer of `GET /api/games/{id}/next`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NextGameBody {
    /// The table that follows the game; null while nobody opened it and for a visitor without a seat there.
    pub next: Option<NextGame>,
    /// The game that follows, while it runs, for an account that watched this one; left out for everybody else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub watch: Option<String>,
}

/// The body of `PATCH /api/games/{id}` and its answer: who may find the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct VisibilityBody {
    /// The visibility to set, or the one now in force.
    pub visibility: Visibility,
}

/// The body of `PUT /api/games/{id}/teams` and its answer: the teams the host sets before the start, one team per
/// seat in seat order; `null` makes every player play alone. Every Ready is taken back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct TeamsBody {
    /// The teams to set, or the ones now in force.
    pub teams: Option<Teams>,
}

/// The body of `PUT /api/games/{id}/seats/{n}/team`: the team the seat plays on, counted from 0 and below the seat
/// count. The host moves any seat, a player their own; every Ready is taken back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SeatTeamBody {
    /// The team the seat plays on.
    pub team: u32,
}

/// The body of `PUT /api/games/{id}/seats/{n}/deck`: the deck the seat plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ChooseDeck {
    /// The id of a built-in deck (`GET /api/demo-decks`), `precon:<code>` (`GET /api/precons`) or the id of one of the signed-in holder's stored
    /// decks. A stored deck of another account is the same `unknown_deck` as one that does not exist.
    pub deck: String,
}

/// The `error` code of a request that names a deck for a seat (the creation of a game, a join and
/// `PUT .../deck`); the other failures of those requests keep the codes of [`LobbyErrorCode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeckChoiceErrorCode {
    /// 404 (400 when a game is created): the id is no built-in deck and no deck of the caller's.
    UnknownDeck,
    /// 422: no game can start with the deck: it has no card the database knows. Legality never gives this code; the
    /// body also lists the `issues`.
    DeckBlocked,
    /// 409: the seat pressed Ready; it takes that back before it changes its deck.
    SeatReady,
}

impl DeckChoiceErrorCode {
    /// Every code, in declaration order.
    pub const ALL: [DeckChoiceErrorCode; 3] = [
        DeckChoiceErrorCode::UnknownDeck,
        DeckChoiceErrorCode::DeckBlocked,
        DeckChoiceErrorCode::SeatReady,
    ];

    /// The text on the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            DeckChoiceErrorCode::UnknownDeck => "unknown_deck",
            DeckChoiceErrorCode::DeckBlocked => "deck_blocked",
            DeckChoiceErrorCode::SeatReady => "seat_ready",
        }
    }
}

/// The body of a refused deck (422 `deck_blocked`): a deck no game can start with. The issues name cards, and go
/// only to the account whose deck it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeckBlockedBody {
    /// Always `deck_blocked`.
    pub error: DeckChoiceErrorCode,
    /// The refusal in plain words.
    pub message: String,
    /// What breaks the rules of the deck's format or of the game; empty when the deck is blocked
    /// only because it holds cards the game cannot play.
    pub issues: Vec<Issue>,
}

/// The body of `POST /api/join` for a game that has started (409 `started`): whoever has the code may watch it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StartedBody {
    /// Always `started`.
    pub error: LobbyErrorCode,
    /// The refusal in plain words.
    pub message: String,
    /// The game the code names.
    pub game: String,
}

/// The `error` code of a failed game browser request; the body is `{error, message}`.
///
/// `message` is for people and may change, the code is for programs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LobbyErrorCode {
    /// 400: the body, the seat number or the visibility is not what the endpoint takes.
    InvalidRequest,
    /// 400: a guest's name is empty, longer than 32 characters or has control characters.
    InvalidName,
    /// 401: no seat token and no valid session cookie.
    Unauthenticated,
    /// 403: the request comes from another site.
    ForbiddenOrigin,
    /// 403: only the host may do this.
    Forbidden,
    /// 404: no such game or code; an invite game reached by its id, a game or seat the caller
    /// holds no credential for and a started invite game look the same.
    NotFound,
    /// 409: every seat of the game is taken.
    Full,
    /// 409: the game has started, so its seats and visibility no longer change and the host can no
    /// longer close it.
    Started,
    /// 409: the seat was made with the game, not taken by a join, so it cannot be given back.
    NotClaimed,
    /// 409: only a game that is over is played again.
    NotOver,
    /// 409: a lesson, a Delves fight or a tournament match is not played again.
    NotAgain,
    /// 409: the table is open again, and the caller's seat there was given up.
    SeatGone,
    /// 413: the body is too large.
    PayloadTooLarge,
    /// 415: the body is not `application/json`.
    UnsupportedMediaType,
    /// 429: too many wrong join codes from one address; `Retry-After` says when to try again.
    TooManyAttempts,
    /// 429: too many requests for the listing from one address; `Retry-After` says when to try again.
    RateLimited,
    /// 503: the server runs without a database and the request needs an account.
    AccountsUnavailable,
    /// 503: the server cannot list its games right now.
    LobbiesUnavailable,
    /// 503: the database or the server is not available right now.
    Unavailable,
    /// 500: the server failed; the details stay in its log.
    Internal,
}

impl LobbyErrorCode {
    /// Every code, in declaration order.
    pub const ALL: [LobbyErrorCode; 20] = [
        LobbyErrorCode::InvalidRequest,
        LobbyErrorCode::InvalidName,
        LobbyErrorCode::Unauthenticated,
        LobbyErrorCode::ForbiddenOrigin,
        LobbyErrorCode::Forbidden,
        LobbyErrorCode::NotFound,
        LobbyErrorCode::Full,
        LobbyErrorCode::Started,
        LobbyErrorCode::NotClaimed,
        LobbyErrorCode::NotOver,
        LobbyErrorCode::NotAgain,
        LobbyErrorCode::SeatGone,
        LobbyErrorCode::PayloadTooLarge,
        LobbyErrorCode::UnsupportedMediaType,
        LobbyErrorCode::TooManyAttempts,
        LobbyErrorCode::RateLimited,
        LobbyErrorCode::AccountsUnavailable,
        LobbyErrorCode::LobbiesUnavailable,
        LobbyErrorCode::Unavailable,
        LobbyErrorCode::Internal,
    ];

    /// The text on the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            LobbyErrorCode::InvalidRequest => "invalid_request",
            LobbyErrorCode::InvalidName => "invalid_name",
            LobbyErrorCode::Unauthenticated => "unauthenticated",
            LobbyErrorCode::ForbiddenOrigin => "forbidden_origin",
            LobbyErrorCode::Forbidden => "forbidden",
            LobbyErrorCode::NotFound => "not_found",
            LobbyErrorCode::Full => "full",
            LobbyErrorCode::Started => "started",
            LobbyErrorCode::NotClaimed => "not_claimed",
            LobbyErrorCode::NotOver => "not_over",
            LobbyErrorCode::NotAgain => "not_again",
            LobbyErrorCode::SeatGone => "seat_gone",
            LobbyErrorCode::PayloadTooLarge => "payload_too_large",
            LobbyErrorCode::UnsupportedMediaType => "unsupported_media_type",
            LobbyErrorCode::TooManyAttempts => "too_many_attempts",
            LobbyErrorCode::RateLimited => "rate_limited",
            LobbyErrorCode::AccountsUnavailable => "accounts_unavailable",
            LobbyErrorCode::LobbiesUnavailable => "lobbies_unavailable",
            LobbyErrorCode::Unavailable => "unavailable",
            LobbyErrorCode::Internal => "internal",
        }
    }
}
