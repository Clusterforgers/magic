//! Goal: a crash report of the web client is logged at warn level without its query or anything past its length caps, an oversized or malformed body is refused, and each address may send only its budget of reports.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::json;

use crate::common::capture_logs;
use crate::net::{self, TestServer, bot_config};

const PATH: &str = "/api/client-errors";

/// What the process logged since the test began to capture.
fn logged() -> String {
    String::from_utf8_lossy(&capture_logs().lock().unwrap()).into_owned()
}

#[tokio::test]
async fn a_report_is_logged_at_warn_without_its_query() {
    let _logs = capture_logs();
    let server = TestServer::start(bot_config()).await;
    let body = json!({
        "message": "Minified React error #185 marker-ce1",
        "component_stack": "at GameTable",
        "path": "/game/abc?token=secret-ce1#seat=2",
        "build": "v0.0.0-test",
        "mode": "delve boss",
        "caught": false,
    });
    let reply = net::post_json(server.addr, PATH, &body.to_string()).await;
    assert_eq!(reply.status, 204, "{}", reply.text());
    let logs = logged();
    let line = logs
        .lines()
        .find(|line| line.contains("marker-ce1"))
        .unwrap();
    assert!(line.contains("WARN"), "{line}");
    assert!(
        line.contains("/game/abc") && line.contains("delve boss"),
        "{line}"
    );
    assert!(!logs.contains("secret-ce1"), "the query was logged");
}

#[tokio::test]
async fn an_oversized_or_unknown_body_is_refused() {
    let server = TestServer::start(bot_config()).await;
    let huge = json!({ "message": "x".repeat(20_000), "path": "/" });
    let reply = net::post_json(server.addr, PATH, &huge.to_string()).await;
    assert_eq!(reply.status / 100, 4, "{}", reply.text());
    let extra = json!({ "message": "m", "path": "/", "token": "t" });
    let reply = net::post_json(server.addr, PATH, &extra.to_string()).await;
    assert_eq!(reply.status, 400, "{}", reply.text());
}

#[tokio::test]
async fn an_address_past_its_budget_is_turned_away() {
    let mut config = bot_config();
    config.auth.limits.client_errors_per_ip = 2;
    let server = TestServer::start(config).await;
    let body = json!({ "message": "budget", "path": "/" }).to_string();
    let mut statuses = Vec::new();
    for _ in 0..3 {
        statuses.push(net::post_json(server.addr, PATH, &body).await.status);
    }
    assert_eq!(statuses, [204, 204, 429]);
}
