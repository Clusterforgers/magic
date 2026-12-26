//! `GET /api/stats/*`, signed in and limited per account. An account reads its own statistics and those of the accounts it
//! finished a game with that show theirs; every other account is 404 like one that does not exist, so nothing tells who
//! hides or who is here at all.

use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, Request, State};
use axum::http::header::RETRY_AFTER;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use mtg_protocol::rest::{
    AuthErrorCode, BestMoments, CircleStats, DeckErrorCode, GameStats, LobbyErrorCode, PlayerStats,
    StatsBetween, StatsCircle, StatsGames, StatsSharing,
};
use mtg_stats::{Played, Seat};
use serde::Deserialize;
use uuid::Uuid;

use super::store::{Account, CountedGame, Standing};
use super::{MAX_KEPT, Stats};
use crate::api::{ApiError, read_json};
use crate::auth::client_address;
use crate::cards::off_runtime;
use crate::game_id::GameId;
use crate::lobbies::{bearer, turned_away};
use crate::records::RecordError;
use crate::registry::Holder;
use crate::secret::{TokenDigest, looks_like_token};
use crate::server::AppState;
use crate::user_id::UserId;

/// When to ask again for a game that is over and not counted yet.
const ASK_AGAIN: Duration = Duration::from_secs(2);

/// How many moments a player's page shows.
const BEST_MOMENTS: usize = 6;

/// Who asks and whom it may see.
struct Reader<'a> {
    stats: &'a Stats,
    id: UserId,
    name: String,
    visible: Vec<Account>,
}

fn failed(error: &dyn std::fmt::Display) -> ApiError {
    tracing::error!(%error, "the statistics could not be read");
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        AuthErrorCode::Unavailable.as_str(),
        "the statistics are not available right now; try again later",
    )
}

fn no_database() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        DeckErrorCode::CardsUnavailable.as_str(),
        "this server runs without a database, so it keeps no statistics",
    )
}

/// The statistics and the signed-in account, its request counted: 503 without a database, then 401, then 429.
async fn admitted<'a>(
    app: &'a AppState,
    headers: &HeaderMap,
) -> Result<(&'a Stats, UserId, String), ApiError> {
    let stats = app.stats().ok_or_else(no_database)?;
    let user = app.auth().require_user(headers).await?;
    app.auth().admit_stats(user.id)?;
    Ok((stats, user.id, user.username))
}

