//! Goal: on Postgres a request that changes a table is never left half done: a visitor who goes away while the database works on their join holds a seat the host can open again and blocks nobody.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use crate::net;

use net::{Browser, PASSWORD, TestServer, bot_config, lobby, register};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Long enough for a request to reach the row or table a test has locked.
const REACHED: Duration = Duration::from_millis(500);

async fn start(pool: &PgPool) -> TestServer {
    mtg_server::migrate(pool).await.unwrap();
    let mut config = bot_config();
    config.auth.limits.lobby_requests_per_ip = 100_000;
    TestServer::start_on(pool.clone(), config).await
}

async fn table(server: &TestServer, host: &Browser, seats: usize) -> String {
    let body = lobby::body(&host.username, seats, 1, "public");
    host.create_game(server.addr, &body).await.0
}

/// The seats of the game as its page shows them.
async fn seats(server: &TestServer, who: &Browser, game: &str) -> Vec<Value> {
    let reply = who.get(server.addr, &format!("/api/games/{game}")).await;
    reply.json()["seats"].as_array().unwrap().clone()
}

#[sqlx::test(migrations = false)]
async fn a_visitor_who_leaves_during_the_join_blocks_nobody(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bo = register(server.addr, "Bob", PASSWORD).await;
    let cy = register(server.addr, "Cyd", PASSWORD).await;
    for size in [2, 3] {
        let game = table(&server, &ann, size).await;
        let join = format!("/api/games/{game}/join");

        let mut lock = mtg_db::begin(&pool).await.unwrap();
        sqlx::query("SELECT 1 FROM seats FOR UPDATE")
            .execute(&mut *lock)
            .await
            .unwrap();
        let gone = tokio::time::timeout(REACHED, bo.post(server.addr, &join, "{}")).await;
        assert!(gone.is_err(), "the join waits for the row");
        lock.commit().await.unwrap();
        tokio::time::sleep(REACHED).await;

        let told = seats(&server, &ann, &game).await;
        assert_eq!(
            told[1]["name"], "Bob",
            "the table knows of the seat: {told:?}"
        );
        if size > 2 {
            let reply = cy.post(server.addr, &join, "{}").await;
            assert_eq!((reply.status, &reply.json()["seat"]), (200, &json!(2)));
        } else {
            let release = format!("/api/games/{game}/seats/1/release");
            assert_eq!(ann.post(server.addr, &release, "").await.status, 204);
            let reply = cy.post(server.addr, &join, "{}").await;
            assert_eq!((reply.status, &reply.json()["seat"]), (200, &json!(1)));
        }
        // The visitor is back and still holds what they hold.
        let again = bo.post(server.addr, &join, "{}").await;
        assert_eq!(again.status, if size > 2 { 200 } else { 409 });
    }
}
