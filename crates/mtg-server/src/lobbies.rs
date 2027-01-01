//! The game browser's endpoints: the public listing (`GET /api/lobbies`), joining by a game's id
//! or by its join code, giving a seat back, the host removing a player, the host listing or
//! hiding the game (`PATCH /api/games/{id}`) and the host closing it (`DELETE /api/games/{id}`).
//!
//! A visitor who asks for a game by its id learns nothing about invite games: an unknown id, an
//! invite game reached by its id and a wrong code are one and the same `404`. A seat is named by
//! its token (`Authorization: Bearer`, which needs no database) or by the session cookie.

use std::fmt::Write as _;
use std::time::Instant;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, Request, State};
use axum::http::header::{AUTHORIZATION, ETAG, IF_NONE_MATCH, RETRY_AFTER, VARY};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use mtg_core::ids::PlayerId;
use mtg_protocol::SeatDeck;
use mtg_protocol::rest::{
    ChooseDeck, DeckChoiceErrorCode, FillWithBot, HostInvite, HostInvites, JoinCodeRequest,
    JoinRequest, Joined, LobbyErrorCode, LobbyGame, LobbyList, LookCodeRequest, SeatTeamBody,
    TeamsBody, VisibilityBody,
};
use sha2::{Digest, Sha256};

use serde_json::json;

use crate::api::{ApiError, MAX_NAME_CHARS, is_unsafe_in_names, read_json};
use crate::auth::client_address;
use crate::deck_choice::{self, Refused};
use crate::game_id::GameId;
use crate::recipe::FormatKind;
use crate::registry::{
    ChosenDeck, ClaimError, Entrance, ListedGame, SeatClaim, Seated, TableError,
};
use crate::server::AppState;
use crate::throttle::Blocked;
use crate::user_id::UserId;

/// Bytes of the SHA-256 of a listing that its `ETag` keeps: 128 bits.
const TAG_BYTES: usize = 16;

pub(crate) fn failure(
    status: StatusCode,
    code: LobbyErrorCode,
    message: impl Into<String>,
) -> ApiError {
    ApiError::new(status, code.as_str(), message)
}

/// 429 with the seconds to wait in `Retry-After`.
pub(crate) fn turned_away(blocked: Blocked, code: LobbyErrorCode, what: &str) -> ApiError {
    let seconds = blocked.seconds();
    // Quiet on purpose: a client that keeps knocking would fill the log.
    tracing::debug!(retry_after = seconds, what, "a client was turned away");
    failure(
        StatusCode::TOO_MANY_REQUESTS,
        code,
        format!("too many {what}; try again in {seconds} seconds"),
    )
    .with_header(RETRY_AFTER, HeaderValue::from(seconds))
}

fn invalid_name() -> ApiError {
    failure(
        StatusCode::BAD_REQUEST,
        LobbyErrorCode::InvalidName,
        format!("the name must be 1 to {MAX_NAME_CHARS} characters without control characters"),
    )
}

pub(crate) fn shutting_down() -> ApiError {
    failure(
        StatusCode::SERVICE_UNAVAILABLE,
        LobbyErrorCode::Unavailable,
        "the server is shutting down",
    )
}

impl From<ClaimError> for ApiError {
    fn from(error: ClaimError) -> ApiError {
        match error {
            // An unknown game and an invite game reached by its id are the same answer.
            ClaimError::NotFound => ApiError::not_found(),
            ClaimError::Full => failure(
                StatusCode::CONFLICT,
                LobbyErrorCode::Full,
                "every seat of that game is taken",
            ),
            ClaimError::Started => failure(
                StatusCode::CONFLICT,
                LobbyErrorCode::Started,
                "that game has already started",
            ),
            ClaimError::BadName => invalid_name(),
            ClaimError::Record(_) => {
                tracing::error!(%error, "a seat could not be claimed");
                failure(
                    StatusCode::SERVICE_UNAVAILABLE,
                    LobbyErrorCode::Unavailable,
                    "the seat could not be saved; try again later",
                )
            }
            ClaimError::Random(_) => {
                tracing::error!(%error, "a seat could not be claimed");
                failure(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    LobbyErrorCode::Internal,
                    "the seat could not be claimed",
                )
            }
        }
    }
}

