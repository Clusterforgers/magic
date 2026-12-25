//! `GET` and `PUT /api/me/watching`: whether spectators see the account's hand, which each new game of it starts with. A
//! game under way has its own switch (`ClientMessage::HideHand`). 503 on a server without a database, then 401.

use axum::Json;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use mtg_protocol::rest::WatchingSetting;

use crate::api::{ApiError, read_json};
use crate::card_api::failed;
use crate::server::AppState;

/// `GET /api/me/watching`: the setting; an account that never changed it shows its hand.
pub(crate) async fn get(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<WatchingSetting>, ApiError> {
    let user = app.auth().require_user(&headers).await?;
    let show_hand = app
        .registry()
        .shows_hand(user.id)
        .await
        .ok_or_else(ApiError::unavailable)?
        .map_err(|error| failed(&error))?;
    Ok(Json(WatchingSetting { show_hand }))
}

/// `PUT /api/me/watching`: sets it and answers it as stored.
pub(crate) async fn put(
    State(app): State<AppState>,
    request: Request,
) -> Result<Json<WatchingSetting>, ApiError> {
    if app.stopping() {
        return Err(ApiError::unavailable());
    }
    let user = app.auth().require_user(request.headers()).await?;
    let body: WatchingSetting = read_json(request).await?;
    app.registry()
        .set_shows_hand(user.id, body.show_hand)
        .await
        .ok_or_else(ApiError::unavailable)?
        .map_err(|error| failed(&error))?;
    Ok(Json(body))
}
