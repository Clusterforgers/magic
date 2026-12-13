//! `POST /api/client-errors`: the web client reports a render crash, and the server logs it at warn
//! level. Nothing is stored. Bodies are capped at [`CLIENT_ERROR_BODY_LIMIT`] bytes, every field is
//! cut to its length, a path loses any query or fragment, and each network may send
//! `AttemptLimits::client_errors_per_ip` reports per `lobby_window`; the rest are dropped with 429.

use std::time::Instant;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use mtg_protocol::rest::{
    ClientErrorReport, MAX_CLIENT_ERROR_FIELD_CHARS, MAX_CLIENT_ERROR_MESSAGE_CHARS,
    MAX_CLIENT_ERROR_STACK_CHARS,
};

use crate::api::{ApiError, read_json_limited};
use crate::auth::client_address;
use crate::server::AppState;

/// Largest body of a report, in bytes.
pub(crate) const CLIENT_ERROR_BODY_LIMIT: usize = 16 * 1024;

/// Logs one crash report of the web client; answers 204, or 429 past the address's budget.
pub(crate) async fn report(
    State(app): State<AppState>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    let address = client_address(&request, app.config().auth.trusted_proxies);
    if app
        .registry()
        .admit_client_error(address, Instant::now())
        .is_err()
    {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "too many error reports; this one is dropped",
        ));
    }
    let report: ClientErrorReport = read_json_limited(request, CLIENT_ERROR_BODY_LIMIT).await?;
    let report = trimmed(report);
    tracing::warn!(
        message = ?report.message,
        path = ?report.path,
        build = ?report.build,
        mode = ?report.mode,
        caught = report.caught,
        component_stack = ?report.component_stack,
        "the web client crashed"
    );
    Ok(StatusCode::NO_CONTENT)
}

/// The report as it is logged: every field cut to its length and the path without query or fragment.
pub(crate) fn trimmed(report: ClientErrorReport) -> ClientErrorReport {
    let path = report
        .path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_owned();
    ClientErrorReport {
        message: cut(&report.message, MAX_CLIENT_ERROR_MESSAGE_CHARS),
        component_stack: report
            .component_stack
            .map(|stack| cut(&stack, MAX_CLIENT_ERROR_STACK_CHARS)),
        path: cut(&path, MAX_CLIENT_ERROR_FIELD_CHARS),
        build: report
            .build
            .map(|build| cut(&build, MAX_CLIENT_ERROR_FIELD_CHARS)),
        mode: report
            .mode
            .map(|mode| cut(&mode, MAX_CLIENT_ERROR_FIELD_CHARS)),
        caught: report.caught,
    }
}

/// The first `max` characters of `text`.
fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    //! Goal: a logged report never holds a query, fragment or over-long field.
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("/game/$gameId", "/game/$gameId")]
    #[case("/game/abc?seat=1&token=secret", "/game/abc")]
    #[case("/delves/7#token=secret", "/delves/7")]
    #[case("?token=secret", "")]
    fn the_path_loses_its_query_and_fragment(#[case] sent: &str, #[case] logged: &str) {
        let report = trimmed(ClientErrorReport {
            path: sent.to_owned(),
            ..ClientErrorReport::default()
        });
        assert_eq!(report.path, logged);
    }

    #[test]
    fn every_field_is_cut_to_its_length() {
        let long = "é".repeat(10_000);
        let report = trimmed(ClientErrorReport {
            message: long.clone(),
            component_stack: Some(long.clone()),
            path: long.clone(),
            build: Some(long.clone()),
            mode: Some(long),
            caught: true,
        });
        assert_eq!(
            report.message.chars().count(),
            MAX_CLIENT_ERROR_MESSAGE_CHARS
        );
        let stack = report.component_stack.unwrap_or_default();
        assert_eq!(stack.chars().count(), MAX_CLIENT_ERROR_STACK_CHARS);
        for field in [
            report.path,
            report.build.unwrap_or_default(),
            report.mode.unwrap_or_default(),
        ] {
            assert_eq!(field.chars().count(), MAX_CLIENT_ERROR_FIELD_CHARS);
        }
    }
}
