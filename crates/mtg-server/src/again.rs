//! Play again over HTTP: a player of a finished game opens its table again (`POST /api/games/{id}/again`) or asks
//! whether somebody did (`GET /api/games/{id}/next`).
//!
//! A seat is named as everywhere: by its token (`Authorization: Bearer`) or by the session cookie. The new table takes
//! the same credential, so no answer here holds one, and a stranger is told what an unknown game would be.

use std::time::Instant;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use mtg_protocol::rest::{LobbyErrorCode, NextGame, NextGameBody};

use crate::api::ApiError;
use crate::auth::client_address;
use crate::lobbies::{bearer, failure, game_of, shutting_down, turned_away};
use crate::registry::{AgainError, Holder, NextTable};
use crate::secret::{TokenDigest, looks_like_token};
use crate::server::AppState;

impl From<AgainError> for ApiError {
    fn from(error: AgainError) -> ApiError {
        let conflict = |code, message: &str| failure(StatusCode::CONFLICT, code, message);
        match error {
            AgainError::NotFound => ApiError::not_found(),
            AgainError::NotOver => conflict(LobbyErrorCode::NotOver, "that game is not over yet"),
            AgainError::NotAgain => conflict(
                LobbyErrorCode::NotAgain,
                "a lesson, a Delves fight and a tournament match are not played again",
            ),
            AgainError::SeatGone => conflict(
                LobbyErrorCode::SeatGone,
                "the seat at the next table was given up; its host can hand out the link",
            ),
            AgainError::Create(error) => error.into(),
            AgainError::Record(_) => {
                tracing::error!(%error, "a finished game could not be read");
                failure(
                    StatusCode::SERVICE_UNAVAILABLE,
                    LobbyErrorCode::Unavailable,
                    "the game could not be read; try again later",
                )
            }
        }
    }
}

/// Whose seat the request is about: the bearer token's if there is one, else the session's. `None` for a text that is no
/// token and for a visitor who shows nothing.
async fn holder(app: &AppState, headers: &HeaderMap) -> Result<Option<Holder>, ApiError> {
    if let Some(token) = bearer(headers) {
        return Ok(looks_like_token(token).then(|| Holder::Token(TokenDigest::of(token))));
    }
    let user = app.auth().session_user(headers).await?;
    Ok(user.map(|user| Holder::Account(user.id)))
}

/// `GET /api/games/{id}/next`: the table a player of the game finds when it is played again, `null` while nobody opened
/// it and for everybody who holds no seat there; and the game its spectators may watch next, once that runs.
pub(crate) async fn next(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Json<NextGameBody>, ApiError> {
    let game = game_of(path)?;
    let holder = holder(&app, &headers).await?;
    let next = holder.and_then(|holder| app.registry().next_table(game, &holder));
    let watch = match (&next, holder) {
        (None, Some(Holder::Account(user))) => app.registry().next_to_watch(game, user),
        _ => None,
    };
    Ok(Json(NextGameBody {
        next: next.map(view),
        watch: watch.map(|game| game.to_string()),
    }))
}

/// `POST /api/games/{id}/again`: opens the table of a finished game again, or answers the one that is open already.
pub(crate) async fn play_again(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Json<NextGame>, ApiError> {
    let game = game_of(path)?;
    if app.stopping() {
        return Err(shutting_down());
    }
    let address = client_address(&request, app.config().auth.trusted_proxies);
    app.registry()
        .admit_again(address, Instant::now())
        .map_err(|blocked| turned_away(blocked, LobbyErrorCode::RateLimited, "tables opened"))?;
    let holder = holder(&app, request.headers())
        .await?
        .ok_or_else(ApiError::not_found)?;
    if let Some(tournaments) = app.tournaments() {
        match tournaments.is_match_game(game).await {
            Ok(false) => {}
            // A stranger learns nothing about the match either.
            Ok(true) => {
                app.registry().seat_of(game, &holder).await?;
                return Err(AgainError::NotAgain.into());
            }
            Err(error) => {
                tracing::error!(%error, %game, "could not tell whether a game is a tournament match");
                return Err(ApiError::unavailable());
            }
        }
    }
    let next = app.registry().play_again(game, &holder).await?;
    Ok(Json(view(next)))
}

fn view(next: NextTable) -> NextGame {
    NextGame {
        game: next.game.to_string(),
        seat: next.seat,
        here: next.here,
        started: next.started,
    }
}
