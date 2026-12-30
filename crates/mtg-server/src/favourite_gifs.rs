//! The favourite-GIF endpoints: a signed-in account keeps a GIF, takes it away and lists what it keeps (`docs/chat.md`,
//! GIFs). A favourite is where the picture lies, never the picture, and only an address the chat takes too. Every
//! route needs an account: 503 `cards_unavailable` on a server without a database, then 401 `unauthenticated`.
//! Changes count with those to the favourite precons (`AttemptLimits::favourite_writes_per_user`).

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use mtg_db::{FavouriteGifRepo, MAX_FAVOURITE_GIFS, StoredGif};
use mtg_protocol::chat::ChatGif;
use mtg_protocol::rest::{DeckErrorCode, FavouriteGif, FavouriteGifs};

use crate::api::{ApiError, read_json_limited};
use crate::card_api::failed;
use crate::server::AppState;
use crate::talk::gif::{is_media, is_the_services};
use crate::talk::one_line;
use crate::user_id::UserId;

/// Largest body of a favourite, in bytes: four texts of 300 characters.
const BODY_LIMIT: usize = 8 * 1024;

/// The favourites and the id of the signed-in account.
async fn session(
    app: &AppState,
    headers: &HeaderMap,
) -> Result<(FavouriteGifRepo, UserId), ApiError> {
    let cards = app.cards().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            DeckErrorCode::CardsUnavailable.as_str(),
            "this server runs without a database, so it keeps no favourites",
        )
    })?;
    let user = app.auth().require_user(headers).await?;
    Ok((cards.database().favourite_gifs(), user.id))
}

/// `wanted` as it is stored, or `None` when it is no GIF the chat would take.
fn stored(wanted: FavouriteGif) -> Option<StoredGif> {
    let FavouriteGif { gif, small } = wanted;
    if !is_the_services(&gif) || !small.as_deref().is_none_or(is_media) {
        return None;
    }
    Some(StoredGif {
        title: one_line(&gif.title),
        width: i32::try_from(gif.width).ok()?,
        height: i32::try_from(gif.height).ok()?,
        id: gif.id,
        url: gif.url,
        small,
    })
}

/// A stored favourite as the page gets it; `None` for one the chat would not take any more.
fn shown(gif: StoredGif) -> Option<FavouriteGif> {
    let small = gif.small.filter(|url| is_media(url));
    let gif = ChatGif {
        id: gif.id,
        url: gif.url,
        width: u32::try_from(gif.width).ok()?,
        height: u32::try_from(gif.height).ok()?,
        title: gif.title,
    };
    is_the_services(&gif).then_some(FavouriteGif { gif, small })
}

/// `GET /api/favourites/gifs`: what the account keeps, the newest first.
pub(crate) async fn list(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<FavouriteGifs>, ApiError> {
    let (repo, user) = session(&app, &headers).await?;
    let kept = repo
        .list(user.uuid())
        .await
        .map_err(|error| failed(&error))?;
    let gifs = kept.into_iter().filter_map(shown).collect();
    Ok(Json(FavouriteGifs { gifs }))
}

/// `PUT /api/favourites/gifs`: keeps the GIF of the body; 204, also when it was kept. 400 `invalid_request` for a GIF
/// the chat would not take, 409 `gif_limit` at the cap.
pub(crate) async fn put(
    State(app): State<AppState>,
    headers: HeaderMap,
    request: Request,
) -> Result<StatusCode, ApiError> {
    if app.stopping() {
        return Err(ApiError::unavailable());
    }
    let (repo, user) = session(&app, &headers).await?;
    app.auth().admit_favourite_write(user)?;
    let wanted: FavouriteGif = read_json_limited(request, BODY_LIMIT).await?;
    let gif = stored(wanted).ok_or_else(|| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            DeckErrorCode::InvalidRequest.as_str(),
            "this is no GIF of the chat",
        )
    })?;
    let kept = repo
        .add(user.uuid(), &gif, MAX_FAVOURITE_GIFS)
        .await
        .map_err(|error| failed(&error))?;
    if kept {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::new(
            StatusCode::CONFLICT,
            DeckErrorCode::GifLimit.as_str(),
            format!("an account keeps at most {MAX_FAVOURITE_GIFS} GIFs"),
        ))
    }
}

/// `DELETE /api/favourites/gifs/{id}`: takes the GIF away; 204, also when it was not kept.
pub(crate) async fn remove(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    if app.stopping() {
        return Err(ApiError::unavailable());
    }
    let (repo, user) = session(&app, &headers).await?;
    app.auth().admit_favourite_write(user)?;
    let Path(id) = path.map_err(|_| ApiError::not_found())?;
    if id.contains(char::is_control) {
        return Err(ApiError::not_found());
    }
    repo.remove(user.uuid(), &id)
        .await
        .map_err(|error| failed(&error))?;
    Ok(StatusCode::NO_CONTENT)
}
