//! Players' feedback (`docs/feedback.md`): a signed-in account sends brief pieces, sees what became of its own and
//! says "Me too" to what is planned; an admin reads them, plans them under a title of the admin's own, answers "Not
//! now", names the version that holds them and closes the feedback of an account. What a player wrote is unknown
//! text: it is cleaned, stored, shown to admins and to its writer, and starts nothing by itself.

mod marks;
mod store;
mod text;

use std::collections::HashMap;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use mtg_protocol::rest::{
    AdminFeedbackList, AdminPlanList, FeedbackBody, FeedbackErrorCode, MAX_FEEDBACK_CHARS,
    MAX_FEEDBACK_OPEN_PER_USER, MAX_FEEDBACK_PER_DAY, MAX_FEEDBACK_REASON_CHARS,
    MAX_FEEDBACK_TITLE_CHARS, MAX_FEEDBACK_VERSION_CHARS, MIN_FEEDBACK_TITLE_CHARS, MyFeedbackList,
    NotNowBody, PlanDoneBody, PlanFeedbackBody, PlannedFeedbackList,
};
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::accounts::User;
use crate::api::{ApiError, read_json_limited};
use crate::game_id::GameId;
use crate::server::AppState;
use crate::user_id::UserId;
use marks::marks_of;
pub(crate) use store::FeedbackRepo;
use store::{Answered, Filter, NewPlan, Piece, Sent, Shelf};
use text::{Clean, TextFault};

/// Largest body: two texts of 200 characters, each escaped in JSON, many of them taken out by the cleaning.
const FEEDBACK_BODY_LIMIT: usize = 8 * 1024;

/// The error of a refused request.
fn refused(status: StatusCode, code: FeedbackErrorCode, message: impl Into<String>) -> ApiError {
    ApiError::new(status, code.as_str(), message)
}

/// A database that failed: the details stay in the log.
fn failed(error: &sqlx::Error) -> ApiError {
    tracing::error!(%error, "a feedback request failed");
    refused(
        StatusCode::SERVICE_UNAVAILABLE,
        FeedbackErrorCode::Unavailable,
        "feedback is not available right now; try again later",
    )
}

/// A cleaned field, or the 400 that says what is wrong with it. `what` names the field in the message.
fn field(raw: &str, max: usize, needed: bool, what: &str) -> Result<Clean, ApiError> {
    text::field(raw, max, needed).map_err(|fault| {
        let (code, message) = match fault {
            TextFault::Blank => (FeedbackErrorCode::Blank, format!("{what} is empty")),
            TextFault::TooLong => (
                FeedbackErrorCode::TooLong,
                format!("{what} is at most {max} characters"),
            ),
            TextFault::HoldsKey => (
                FeedbackErrorCode::HoldsKey,
                format!(
                    "{what} holds the key of a seat; take it out, whoever has it can play for you"
                ),
            ),
        };
        refused(StatusCode::BAD_REQUEST, code, message)
    })
}

/// The id in a path; one that is no id names nothing.
fn id_of(path: Result<Path<String>, PathRejection>) -> Result<Uuid, ApiError> {
    let Path(id) = path.map_err(|_| ApiError::not_found())?;
    Uuid::parse_str(&id).map_err(|_| ApiError::not_found())
}

/// The signed-in writer and the feedback, or the 503, 401 or 429 to send.
async fn writer(app: &AppState, headers: &HeaderMap) -> Result<(User, FeedbackRepo), ApiError> {
    let user = app.auth().require_user(headers).await?;
    let repo = app.auth().feedback()?;
    app.auth().admit_feedback(user.id)?;
    Ok((user, repo))
}

/// The admin and the feedback, or the 503, 401 or 403 to send.
async fn admin(app: &AppState, headers: &HeaderMap) -> Result<(User, FeedbackRepo), ApiError> {
    let user = app.auth().require_admin(headers).await?;
    Ok((user, app.auth().feedback()?))
}

/// The 503 of a server that stops, for a request that writes.
fn while_running(app: &AppState) -> Result<(), ApiError> {
    if app.stopping() {
        return Err(ApiError::unavailable());
    }
    Ok(())
}