impl<'a> Reader<'a> {
    async fn new(app: &'a AppState, headers: &HeaderMap) -> Result<Reader<'a>, ApiError> {
        let (stats, id, name) = admitted(app, headers).await?;
        let visible = stats
            .store
            .visible_to(id)
            .await
            .map_err(|error| failed(&error))?;
        Ok(Reader {
            stats,
            id,
            name,
            visible,
        })
    }

    /// The account of that username, in any case, when the reader may see it.
    fn sees(&self, name: &str) -> Result<&Account, ApiError> {
        self.visible
            .iter()
            .find(|account| account.name.eq_ignore_ascii_case(name))
            .ok_or_else(ApiError::not_found)
    }

    fn names(&self) -> BTreeSet<String> {
        self.visible
            .iter()
            .map(|account| account.name.clone())
            .collect()
    }

    /// The counted games of `users`, oldest first, with the usernames the reader may see.
    async fn played(&self, users: &[Uuid]) -> Result<Vec<Played>, ApiError> {
        let games = self
            .stats
            .store
            .games_of(users, None)
            .await
            .map_err(|error| failed(&error))?;
        let names: HashMap<Uuid, &str> = self
            .visible
            .iter()
            .map(|account| (account.id, account.name.as_str()))
            .collect();
        self.stats
            .with_facts(games, &names)
            .await
            .map_err(|error| failed(&error))
    }
}

impl Stats {
    /// `games` with their facts, those not in memory read from the database.
    async fn with_facts(
        &self,
        games: Vec<CountedGame>,
        names: &HashMap<Uuid, &str>,
    ) -> Result<Vec<Played>, RecordError> {
        let missing: Vec<GameId> = {
            let kept = self.kept();
            games
                .iter()
                .map(|game| game.id)
                .filter(|id| !kept.contains_key(id))
                .collect()
        };
        if !missing.is_empty() {
            let read = self.store.facts_of(&missing).await?;
            let mut kept = self.kept();
            if kept.len() + read.len() > MAX_KEPT {
                kept.clear();
            }
            kept.extend(read.into_iter().map(|(id, facts)| (id, Arc::new(facts))));
        }
        let kept = self.kept();
        Ok(games
            .into_iter()
            .filter_map(|game| {
                Some(Played {
                    facts: Arc::clone(kept.get(&game.id)?),
                    id: game.id.to_string(),
                    date: game.date,
                    kind: game.kind,
                    seats: game
                        .seats
                        .into_iter()
                        .map(|seat| Seat {
                            name: seat.name,
                            user: seat
                                .user
                                .and_then(|user| names.get(&user))
                                .map(|name| (*name).to_owned()),
                            bot: seat.bot,
                            deck: seat.deck,
                            deck_public: seat.deck_public,
                        })
                        .collect(),
                })
            })
            .collect())
    }
}

/// `GET /api/stats/players`: the reader, the accounts it may see, and the records among them.
pub(crate) async fn circle(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<StatsCircle>, ApiError> {
    let reader = Reader::new(&app, &headers).await?;
    let sharing = reader
        .stats
        .store
        .shares(reader.id)
        .await
        .map_err(|error| failed(&error))?;
    let users: Vec<Uuid> = reader.visible.iter().map(|account| account.id).collect();
    let games = reader.played(&users).await?;
    let (name, visible) = (reader.name.clone(), reader.names());
    off_runtime(move || Json(mtg_stats::circle(&name, sharing, &visible, &games)))
        .await
        .map_err(|error| failed(&error))
}

/// `GET /api/stats/circle`: the circle with the numbers of each of its players in games between people, in one answer.
pub(crate) async fn everybody(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<CircleStats>, ApiError> {
    let reader = Reader::new(&app, &headers).await?;
    let store = &reader.stats.store;
    let sharing = store
        .shares(reader.id)
        .await
        .map_err(|error| failed(&error))?;
    let users: Vec<Uuid> = reader.visible.iter().map(|account| account.id).collect();
    let mut waiting = store
        .waiting(&users)
        .await
        .map_err(|error| failed(&error))?;
    let waiting: HashMap<String, u32> = reader
        .visible
        .iter()
        .filter_map(|account| {
            let games = waiting.remove(&account.id)?.remove(&StatsGames::People)?;
            Some((account.name.clone(), games))
        })
        .collect();
    let games = reader.played(&users).await?;
    let (name, visible) = (reader.name.clone(), reader.names());
    off_runtime(move || {
        let circle = mtg_stats::circle(&name, sharing, &visible, &games);
        let players = circle
            .players
            .iter()
            .map(|player| {
                mtg_stats::player_stats(
                    &player.user,
                    StatsGames::People,
                    &name,
                    &visible,
                    &games,
                    waiting.get(&player.user).copied().unwrap_or(0),
                )
            })
            .collect();
        Json(CircleStats { circle, players })
    })
    .await
    .map_err(|error| failed(&error))
}

/// The query of `GET /api/stats/players/{user}`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WhichGames {
    /// The kind of games told; those between people when left out.
    games: Option<StatsGames>,
}

/// `GET /api/stats/players/{user}?games=people|bots|delves`: one player in one kind of games.
pub(crate) async fn player(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<WhichGames>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Json<PlayerStats>, ApiError> {
    let reader = Reader::new(&app, &headers).await?;
    let Query(which) =
        query.map_err(|_| ApiError::invalid("games is one of people, bots and delves"))?;
    let kind = which.games.unwrap_or(StatsGames::People);
    let Path(user) = path.map_err(|_| ApiError::not_found())?;
    let account = reader.sees(&user)?.clone();
    let waiting = reader
        .stats
        .store
        .waiting(&[account.id])
        .await
        .map_err(|error| failed(&error))?;
    let waiting = waiting
        .get(&account.id)
        .and_then(|games| games.get(&kind))
        .copied()
        .unwrap_or(0);
    // The player's own games and those the averages of the others are made of.
    let users: Vec<Uuid> = reader.visible.iter().map(|account| account.id).collect();
    let games = reader.played(&users).await?;
    let (name, visible) = (reader.name.clone(), reader.names());
    off_runtime(move || {
        Json(mtg_stats::player_stats(
            &account.name,
            kind,
            &name,
            &visible,
            &games,
            waiting,
        ))
    })
    .await
    .map_err(|error| failed(&error))
}

/// `GET /api/stats/players/{user}/moments`: the best moments of one account over its games of the kind asked for, by the
/// reader's sight as the account itself.
pub(crate) async fn moments(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<WhichGames>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Json<BestMoments>, ApiError> {
    let reader = Reader::new(&app, &headers).await?;
    let Query(which) =
        query.map_err(|_| ApiError::invalid("games is one of people, bots and delves"))?;
    let Path(user) = path.map_err(|_| ApiError::not_found())?;
    let account = reader.sees(&user)?;
    let moments = reader
        .stats
        .store
        .best_moments(
            account.id,
            which.games.unwrap_or(StatsGames::People),
            BEST_MOMENTS,
        )
        .await
        .map_err(|error| failed(&error))?;
    Ok(Json(BestMoments { moments }))
}

/// `GET /api/stats/between/{user}/{other}`: two accounts in the games between people they shared.
pub(crate) async fn between(
    State(app): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    headers: HeaderMap,
) -> Result<Json<StatsBetween>, ApiError> {
    let reader = Reader::new(&app, &headers).await?;
    let Path((one, other)) = path.map_err(|_| ApiError::not_found())?;
    let (one, other) = (reader.sees(&one)?, reader.sees(&other)?);
    if one == other {
        return Err(ApiError::invalid("name two different players"));
    }
    let games = reader.played(&[one.id]).await?;
    Ok(Json(mtg_stats::between(&one.name, &other.name, &games)))
}

/// `GET /api/stats/games/{id}`: every seat of a finished game the reader held a seat in, whom the session names or the
/// token of a seat (`Authorization: Bearer`): a guest reads its own seat and those that show their numbers. 404
/// `not_counted` with `Retry-After` while the game is over and its facts are not written yet.
pub(crate) async fn game(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Json<GameStats>, ApiError> {
    let id = path
        .ok()
        .and_then(|Path(id)| id.parse::<GameId>().ok())
        .ok_or_else(ApiError::not_found);
    if let Some(token) = bearer(request.headers()) {
        let token = looks_like_token(token).then(|| TokenDigest::of(token));
        let address = client_address(&request, app.config().auth.trusted_proxies);
        return of_a_guest(&app, id?, token, address).await;
    }
    let reader = Reader::new(&app, request.headers()).await?;
    let id = id?;
    counted(reader.stats, id, Some(reader.id)).await?;
    let wanted = id.to_string();
    let games = reader.played(&[reader.id.uuid()]).await?;
    let game = games
        .iter()
        .find(|game| game.id == wanted)
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(mtg_stats::game_stats(game, &reader.names(), None)))
}

/// What the holder of a seat's token is told of `game`; requests count per address as those for the lobbies do.
async fn of_a_guest(
    app: &AppState,
    game: GameId,
    token: Option<TokenDigest>,
    address: IpAddr,
) -> Result<Json<GameStats>, ApiError> {
    let stats = app.stats().ok_or_else(no_database)?;
    app.registry()
        .admit_listing(address, Instant::now())
        .map_err(|blocked| {
            turned_away(
                blocked,
                LobbyErrorCode::RateLimited,
                "requests for statistics",
            )
        })?;
    let holder = Holder::Token(token.ok_or_else(ApiError::not_found)?);
    let own = app.registry().seat_of(game, &holder).await?;
    counted(stats, game, None).await?;
    let accounts = stats
        .store
        .shown_at(game)
        .await
        .map_err(|error| failed(&error))?;
    let told = stats
        .store
        .games_of(&[], Some(game))
        .await
        .map_err(|error| failed(&error))?;
    let names: HashMap<Uuid, &str> = accounts
        .iter()
        .map(|account| (account.id, account.name.as_str()))
        .collect();
    let played = stats
        .with_facts(told, &names)
        .await
        .map_err(|error| failed(&error))?;
    let played = played.first().ok_or_else(ApiError::not_found)?;
    let visible = accounts
        .iter()
        .map(|account| account.name.clone())
        .collect();
    let told = mtg_stats::game_stats(played, &visible, Some(own.index()));
    Ok(Json(told))
}

/// Says why `game` has no numbers for `user`, or for anybody when nobody is named.
async fn counted(stats: &Stats, game: GameId, user: Option<UserId>) -> Result<(), ApiError> {
    let standing = stats
        .store
        .standing(game, user)
        .await
        .map_err(|error| failed(&error))?;
    match standing {
        Some(Standing::Counted) => Ok(()),
        Some(Standing::Waiting) => Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_counted",
            "the game is over and not counted yet; ask again in a moment",
        )
        .with_header(RETRY_AFTER, HeaderValue::from(ASK_AGAIN.as_secs()))),
        Some(Standing::Failed) | None => Err(ApiError::not_found()),
    }
}

/// `GET /api/stats/sharing`: whether the account shows its statistics to those it played with.
pub(crate) async fn sharing(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<StatsSharing>, ApiError> {
    let (stats, user, _) = admitted(&app, &headers).await?;
    let show = stats
        .store
        .shares(user)
        .await
        .map_err(|error| failed(&error))?;
    Ok(Json(StatsSharing { show }))
}

/// `PUT /api/stats/sharing`: sets it, from the next request of anybody on.
pub(crate) async fn set_sharing(
    State(app): State<AppState>,
    headers: HeaderMap,
    request: Request,
) -> Result<Json<StatsSharing>, ApiError> {
    let (stats, user, _) = admitted(&app, &headers).await?;
    let wanted: StatsSharing = read_json(request).await?;
    stats
        .store
        .set_shares(user, wanted.show)
        .await
        .map_err(|error| failed(&error))?;
    Ok(Json(wanted))
}