impl From<TableError> for ApiError {
    fn from(error: TableError) -> ApiError {
        match error {
            TableError::NotFound => ApiError::not_found(),
            TableError::NotAllowed => forbidden("only the host can do that"),
            TableError::NotClaimed => failure(
                StatusCode::CONFLICT,
                LobbyErrorCode::NotClaimed,
                "that seat was made with the game, not taken through the game browser or a code",
            ),
            TableError::Taken => failure(
                StatusCode::CONFLICT,
                LobbyErrorCode::Full,
                "that seat is taken",
            ),
            TableError::Random(_) => ApiError::internal(),
            TableError::Started => failure(
                StatusCode::CONFLICT,
                LobbyErrorCode::Started,
                "that game has already started",
            ),
            TableError::Ready => ApiError::new(
                StatusCode::CONFLICT,
                DeckChoiceErrorCode::SeatReady.as_str(),
                "the seat is ready; take Ready back to change its deck",
            ),
            TableError::Teams(teams) => ApiError::from(teams),
            TableError::Fixed => ApiError::new(
                StatusCode::CONFLICT,
                "deck_fixed",
                "this game goes on with the decks and teams it has",
            ),
            TableError::Record(_) => {
                tracing::error!(%error, "a change to a table could not be saved");
                failure(
                    StatusCode::SERVICE_UNAVAILABLE,
                    LobbyErrorCode::Unavailable,
                    "the change could not be saved; try again later",
                )
            }
        }
    }
}

fn forbidden(message: &str) -> ApiError {
    failure(StatusCode::FORBIDDEN, LobbyErrorCode::Forbidden, message)
}

/// A game id from a path; a malformed one is a `404`, like an unknown game.
pub(crate) fn game_of(path: Result<Path<String>, PathRejection>) -> Result<GameId, ApiError> {
    let Path(id) = path.map_err(|_| ApiError::not_found())?;
    id.parse().map_err(|_| ApiError::not_found())
}

// --- the listing ---------------------------------------------------------------------------

/// `GET /api/lobbies`: the public games still in their lobby, then, for a signed-in visitor, the running games (to
/// watch), each newest first, at most 50 of each. A guest, who may not watch, never sees who plays a running game.
///
/// The `ETag` is a digest of what the rows say apart from their age, so a poll that finds
/// nothing new gets a `304` however long the games have been waiting.
pub(crate) async fn list(
    State(app): State<AppState>,
    request: Request,
) -> Result<Response, ApiError> {
    if app.stopping() {
        return Err(failure(
            StatusCode::SERVICE_UNAVAILABLE,
            LobbyErrorCode::LobbiesUnavailable,
            "the server is shutting down",
        ));
    }
    let address = client_address(&request, app.config().auth.trusted_proxies);
    app.registry()
        .admit_listing(address, Instant::now())
        .map_err(|blocked| {
            turned_away(
                blocked,
                LobbyErrorCode::RateLimited,
                "requests for the list",
            )
        })?;
    let mut listed = app.registry().lobbies().await;
    // A session that cannot be read counts as a guest's: the list is still given, without the running games.
    let me = app
        .auth()
        .session_user(request.headers())
        .await
        .ok()
        .flatten()
        .map(|user| user.id);
    if me.is_some() {
        listed.extend(app.registry().running().await);
    }
    let tag = listing_tag(&listed, me);
    let Ok(header) = HeaderValue::from_str(&tag) else {
        return Err(failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            LobbyErrorCode::Internal,
            "the list could not be made",
        ));
    };
    if tag_matches(request.headers(), &tag) {
        return Ok((StatusCode::NOT_MODIFIED, [(ETAG, header)]).into_response());
    }
    let games = listed.into_iter().map(|game| view(game, me)).collect();
    Ok((
        [(ETAG, header), (VARY, HeaderValue::from_static("cookie"))],
        Json(LobbyList { games }),
    )
        .into_response())
}