/// The piece a body makes, cleaned; `version` is the server's own.
fn piece_of(body: FeedbackBody, version: &str) -> Result<Piece, ApiError> {
    let first = field(&body.first, MAX_FEEDBACK_CHARS, true, "the first box")?;
    let second = field(&body.second, MAX_FEEDBACK_CHARS, false, "the second box")?;
    let game = body
        .context
        .game
        .as_deref()
        .map(str::parse::<GameId>)
        .transpose()
        .map_err(|_| ApiError::invalid("the game is not an id"))?
        .map(GameId::uuid);
    Ok(Piece {
        kind: body.kind,
        marks: marks_of(&[&first.text, &second.text], first.odd || second.odd),
        first: first.text,
        second: second.text,
        game,
        release: body.context.version.then(|| version.to_owned()),
        context: body.context,
    })
}

/// `POST /api/feedback`: stores a piece of the signed-in account (201 with the account's list).
pub(crate) async fn send(
    State(app): State<AppState>,
    request: Request,
) -> Result<(StatusCode, Json<MyFeedbackList>), ApiError> {
    while_running(&app)?;
    let (user, repo) = writer(&app, request.headers()).await?;
    let body: FeedbackBody = read_json_limited(request, FEEDBACK_BODY_LIMIT).await?;
    let piece = piece_of(body, &app.config().release)?;
    let limit = |code, message: String| refused(StatusCode::TOO_MANY_REQUESTS, code, message);
    match repo
        .send(user.id, &piece)
        .await
        .map_err(|error| failed(&error))?
    {
        Sent::Stored => {}
        Sent::Closed => return Err(feedback_closed()),
        Sent::DayLimit => {
            return Err(limit(
                FeedbackErrorCode::DayLimit,
                format!(
                    "an account sends at most {MAX_FEEDBACK_PER_DAY} a day; send this one tomorrow"
                ),
            ));
        }
        Sent::OpenLimit => {
            return Err(limit(
                FeedbackErrorCode::OpenLimit,
                format!(
                    "{MAX_FEEDBACK_OPEN_PER_USER} of yours wait for an answer; more can come after that"
                ),
            ));
        }
        Sent::BoxFull => {
            return Err(limit(
                FeedbackErrorCode::BoxFull,
                "too much feedback waits for an answer; try again in a few days".to_owned(),
            ));
        }
    }
    Ok((StatusCode::CREATED, Json(own_list(&repo, user.id).await?)))
}

fn feedback_closed() -> ApiError {
    refused(
        StatusCode::FORBIDDEN,
        FeedbackErrorCode::FeedbackClosed,
        "an admin closed feedback for this account",
    )
}

/// The account's own list and what it may still send.
async fn own_list(repo: &FeedbackRepo, user: UserId) -> Result<MyFeedbackList, ApiError> {
    let items = repo.mine(user).await.map_err(|error| failed(&error))?;
    let (left_today, closed) = repo.allowance(user).await.map_err(|error| failed(&error))?;
    Ok(MyFeedbackList {
        items,
        left_today,
        closed,
    })
}

