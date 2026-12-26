//! Play on over HTTP (`docs/replays.md`, Play on): a player of a finished game asks from where its replay can be played on
//! (`GET /api/games/{id}/play-on`) and opens the game that does (`POST`). A stranger is told what an unknown game would be.

use std::time::Instant;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use mtg_protocol::rest::{LobbyErrorCode, NextGame, PlayOnOffer, PlayOnRequest, PlayOnSeat};

use crate::api::{ApiError, read_json};
use crate::auth::client_address;
use crate::bots::BotLevel;
use crate::lobbies::{failure, game_of, shutting_down, turned_away};
use crate::registry::{PlayOn, PlayOnError};
use crate::server::AppState;

impl From<PlayOnError> for ApiError {
    fn from(error: PlayOnError) -> ApiError {
        match error {
            PlayOnError::NotFound => ApiError::not_found(),
            PlayOnError::NotHere(why) => ApiError::new(StatusCode::CONFLICT, "not_from_here", why),
            PlayOnError::NoFriendSeat => ApiError::invalid(error.to_string()),
            PlayOnError::Create(error) => error.into(),
            PlayOnError::Unavailable(detail) => {
                tracing::error!(%detail, "a finished game could not be played on");
                failure(
                    StatusCode::SERVICE_UNAVAILABLE,
                    LobbyErrorCode::Unavailable,
                    "the game could not be read; try again later",
                )
            }
        }
    }
}

/// The word of a level on the wire.
fn word(level: BotLevel) -> String {
    // A unit variant always serializes to its name.
    serde_json::to_value(level)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// `GET /api/games/{id}/play-on`: from which steps of its replay the signed-in player may play the game on. The first
/// question about a game takes as long as its film did.
pub(crate) async fn offer(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Json<PlayOnOffer>, ApiError> {
    let game = game_of(path)?;
    let user = app.auth().require_user(&headers).await?;
    let offer = app.registry().play_on_offer(game, user.id).await?;
    Ok(Json(PlayOnOffer {
        seat: offer.seat,
        until: offer.until,
        why: offer.why,
        level: word(offer.level),
        seats: offer
            .seats
            .into_iter()
            .map(|seat| PlayOnSeat {
                seat: seat.seat,
                name: seat.name,
                bot: seat.bot,
                until: seat.until,
            })
            .collect(),
    }))
}

/// `POST /api/games/{id}/play-on`: opens a game that goes on after a step of the replay.
pub(crate) async fn open(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Json<NextGame>, ApiError> {
    let game = game_of(path)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let address = client_address(&request, app.config().auth.trusted_proxies);
    let user = app.auth().require_user(request.headers()).await?;
    app.registry()
        .admit_again(address, Instant::now())
        .map_err(|blocked| turned_away(blocked, LobbyErrorCode::RateLimited, "tables opened"))?;
    let body: PlayOnRequest = read_json(request).await?;
    let level: BotLevel = serde_json::from_value(body.level.into())
        .map_err(|_| ApiError::invalid("level is one of easy, normal, hard and very_hard"))?;
    let asked = PlayOn {
        step: body.step,
        friends: body.friends,
        level,
    };
    let (game, seat) = app.registry().play_on(game, user.id, &asked).await?;
    Ok(Json(NextGame {
        game: game.to_string(),
        seat,
        here: Vec::new(),
        started: false,
    }))
}
