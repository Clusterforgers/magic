//! Goal: with a database a table plays again as long as its game is stored: accounts open their new seat with their session and find the lobby among their games, a game that left memory is read from its record with its decks, bots and hidden hands, a lobby that came back after a restart still follows its game so nobody opens a second one, and a private deck does not stay on a seat its player gave up.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_protocol::ClientMessage;
use mtg_server::GameRecords;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::net::accounts::Browser;
use crate::net::{PASSWORD, TestServer, bot_config, lobby, open, register};
use crate::pg_commander::{BEAR, create_body, led_by, on, source, start, store};

async fn restart(mut server: TestServer, pool: &PgPool) -> TestServer {
    server.shutdown();
    server.finished().await.unwrap();
    TestServer::start_with_cards(pool.clone(), bot_config(), source(pool)).await
}

async fn finish(server: &TestServer, game: &str, seats: usize) {
    lobby::start(&server.registry, game, seats).await;
    let handle = server.registry.handle(game.parse().unwrap()).unwrap();
    for seat in 1..seats {
        let seat = PlayerId::from_index(seat);
        handle.send(seat, ClientMessage::Concede).await.unwrap();
    }
    assert!(handle.status().await.unwrap().result.is_some());
}

async fn stored(pool: &PgPool, game: &str) -> mtg_server::GameRecord {
    let records = GameRecords::new(pool.clone());
    records.get(game.parse().unwrap()).await.unwrap().unwrap()
}

/// Waits until the record of `game` says it is over.
async fn settled(pool: &PgPool, game: &str) {
    for _ in 0..200 {
        if stored(pool, game).await.result.is_some() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the end was never stored");
}

async fn again(server: &TestServer, game: &str, who: &Browser) -> Value {
    let path = format!("/api/games/{game}/again");
    let reply = who.post(server.addr, &path, "").await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    reply.json()
}

/// Ann with her own Commander deck and Bo with a precon, their game over: its id.
async fn evening(server: &TestServer, pool: &PgPool) -> (Browser, Browser, String) {
    let ann = register(server.addr, "ann", PASSWORD).await;
    let bo = register(server.addr, "bob", PASSWORD).await;
    let own = store(server, &ann, &led_by("Questing Beast")).await;
    let seats = [
        json!({"name": "ann", "deck": own}),
        json!({"name": "bob", "deck": on(BEAR)}),
    ];
    let (game, tokens) = ann.create_game(server.addr, &create_body(&seats, 2)).await;
    // Opening the link signed in binds the seat.
    let mut socket = open(
        server.addr,
        &format!("/ws/{game}/{}", tokens[1]),
        &[("Cookie", &bo.cookie)],
    )
    .await;
    socket.welcome(&game).await;
    finish(server, &game, 2).await;
    settled(pool, &game).await;
    (ann, bo, game)
}

#[sqlx::test(migrations = false)]
async fn accounts_find_the_table_after_the_game_left_memory_and_after_restarts(pool: PgPool) {
    let server = start(&pool).await;
    let (ann, bo, game) = evening(&server, &pool).await;
    let decks = stored(&pool, &game).await.recipe["decks"].clone();

    // The finished game is not resumed, so its record is all there is.
    let server = restart(server, &pool).await;
    assert!(server.registry.is_empty());
    let table = again(&server, &game, &bo).await;
    let new = table["game"].as_str().unwrap().to_owned();
    let record = stored(&pool, &new).await;
    assert_eq!(record.recipe["decks"], json!([decks[1], decks[0]]));
    assert_eq!(record.follows, [game.parse().unwrap()]);
    assert_eq!(ann.games(server.addr).await[0]["game"], new);

    // The lobby comes back after another restart and is still the one that follows.
    let server = restart(server, &pool).await;
    let found = again(&server, &game, &ann).await;
    assert_eq!((&found["game"], &found["seat"]), (&json!(new), &json!(1)));
    assert_eq!(server.registry.len(), 1);
}

/// A game of before, whose recipe says nothing of the deck lists, is played again as it was: with hidden ones.
#[sqlx::test(migrations = false)]
async fn the_lists_of_an_old_game_stay_hidden_in_the_next(pool: PgPool) {
    let server = start(&pool).await;
    let (_, bo, game) = evening(&server, &pool).await;
    let told = "SELECT recipe -> 'house_rules' -> 'open_decks' FROM games WHERE id::text = $1";
    let of = async |game: &str| -> Value {
        let row = sqlx::query_scalar(told).bind(game);
        row.fetch_one(&pool).await.unwrap()
    };
    assert_eq!(
        of(&game).await,
        json!(true),
        "a new game says that they are open"
    );
    sqlx::query("UPDATE games SET recipe = recipe - 'house_rules' WHERE id::text = $1")
        .bind(&game)
        .execute(&pool)
        .await
        .unwrap();
    let server = restart(server, &pool).await;
    let new = again(&server, &game, &bo).await;
    assert_eq!(of(new["game"].as_str().unwrap()).await, json!(false));
}

#[sqlx::test(migrations = false)]
async fn a_private_deck_leaves_with_its_player(pool: PgPool) {
    let server = start(&pool).await;
    let (ann, bo, game) = evening(&server, &pool).await;
    let new = again(&server, &game, &bo).await["game"]
        .as_str()
        .unwrap()
        .to_owned();
    let left = ann
        .post(server.addr, &format!("/api/games/{new}/leave"), "")
        .await;
    assert_eq!(left.status, 204, "{}", left.text());
    let text = stored(&pool, &new).await.recipe["decks"][1].to_string();
    assert!(
        text.contains("commander-stand-in") || text.contains("demo"),
        "{text}"
    );
}