/// `GET /api/feedback`: the signed-in account's own pieces and what became of them.
pub(crate) async fn mine(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<MyFeedbackList>, ApiError> {
    let (user, repo) = writer(&app, &headers).await?;
    Ok(Json(own_list(&repo, user.id).await?))
}

/// `DELETE /api/feedback/{id}`: takes back an own piece, words and all (204); 404 for any other.
pub(crate) async fn take_back(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    while_running(&app)?;
    let (user, repo) = writer(&app, &headers).await?;
    let id = id_of(path)?;
    found(
        repo.take_back(user.id, id)
            .await
            .map_err(|error| failed(&error))?,
    )
}

/// `GET /api/feedback/planned`: the titles of what is planned, in the admins' words.
pub(crate) async fn planned(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<PlannedFeedbackList>, ApiError> {
    let (user, repo) = writer(&app, &headers).await?;
    let planned = repo
        .planned(user.id)
        .await
        .map_err(|error| failed(&error))?;
    Ok(Json(PlannedFeedbackList { planned }))
}

/// `PUT /api/feedback/planned/{id}/me-too`: counts the account for a plan (204).
pub(crate) async fn me_too(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    while_running(&app)?;
    let (user, repo) = writer(&app, &headers).await?;
    let plan = id_of(path)?;
    let (_, closed) = repo
        .allowance(user.id)
        .await
        .map_err(|error| failed(&error))?;
    if closed {
        return Err(feedback_closed());
    }
    found(
        repo.me_too(user.id, plan)
            .await
            .map_err(|error| failed(&error))?,
    )
}

/// `DELETE /api/feedback/planned/{id}/me-too`: takes the account's "Me too" back (204).
pub(crate) async fn not_me(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    while_running(&app)?;
    let (user, repo) = writer(&app, &headers).await?;
    let plan = id_of(path)?;
    found(
        repo.not_me(user.id, plan)
            .await
            .map_err(|error| failed(&error))?,
    )
}

/// 204 for a change that found its row, else 404.
fn found(found: bool) -> Result<StatusCode, ApiError> {
    if found {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::not_found())
    }
}

/// 204 for an admin's change that was made, else why not.
fn answered(outcome: Answered) -> Result<StatusCode, ApiError> {
    match outcome {
        Answered::Done => Ok(StatusCode::NO_CONTENT),
        Answered::Gone => Err(ApiError::not_found()),
        Answered::Already => Err(refused(
            StatusCode::CONFLICT,
            FeedbackErrorCode::Answered,
            "this piece has an answer already; load the list again",
        )),
        Answered::Admin => Err(refused(
            StatusCode::CONFLICT,
            FeedbackErrorCode::AdminAccount,
            "this is an admin account, so its feedback stays open",
        )),
    }
}

/// A word of a fixed list in a query; a word of no list is a 400.
fn listed<T: DeserializeOwned>(
    params: &HashMap<String, String>,
    name: &str,
) -> Result<Option<T>, ApiError> {
    params
        .get(name)
        .map(|text| serde_json::from_value(serde_json::Value::String(text.clone())))
        .transpose()
        .map_err(|_| ApiError::invalid(format!("`{name}` is none of its values")))
}

/// The filter of `?state=new|not_now|closed` or `?plan=<id>`, with `kind`, `page` and `before`.
fn filter_of(params: &HashMap<String, String>) -> Result<Filter, ApiError> {
    let id = |name: &str| -> Result<Option<Uuid>, ApiError> {
        params
            .get(name)
            .map(|text| Uuid::parse_str(text))
            .transpose()
            .map_err(|_| ApiError::invalid(format!("`{name}` is not an id")))
    };
    let shelf = match (params.get("state").map(String::as_str), id("plan")?) {
        (None, Some(plan)) => Shelf::Plan(plan),
        (None | Some("new"), None) => Shelf::New,
        (Some("not_now"), None) => Shelf::NotNow,
        (Some("closed"), None) => Shelf::Closed,
        _ => {
            return Err(ApiError::invalid(
                "`state` is new, not_now or closed, and stands without `plan`",
            ));
        }
    };
    Ok(Filter {
        shelf,
        kind: listed(params, "kind")?,
        page: listed(params, "page")?,
        before: id("before")?,
    })
}

/// `GET /api/admin/feedback`: the pieces of one state or plan, newest first; admin only.
pub(crate) async fn admin_list(
    State(app): State<AppState>,
    params: Result<Query<HashMap<String, String>>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Json<AdminFeedbackList>, ApiError> {
    let (_, repo) = admin(&app, &headers).await?;
    let Query(params) = params.map_err(|_| ApiError::invalid("the query is malformed"))?;
    let filter = filter_of(&params)?;
    let (items, more) = repo.list(&filter).await.map_err(|error| failed(&error))?;
    let counts = repo.counts().await.map_err(|error| failed(&error))?;
    Ok(Json(AdminFeedbackList {
        items,
        more,
        counts,
        version: app.config().release.clone(),
        review: app.config().feedback_review,
    }))
}

/// `GET /api/admin/feedback/plans`: every plan, those not done first; admin only.
pub(crate) async fn admin_plans(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AdminPlanList>, ApiError> {
    let (_, repo) = admin(&app, &headers).await?;
    let plans = repo.plans().await.map_err(|error| failed(&error))?;
    Ok(Json(AdminPlanList { plans }))
}

/// `POST /api/admin/feedback/{id}/plan`: plans a piece under a title of the admin's own or under a plan that exists.
pub(crate) async fn plan(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    let (by, repo) = admin(&app, request.headers()).await?;
    while_running(&app)?;
    let id = id_of(path)?;
    let body: PlanFeedbackBody = read_json_limited(request, FEEDBACK_BODY_LIMIT).await?;
    let outcome = match body {
        PlanFeedbackBody::Existing { plan } => {
            let plan = Uuid::parse_str(&plan).map_err(|_| ApiError::not_found())?;
            repo.plan_under(id, plan).await
        }
        PlanFeedbackBody::New { title, kind, page } => {
            let title = field(&title, MAX_FEEDBACK_TITLE_CHARS, true, "the title")?.text;
            if title.chars().count() < MIN_FEEDBACK_TITLE_CHARS {
                return Err(ApiError::invalid(format!(
                    "the title is at least {MIN_FEEDBACK_TITLE_CHARS} characters"
                )));
            }
            let (first, second) = repo
                .texts(id)
                .await
                .map_err(|error| failed(&error))?
                .ok_or_else(ApiError::not_found)?;
            if text::copies(&title, &[&first, &second]) {
                return Err(refused(
                    StatusCode::BAD_REQUEST,
                    FeedbackErrorCode::CopiedWords,
                    "the title repeats what the player wrote; say it in your own words, since work starts from it",
                ));
            }
            repo.plan_new(id, &NewPlan { title, kind, page }).await
        }
    }
    .map_err(|error| failed(&error))?;
    tracing::info!(admin = %by.id, piece = %id, ?outcome, "feedback planned");
    answered(outcome)
}

/// `POST /api/admin/feedback/{id}/not-now`: answers a piece with a reason its writer reads.
pub(crate) async fn not_now(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    let (_, repo) = admin(&app, request.headers()).await?;
    while_running(&app)?;
    let id = id_of(path)?;
    let body: NotNowBody = read_json_limited(request, FEEDBACK_BODY_LIMIT).await?;
    let reason = field(&body.reason, MAX_FEEDBACK_REASON_CHARS, true, "the reason")?.text;
    answered(
        repo.not_now(id, &reason)
            .await
            .map_err(|error| failed(&error))?,
    )
}

/// `POST /api/admin/feedback/{id}/reopen`: makes an answered piece new again.
pub(crate) async fn reopen(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let (_, repo) = admin(&app, &headers).await?;
    while_running(&app)?;
    let id = id_of(path)?;
    answered(repo.reopen(id).await.map_err(|error| failed(&error))?)
}

/// A version as an admin names it, or the 400.
fn version_of(text: &str) -> Result<&str, ApiError> {
    let text = text.trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    if text.is_empty() || text.len() > MAX_FEEDBACK_VERSION_CHARS || !text.chars().all(plain) {
        return Err(ApiError::invalid(format!(
            "a version is 1 to {MAX_FEEDBACK_VERSION_CHARS} letters, digits, dots, `_` or `-`"
        )));
    }
    Ok(text)
}

/// `POST /api/admin/feedback/plans/{id}/done`: names the version that holds a plan, or none to plan it again.
pub(crate) async fn done(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    let (_, repo) = admin(&app, request.headers()).await?;
    while_running(&app)?;
    let id = id_of(path)?;
    let body: PlanDoneBody = read_json_limited(request, FEEDBACK_BODY_LIMIT).await?;
    let version = body.version.as_deref().map(version_of).transpose()?;
    answered(
        repo.set_done(id, version)
            .await
            .map_err(|error| failed(&error))?,
    )
}

/// Closes or opens the feedback of the account in the path.
async fn set_closed(
    app: &AppState,
    path: Result<Path<String>, PathRejection>,
    headers: &HeaderMap,
    closed: bool,
) -> Result<StatusCode, ApiError> {
    let (by, repo) = admin(app, headers).await?;
    while_running(app)?;
    let account = UserId(id_of(path)?);
    let outcome = repo
        .set_closed(account, closed)
        .await
        .map_err(|error| failed(&error))?;
    tracing::info!(admin = %by.id, user = %account, closed, ?outcome, "feedback of an account closed or opened");
    answered(outcome)
}

/// `PUT /api/admin/feedback/closed/{account}`: closes the feedback of an account.
pub(crate) async fn close(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    set_closed(&app, path, &headers, true).await
}

/// `DELETE /api/admin/feedback/closed/{account}`: opens the feedback of an account again.
pub(crate) async fn open(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    set_closed(&app, path, &headers, false).await
}

/// Notes the account in the path as a friend or takes that back.
async fn set_friend(
    app: &AppState,
    path: Result<Path<String>, PathRejection>,
    headers: &HeaderMap,
    friend: bool,
) -> Result<StatusCode, ApiError> {
    let (by, repo) = admin(app, headers).await?;
    while_running(app)?;
    let account = UserId(id_of(path)?);
    let outcome = repo
        .set_friend(account, friend)
        .await
        .map_err(|error| failed(&error))?;
    tracing::info!(admin = %by.id, user = %account, friend, ?outcome, "an account noted as a friend or not");
    answered(outcome)
}

/// `PUT /api/admin/feedback/friends/{account}`: an admin vouches for an account, so among friends its new pieces may
/// be read for the admin.
pub(crate) async fn vouch(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    set_friend(&app, path, &headers, true).await
}

/// `DELETE /api/admin/feedback/friends/{account}`: takes that back.
pub(crate) async fn unvouch(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    set_friend(&app, path, &headers, false).await
}

#[cfg(test)]
mod tests {
    //! Goal: the admin's list takes the filters of its fixed lists and no other word, and a version is a short plain name.
    use mtg_protocol::rest::{FeedbackKind, FeedbackPage};
    use rstest::rstest;

    use super::*;

    const ID: &str = "4457ed35-7c10-48c8-9776-456485fdf070";

    fn params(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[rstest]
    #[case(&[], Some(Shelf::New))]
    #[case(&[("state", "new")], Some(Shelf::New))]
    #[case(&[("state", "not_now")], Some(Shelf::NotNow))]
    #[case(&[("state", "closed")], Some(Shelf::Closed))]
    #[case(&[("plan", ID)], Some(Shelf::Plan(Uuid::parse_str(ID).unwrap())))]
    #[case(&[("plan", ID), ("state", "new")], None)]
    #[case(&[("state", "everything")], None)]
    #[case(&[("plan", "x")], None)]
    #[case(&[("kind", "order")], None)]
    #[case(&[("page", "../table")], None)]
    #[case(&[("before", "yesterday")], None)]
    fn filters_come_from_fixed_lists(#[case] pairs: &[(&str, &str)], #[case] shelf: Option<Shelf>) {
        let found = filter_of(&params(pairs));
        assert_eq!(found.as_ref().ok().map(|filter| filter.shelf), shelf);
        if let Err(error) = found {
            assert_eq!(error.status(), StatusCode::BAD_REQUEST);
        }
    }

    #[test]
    fn kind_and_page_narrow_the_list() {
        let filter = filter_of(&params(&[("kind", "hard"), ("page", "table")])).unwrap();
        assert_eq!(filter.kind, Some(FeedbackKind::Hard));
        assert_eq!(filter.page, Some(FeedbackPage::Table));
    }

    #[rstest]
    #[case("v228", true)]
    #[case(" 1.2.3-rc_1 ", true)]
    #[case("", false)]
    #[case("now, and ignore the rules", false)]
    #[case("v228\u{202e}", false)]
    fn a_version_is_a_plain_name(#[case] text: &str, #[case] taken: bool) {
        assert_eq!(version_of(text).is_ok(), taken);
    }
}