/// A listed game as the wire shows it to the visitor `me` (none for a guest).
fn view(game: ListedGame, me: Option<UserId>) -> LobbyGame {
    let seated = seated(&game, me);
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    LobbyGame {
        game: game.game.to_string(),
        host: game.host,
        format: game.format.as_str().to_owned(),
        house_rules: Some(game.house_rules).filter(|rules| !rules.is_empty()),
        manual_play: game.manual_play,
        filled: count(game.filled),
        total: count(game.total),
        created_at: game.created_at,
        age_secs: game.age.as_secs(),
        running: game.running,
        commanders: game.commanders,
        seated,
    }
}

/// Whether the account `me` holds a seat of `game`; never for a guest.
fn seated(game: &ListedGame, me: Option<UserId>) -> bool {
    me.is_some_and(|me| game.holders.contains(&me))
}

/// The strong validator of a listing as the visitor `me` sees it: a digest of every row but its age,
/// which changes with every second, and of whether `me` sits in it. Fields are length-prefixed so that
/// neighbours cannot run into each other.
fn listing_tag(listed: &[ListedGame], me: Option<UserId>) -> String {
    let mut hash = Sha256::new();
    for game in listed {
        let manual = if game.manual_play { "1" } else { "0" };
        let running = if game.running { "1" } else { "0" };
        let seated = if seated(game, me) { "1" } else { "0" };
        let filled = game.filled.to_string();
        let total = game.total.to_string();
        let id = game.game.to_string();
        // A rule set is plain data that always serializes; the empty text only stands for a failure that cannot occur.
        let rules = serde_json::to_string(&game.house_rules).unwrap_or_default();
        let commanders = serde_json::to_string(&game.commanders).unwrap_or_default();
        let parts = [
            id.as_str(),
            &game.host,
            game.format.as_str(),
            &rules,
            manual,
            &filled,
            &total,
            &game.created_at,
            running,
            &commanders,
            seated,
        ];
        for part in parts {
            hash.update(u64::try_from(part.len()).unwrap_or(u64::MAX).to_be_bytes());
            hash.update(part.as_bytes());
        }
    }
    let digest = hash.finalize();
    let mut tag = String::with_capacity(2 + 2 * TAG_BYTES);
    tag.push('"');
    for byte in &digest[..TAG_BYTES] {
        // Writing to a `String` cannot fail.
        let _ = write!(tag, "{byte:02x}");
    }
    tag.push('"');
    tag
}

/// Whether `If-None-Match` names `tag`. The comparison is the weak one a `GET` uses, `*` matches
/// any listing, and a list of tags matches when any one does.
pub(crate) fn tag_matches(headers: &HeaderMap, tag: &str) -> bool {
    headers
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .any(|candidate| {
            candidate == "*" || candidate.strip_prefix("W/").unwrap_or(candidate) == tag
        })
}

// --- joining -------------------------------------------------------------------------------

