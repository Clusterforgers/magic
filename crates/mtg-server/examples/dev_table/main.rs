//! The dev table server: the real server plus a door that deals a game from a small description (`docs/testing.md`,
//! Dev table). It is an example, so no production build holds it.
//!
//! `MTG_BIND` is the game server's address and `MTG_DEV_TABLE_BIND` the door's.

mod deal;
mod flows;

use std::net::SocketAddr;
use std::process::ExitCode;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use mtg_server::{Server, ServerConfig};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use crate::deal::{Deal, Dealer};
use crate::flows::Flow;

/// Where the door listens when `MTG_DEV_TABLE_BIND` is unset.
const DOOR: &str = "127.0.0.1:8399";

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let config = ServerConfig::from_env().map_err(|error| format!("configuration: {error}"))?;
    let door: SocketAddr = std::env::var("MTG_DEV_TABLE_BIND")
        .unwrap_or_else(|_| DOOR.to_owned())
        .parse()
        .map_err(|error| format!("MTG_DEV_TABLE_BIND: {error}"))?;
    if !config.bind.ip().is_loopback() || !door.ip().is_loopback() {
        return Err("the dev table serves this machine alone: bind it to 127.0.0.1".to_owned());
    }
    // The corpus takes seconds to load; the first deal should not wait for it.
    tokio::task::spawn_blocking(|| mtg_testkit::corpus::corpus().map(|_| ()))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    let listener = listen(config.bind).await?;
    let door_listener = listen(door).await?;
    let server = Server::new(config);
    let dealer = Dealer::new(server.registry());
    let routes = Router::new()
        .route("/dev-table/flows", get(list))
        .route("/dev-table", post(deal))
        .with_state(dealer);
    tracing::info!(%door, "dev table");
    let doors = tokio::spawn(async move { axum::serve(door_listener, routes).await });
    let outcome = server
        .serve(listener, async {
            // Without a signal handler the process simply ends.
            let _ = tokio::signal::ctrl_c().await;
        })
        .await;
    doors.abort();
    outcome.map_err(|error| format!("server failed: {error}"))
}

async fn listen(address: SocketAddr) -> Result<TcpListener, String> {
    TcpListener::bind(address)
        .await
        .map_err(|error| format!("cannot listen on {address}: {error}"))
}

/// `GET /dev-table/flows`: the named flows.
async fn list() -> Result<Json<Vec<Flow>>, (StatusCode, Json<Value>)> {
    flows::all().map(Json).map_err(|error| refused(&error))
}

/// `POST /dev-table`: deals `{"flow": id}` or a whole description and answers the game with a link per seat.
async fn deal(
    State(dealer): State<Dealer>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let table: Deal = match body.get("flow").and_then(Value::as_str) {
        Some(id) => flows::named(id).map_err(|error| refused(&error))?.table,
        None => serde_json::from_value(body).map_err(|error| refused(&error.to_string()))?,
    };
    dealer
        .deal(table)
        .await
        .map(Json)
        .map_err(|error| refused(&error))
}

fn refused(message: &str) -> (StatusCode, Json<Value>) {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": message })))
}
