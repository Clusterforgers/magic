//! The admin's view of what accounts say against cards: `GET /api/admin/card-marks` lists the accounts whose marks and
//! "Reads wrong" take cards out of automatic play, and `DELETE /api/admin/card-marks/{account}` takes all of one
//! account's back, so each card stands as before.

use std::collections::HashMap;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use mtg_db::FixMarkRepo;
use mtg_protocol::rest::{AccountCardMarks, AccountCardMarksList, DeckErrorCode};
use sqlx::types::uuid::Uuid;

use crate::accounts::User;
use crate::api::ApiError;
use crate::card_api::failed;
use crate::server::AppState;
use crate::user_id::UserId;

/// Card names each account of the list shows.
const NAMES: u32 = 12;

/// The admin and the marks, or the 503, 401 or 403 to send.
async fn session(app: &AppState, headers: &HeaderMap) -> Result<(User, FixMarkRepo), ApiError> {
    let admin = app.auth().require_admin(headers).await?;
    let cards = app.cards().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            DeckErrorCode::CardsUnavailable.as_str(),
            "this server runs without a database, so it has no marks of cards",
        )
    })?;
    Ok((admin, cards.database().fix_marks()))
}

/// `GET /api/admin/card-marks`: the accounts with marks, those that stop the most cards first; admin only.
pub(crate) async fn list(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AccountCardMarksList>, ApiError> {
    let (_, marks) = session(&app, &headers).await?;
    let mut names: HashMap<Uuid, String> = app.auth().usernames().await?;
    let accounts = marks
        .by_account(NAMES)
        .await
        .map_err(|error| failed(&error))?
        .into_iter()
        .filter_map(|account| {
            Some(AccountCardMarks {
                account: account.user_id.to_string(),
                username: names.remove(&account.user_id)?,
                marked: account.marked,
                stopped: account.stopped,
                today: account.today,
                cards: account.cards,
                last_at: account.last_at,
            })
        })
        .collect();
    Ok(Json(AccountCardMarksList { accounts }))
}

/// `DELETE /api/admin/card-marks/{account}`: takes back every mark and "Reads wrong" of an account (204); 404 when it
/// has none.
pub(crate) async fn take_back(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let (admin, marks) = session(&app, &headers).await?;
    if app.stopping() {
        return Err(ApiError::unavailable());
    }
    let Path(account) = path.map_err(|_| ApiError::not_found())?;
    let account: UserId = account.parse().map_err(|_| ApiError::not_found())?;
    let taken = marks
        .take_back_all(account.uuid())
        .await
        .map_err(|error| failed(&error))?;
    tracing::info!(admin = %admin.id, user = %account, taken, "the card marks of an account taken back");
    if taken == 0 {
        return Err(ApiError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}