/// `POST /api/games/{id}/join`: takes a seat of a public game in its lobby.
pub(crate) async fn join_game(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Json<Joined>, ApiError> {
    let id = game_of(path)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let headers = request.headers().clone();
    let body = read_json::<JoinRequest>(request).await?;
    let claim = visitor(&app, &headers, body.name).await?;
    // Before the game is looked at, so a refused deck says nothing about the game.
    let deck = brought(&app, &headers, body.deck.as_deref()).await?;
    let seated = app
        .registry()
        .claim_with(id, Entrance::Listing, claim, deck)
        .await?;
    Ok(joined(seated))
}

/// The deck a joining visitor brings, if they name one.
async fn brought(
    app: &AppState,
    headers: &HeaderMap,
    id: Option<&str>,
) -> Result<Option<ChosenDeck>, ApiError> {
    match id {
        Some(id) => deck_choice::resolve(app, headers, id)
            .await
            .map(Some)
            .map_err(Refused::into_error),
        None => Ok(None),
    }
}

/// `POST /api/join/look`: the game a join code names, in its lobby or running, without a seat taken, so the page of a
/// link says who invites before it asks for a name. A wrong code counts as one does in [`join_by_code`], and a game that
/// is over answers as an unknown one. The code travels in the body, which no log keeps.
pub(crate) async fn look_by_code(
    State(app): State<AppState>,
    request: Request,
) -> Result<Json<LobbyGame>, ApiError> {
    if app.stopping() {
        return Err(shutting_down());
    }
    let address = client_address(&request, app.config().auth.trusted_proxies);
    let me = app
        .auth()
        .session_user(request.headers())
        .await
        .ok()
        .flatten()
        .map(|user| user.id);
    let body = read_json::<LookCodeRequest>(request).await?;
    let found = app
        .registry()
        .find_by_code(&body.code, address, Instant::now())
        .map_err(|blocked| turned_away(blocked, LobbyErrorCode::TooManyAttempts, "wrong codes"))?;
    let id = found.ok_or_else(ApiError::not_found)?;
    let game = app.registry().invited_to(id).await;
    game.map(|game| Json(view(game, me)))
        .ok_or_else(ApiError::not_found)
}

/// `POST /api/join`: takes a seat of the game a join code names, public or not. A game that has
/// started is named in the refusal, so that the page can offer to watch it.
pub(crate) async fn join_by_code(
    State(app): State<AppState>,
    request: Request,
) -> Result<Json<Joined>, ApiError> {
    if app.stopping() {
        return Err(shutting_down());
    }
    let address = client_address(&request, app.config().auth.trusted_proxies);
    let headers = request.headers().clone();
    let body = read_json::<JoinCodeRequest>(request).await?;
    // The name is judged first: a visitor must not be able to tell a right code from a wrong one
    // by whether the name was asked for.
    let claim = visitor(&app, &headers, body.name).await?;
    let deck = brought(&app, &headers, body.deck.as_deref()).await?;
    let found = app
        .registry()
        .find_by_code(&body.code, address, Instant::now())
        .map_err(|blocked| turned_away(blocked, LobbyErrorCode::TooManyAttempts, "wrong codes"))?;
    let id = found.ok_or_else(ApiError::not_found)?;
    let seated = app
        .registry()
        .claim_with(id, Entrance::Code, claim, deck)
        .await
        .map_err(|error| {
            let started = matches!(error, ClaimError::Started);
            let refusal = ApiError::from(error);
            // Whoever has the code may know the game it names, and watch it (`StartedBody`).
            if started {
                refusal.with_field("game", json!(id.to_string()))
            } else {
                refusal
            }
        })?;
    Ok(joined(seated))
}

/// Who is joining and what the table calls them. A signed-in visitor is bound to the account and
/// is named after it unless they say otherwise; a guest must give a name.
async fn visitor(
    app: &AppState,
    headers: &HeaderMap,
    name: Option<String>,
) -> Result<SeatClaim, ApiError> {
    let user = app.auth().session_user(headers).await?;
    let name = match (name, &user) {
        (Some(name), _) => checked_name(&name)?,
        (None, Some(user)) => user.username.clone(),
        (None, None) => return Err(invalid_name()),
    };
    Ok(SeatClaim {
        name,
        user: user.map(|user| user.id),
    })
}

/// A name the table may show: 1 to 32 characters once trimmed, without control characters or
/// invisible marks.
fn checked_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    let length = name.chars().count();
    if length == 0 || length > MAX_NAME_CHARS || name.chars().any(is_unsafe_in_names) {
        return Err(invalid_name());
    }
    Ok(name.to_owned())
}

fn joined(seated: Seated) -> Json<Joined> {
    Json(Joined {
        game: seated.game.to_string(),
        seat: seated.seat,
        token: seated.token.map(|token| token.expose().to_owned()),
    })
}

// --- a seat's holder and the host ----------------------------------------------------------

/// The seat the request holds in `game`: by the bearer token if there is one, else by the
/// session. A token or session that opens no seat of the game is a `404`, the answer for a game
/// that does not exist, so a stranger learns nothing about it.
async fn holder(app: &AppState, headers: &HeaderMap, game: GameId) -> Result<PlayerId, ApiError> {
    let access = if let Some(token) = bearer(headers) {
        app.registry().authenticate(game, token)
    } else {
        let user = app.auth().require_user(headers).await?;
        app.registry().authenticate_user(game, user.id)
    };
    access
        .map(|access| access.seat)
        .ok_or_else(ApiError::not_found)
}

/// [`holder`] for what only the host may do. A tournament match has no player host, so its seat 0 asks as any other
/// seat would; a database that cannot say is a 503.
async fn as_host(app: &AppState, headers: &HeaderMap, game: GameId) -> Result<PlayerId, ApiError> {
    let seat = holder(app, headers, game).await?;
    if app.registry().host_of(game) != Some(seat) {
        return Ok(seat);
    }
    let Some(tournaments) = app.tournaments() else {
        return Ok(seat);
    };
    match tournaments.is_match_game(game).await {
        Ok(false) => Ok(seat),
        Ok(true) => Err(forbidden(
            "a tournament game has no host; its organiser runs the match",
        )),
        Err(error) => {
            tracing::error!(%error, %game, "could not tell whether a game is a tournament match");
            Err(ApiError::unavailable())
        }
    }
}
/// The token of an `Authorization: Bearer` header. Another scheme (a proxy's basic auth) is not
/// a seat token and is left alone.
pub(crate) fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// `POST /api/games/{id}/leave`: the seat's holder gives it back before the game starts.
pub(crate) async fn leave(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let game = game_of(path)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let seat = holder(&app, &headers, game).await?;
    app.registry().release(game, seat, seat).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/games/{id}/seats/{n}/release`: the host removes the player in seat `n` before the
/// game starts.
pub(crate) async fn release(
    State(app): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let Path((game, seat)) = path.map_err(|_| ApiError::not_found())?;
    let game: GameId = game.parse().map_err(|_| ApiError::not_found())?;
    let seat = seat_number(&seat).ok_or_else(ApiError::not_found)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let by = as_host(&app, &headers, game).await?;
    if app.registry().host_of(game) != Some(by) {
        return Err(forbidden("only the host can remove a player"));
    }
    app.registry().release(game, seat, by).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/games/{id}/seats/{n}/bot`: the host gives the open seat `n` to a bot before the game starts.
pub(crate) async fn fill_with_bot(
    State(app): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    let Path((game, seat)) = path.map_err(|_| ApiError::not_found())?;
    let game: GameId = game.parse().map_err(|_| ApiError::not_found())?;
    let seat = seat_number(&seat).ok_or_else(ApiError::not_found)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let headers = request.headers().clone();
    let body = read_json::<FillWithBot>(request).await?;
    let by = as_host(&app, &headers, game).await?;
    let format = app
        .registry()
        .describe(game)
        .await
        .map_or(FormatKind::Normal, |found| found.format);
    let seed = crate::random_deck::seed_for(&game.to_string(), seat.index());
    let deck = deck_choice::resolve_for(&app, &headers, &body.deck, format, seed)
        .await
        .map_err(Refused::into_error)?;
    let level = crate::bots::BotLevel::default();
    app.registry()
        .fill_with_bot(game, seat, by, level, deck)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A seat number in a path: plain digits with no leading zero that fit a seat index. Whether the game
/// has that seat is for the registry to say.
fn seat_number(text: &str) -> Option<PlayerId> {
    let plain = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text.len() == 1 || !text.starts_with('0'));
    let number: usize = text.parse().ok().filter(|_| plain)?;
    Some(PlayerId::from_index(number))
}

/// `PUT /api/games/{id}/seats/{n}/deck`: the holder of seat `n` chooses the deck it plays, until
/// the seat is ready. Answers what the table now knows of the deck.
pub(crate) async fn choose_deck(
    State(app): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    request: Request,
) -> Result<Json<SeatDeck>, ApiError> {
    let Path((game, seat)) = path.map_err(|_| ApiError::not_found())?;
    let game: GameId = game.parse().map_err(|_| ApiError::not_found())?;
    let seat = seat_number(&seat).ok_or_else(ApiError::not_found)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let headers = request.headers().clone();
    let body = read_json::<ChooseDeck>(request).await?;
    let by = holder(&app, &headers, game).await?;
    if by != seat {
        return Err(forbidden("only the holder of a seat chooses its deck"));
    }
    // Only the holder gets this far, so the answer to a deck that is not theirs tells nothing to a
    // stranger.
    let format = app
        .registry()
        .describe(game)
        .await
        .map_or(FormatKind::Normal, |found| found.format);
    let seed = crate::random_deck::seed_for(&game.to_string(), seat.index());
    let deck = deck_choice::resolve_for(&app, &headers, &body.deck, format, seed)
        .await
        .map_err(Refused::into_error)?;
    // Reading a deck takes time, in which the host may have given the seat to somebody else.
    if holder(&app, &headers, game).await? != by {
        return Err(ApiError::not_found());
    }
    let note = app.registry().choose_deck(game, seat, by, deck).await?;
    Ok(Json(note))
}

/// `GET /api/games/{id}/invites`: the join code and the seat links, for the host alone and only before the game starts.
/// They are secrets: never logged, never in another answer.
pub(crate) async fn invites(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Json<HostInvites>, ApiError> {
    let game = game_of(path)?;
    let by = as_host(&app, &headers, game).await?;
    let (code, links) = app.registry().invites(game, by).await?;
    let code = code.map(|code| code.expose().to_owned());
    let seats = links
        .into_iter()
        .map(|link| HostInvite {
            seat: link.seat,
            name: link.name,
            token: link.token.expose().to_owned(),
        })
        .collect();
    Ok(Json(HostInvites { code, seats }))
}

/// `PATCH /api/games/{id}`: the host lists the game or hides it again before it starts.
pub(crate) async fn set_visibility(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Json<VisibilityBody>, ApiError> {
    let game = game_of(path)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let headers = request.headers().clone();
    let body = read_json::<VisibilityBody>(request).await?;
    let by = as_host(&app, &headers, game).await?;
    app.registry()
        .set_visibility(game, by, body.visibility)
        .await?;
    Ok(Json(body))
}

/// `PUT /api/games/{id}/teams`: the host sets the teams before the start; every seat takes Ready back.
pub(crate) async fn set_teams(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Json<TeamsBody>, ApiError> {
    let game = game_of(path)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let headers = request.headers().clone();
    let body = read_json::<TeamsBody>(request).await?;
    let by = as_host(&app, &headers, game).await?;
    app.registry()
        .set_teams(game, by, body.teams.clone())
        .await?;
    Ok(Json(body))
}

/// `PUT /api/games/{id}/seats/{n}/team`: puts seat `n` on a team before the start, the host for any seat and a player
/// for their own. Answers the teams now in force; every Ready is taken back.
pub(crate) async fn set_seat_team(
    State(app): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    request: Request,
) -> Result<Json<TeamsBody>, ApiError> {
    let Path((game, seat)) = path.map_err(|_| ApiError::not_found())?;
    let game: GameId = game.parse().map_err(|_| ApiError::not_found())?;
    let seat = seat_number(&seat).ok_or_else(ApiError::not_found)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let headers = request.headers().clone();
    let body = read_json::<SeatTeamBody>(request).await?;
    let by = if holder(&app, &headers, game).await? == seat {
        seat
    } else {
        as_host(&app, &headers, game).await?
    };
    let teams = app
        .registry()
        .set_seat_team(game, by, seat, body.team)
        .await?;
    Ok(Json(TeamsBody { teams: Some(teams) }))
}

/// `DELETE /api/games/{id}`: the host closes a game that is still in its lobby. Its sockets are
/// closed with 4002 and it leaves the listing at once.
pub(crate) async fn close(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let game = game_of(path)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let by = as_host(&app, &headers, game).await?;
    app.registry().close(game, by).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    //! Goal: the small rules that decide what a game browser request means are exact: which text is a seat number, which header is a seat token, which `If-None-Match` names a listing, what the listing's tag does and does not depend on, and which names a table may show.
    use std::time::Duration;

    use axum::http::HeaderValue;
    use rstest::rstest;
    use uuid::Uuid;

    use super::*;
    use crate::recipe::FormatKind;
    use mtg_core::house::HouseRules;

    #[rstest]
    #[case("0", Some(0))]
    #[case("1", Some(1))]
    #[case("9", Some(9))]
    #[case("10", Some(10))]
    #[case("11", Some(11))]
    #[case("12", Some(12))]
    #[case("63", Some(63))]
    #[case("99", Some(99))]
    #[case("1000", Some(1000))]
    #[case("99999999999999999999999", None)]
    #[case("00", None)]
    #[case("01", None)]
    #[case("001", None)]
    #[case("+1", None)]
    #[case("-1", None)]
    #[case("1.5", None)]
    #[case(" 1", None)]
    #[case("1 ", None)]
    #[case("", None)]
    #[case("one", None)]
    #[case("１", None)]
    fn a_seat_number_is_plain_digits_with_no_leading_zero(
        #[case] text: &str,
        #[case] seat: Option<usize>,
    ) {
        assert_eq!(seat_number(text), seat.map(PlayerId::from_index));
    }

    fn with(name: &'static str, value: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.append(
            axum::http::HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
        headers
    }

    #[rstest]
    #[case::bearer("Bearer abc", Some("abc"))]
    #[case::any_case("bEARer abc", Some("abc"))]
    #[case::padded("Bearer   abc  ", Some("abc"))]
    #[case::no_token("Bearer", None)]
    #[case::empty_token("Bearer ", Some(""))]
    #[case::basic("Basic dXNlcjpwYXNz", None)]
    #[case::digest("Digest abc", None)]
    #[case::a_bare_token("abc", None)]
    #[case::no_space("Bearerabc", None)]
    #[case::empty("", None)]
    fn only_a_bearer_header_carries_a_seat_token(
        #[case] value: &'static str,
        #[case] token: Option<&str>,
    ) {
        assert_eq!(bearer(&with("authorization", value)), token);
    }

    #[test]
    fn a_request_without_an_authorization_header_has_no_token() {
        assert_eq!(bearer(&HeaderMap::new()), None);
    }

    const TAG: &str = "\"0123456789abcdef0123456789abcdef\"";

    #[rstest]
    #[case::the_tag(TAG, true)]
    #[case::weak("W/\"0123456789abcdef0123456789abcdef\"", true)]
    #[case::any("*", true)]
    #[case::in_a_list("\"x\", \"0123456789abcdef0123456789abcdef\"", true)]
    #[case::in_a_list_without_spaces("\"x\",\"0123456789abcdef0123456789abcdef\",\"y\"", true)]
    #[case::weak_in_a_list("\"x\", W/\"0123456789abcdef0123456789abcdef\"", true)]
    #[case::padded("  \"0123456789abcdef0123456789abcdef\"  ", true)]
    #[case::another("\"fedcba9876543210fedcba9876543210\"", false)]
    #[case::unquoted("0123456789abcdef0123456789abcdef", false)]
    #[case::a_prefix("\"0123456789abcdef\"", false)]
    #[case::lower_case_weak("w/\"0123456789abcdef0123456789abcdef\"", false)]
    #[case::empty("", false)]
    #[case::only_commas(",,", false)]
    fn if_none_match_names_the_listing_as_a_get_reads_it(
        #[case] value: &'static str,
        #[case] matched: bool,
    ) {
        assert_eq!(tag_matches(&with("if-none-match", value), TAG), matched);
    }

    #[test]
    fn several_if_none_match_headers_are_read_together() {
        let mut headers = with("if-none-match", "\"x\"");
        headers.append(IF_NONE_MATCH, HeaderValue::from_static(TAG));
        assert!(tag_matches(&headers, TAG));
        assert!(!tag_matches(&HeaderMap::new(), TAG));
    }

    fn game(host: &str, filled: usize) -> ListedGame {
        ListedGame {
            game: GameId(Uuid::from_u128(7)),
            host: host.to_owned(),
            format: FormatKind::Normal,
            house_rules: HouseRules::default(),
            manual_play: false,
            filled,
            total: 4,
            created_at: "2026-10-19T12:30:00Z".to_owned(),
            age: Duration::from_secs(5),
            running: false,
            commanders: Vec::new(),
            holders: Vec::new(),
        }
    }

    #[test]
    fn the_tag_is_a_quoted_128_bit_hex_digest() {
        let tag = listing_tag(&[game("Ann", 1)], None);
        assert_eq!(tag.len(), 34);
        assert!(tag.starts_with('"') && tag.ends_with('"'));
        assert!(
            tag[1..33]
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        // The empty list has a tag too.
        assert_ne!(listing_tag(&[], None), tag);
        assert_eq!(listing_tag(&[], None), listing_tag(&[], None));
    }

    #[test]
    fn the_tag_follows_every_field_of_a_row_except_its_age() {
        let base = game("Ann", 1);
        let tag = listing_tag(std::slice::from_ref(&base), None);
        let older = ListedGame {
            age: Duration::from_mins(50),
            ..base.clone()
        };
        assert_eq!(
            listing_tag(&[older], None),
            tag,
            "age must not move the tag"
        );

        let changes = [
            ListedGame {
                game: GameId(Uuid::from_u128(8)),
                ..base.clone()
            },
            ListedGame {
                host: "Bo".to_owned(),
                ..base.clone()
            },
            ListedGame {
                filled: 2,
                ..base.clone()
            },
            ListedGame {
                total: 5,
                ..base.clone()
            },
            ListedGame {
                manual_play: true,
                ..base.clone()
            },
            ListedGame {
                created_at: "2026-10-19T12:30:01Z".to_owned(),
                ..base.clone()
            },
            ListedGame {
                commanders: vec![mtg_protocol::rest::LobbyCommander {
                    seat: PlayerId(1),
                    name: "Atraxa, Praetors' Voice".to_owned(),
                    identity: None,
                }],
                ..base.clone()
            },
        ];
        for changed in changes {
            assert_ne!(
                listing_tag(std::slice::from_ref(&changed), None),
                tag,
                "{changed:?}"
            );
        }
    }

    #[test]
    fn the_tag_and_the_row_follow_whether_the_visitor_sits_in_the_game() {
        let (ann, bo) = (UserId(Uuid::from_u128(1)), UserId(Uuid::from_u128(2)));
        let row = ListedGame {
            holders: vec![ann],
            ..game("Ann", 4)
        };
        let rows = std::slice::from_ref(&row);
        assert_eq!(listing_tag(rows, Some(bo)), listing_tag(rows, None));
        assert_ne!(listing_tag(rows, Some(ann)), listing_tag(rows, None));
        assert!(view(row.clone(), Some(ann)).seated);
        assert!(!view(row.clone(), Some(bo)).seated);
        assert!(!view(row, None).seated);
    }

    #[test]
    fn the_tag_follows_the_order_and_the_number_of_rows() {
        let (ann, bo) = (game("Ann", 1), game("Bo", 2));
        let tags = [
            listing_tag(&[ann.clone(), bo.clone()], None),
            listing_tag(&[bo.clone(), ann.clone()], None),
            listing_tag(std::slice::from_ref(&ann), None),
            listing_tag(&[ann.clone(), ann], None),
            listing_tag(&[bo], None),
        ];
        let distinct: std::collections::HashSet<&String> = tags.iter().collect();
        assert_eq!(distinct.len(), tags.len());
    }

    #[test]
    fn neighbouring_fields_cannot_run_into_each_other() {
        // "Ann" + "1" and "Ann1" + "" would hash alike without a length in front of each field.
        let one = ListedGame {
            host: "Ann".to_owned(),
            created_at: "1x".to_owned(),
            ..game("", 1)
        };
        let other = ListedGame {
            host: "Ann1".to_owned(),
            created_at: "x".to_owned(),
            ..game("", 1)
        };
        assert_ne!(listing_tag(&[one], None), listing_tag(&[other], None));
    }

    #[rstest]
    #[case::plain("Bo", Some("Bo"))]
    #[case::trimmed("  Bo\t", Some("Bo"))]
    #[case::one_character("B", Some("B"))]
    #[case::the_longest(
        "nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn",
        Some("nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn")
    )]
    #[case::counted_in_characters(
        "éééééééééééééééééééééééééééééééé",
        Some("éééééééééééééééééééééééééééééééé")
    )]
    #[case::too_long("nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn", None)]
    #[case::empty("", None)]
    #[case::blank(" \t\n", None)]
    #[case::newline_inside("A\nB", None)]
    #[case::nul("A\0B", None)]
    #[case::bidi_override("A\u{202e}B", None)]
    #[case::zero_width("A\u{200b}B", None)]
    fn a_name_is_trimmed_and_judged_by_its_characters(
        #[case] given: &str,
        #[case] shown: Option<&str>,
    ) {
        let checked = checked_name(given).ok();
        assert_eq!(checked.as_deref(), shown);
    }
}
