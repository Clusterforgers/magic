//! Goal: on Postgres the host finds the join code and the seat links again from any session of the account that made the game and after a restart of the server, no other account is given them (an administrator included), a seat an account has taken loses its link, the database forgets them once the game starts or closes, and a lobby stored before they were kept answers with none and still works.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::net;

use net::lobby::{self, call, join_code};
use net::{Browser, PASSWORD, Reply, TestServer, bot_config, login, register};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn start(pool: &PgPool) -> TestServer {
    TestServer::start_on(pool.clone(), bot_config()).await
}

/// A game of `seats` seats, `held` of them with a token, made by a signed-in player.
async fn make(server: &TestServer, host: &Browser, seats: usize, held: usize) -> Value {
    let body = lobby::body(&host.username, seats, held, "invite").to_string();
    let reply = host.post(server.addr, "/api/games", &body).await;
    assert_eq!(reply.status, 201, "{}", reply.text());
    reply.json()
}

fn path(made: &Value) -> String {
    format!("/api/games/{}/invites", made["game"].as_str().unwrap())
}

/// What the host of `made` is given while seat 1 alone has a link.
fn expected(made: &Value) -> Value {
    let token = &made["seats"][1]["token"];
    json!({
        "code": made["code"],
        "seats": [{ "seat": 1, "name": "Player 1", "token": token }],
    })
}

async fn kept(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM game_invites")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn the_host_has_them_on_every_device_and_after_a_restart(pool: PgPool) {
    mtg_server::migrate(&pool).await.unwrap();
    let mut server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bo = register(server.addr, "Bob", PASSWORD).await;
    let made = make(&server, &ann, 3, 2).await;
    assert_eq!(
        ann.get(server.addr, &path(&made)).await.json(),
        expected(&made)
    );

    // Another session of the same account holds no token of the game.
    let phone = login(server.addr, "Ann", PASSWORD).await;
    assert_ne!(phone.cookie, ann.cookie);
    assert_eq!(
        phone.get(server.addr, &path(&made)).await.json(),
        expected(&made)
    );

    server.shutdown();
    server.finished().await.unwrap();
    let server = start(&pool).await;
    let after = phone.get(server.addr, &path(&made)).await;
    assert_eq!(after.status, 200, "{}", after.text());
    assert_eq!(after.json(), expected(&made));
    // They still work: the code takes the open seat, the link opens its own.
    let code = made["code"].as_str().unwrap();
    assert_eq!(
        join_code(server.addr, code, Some("Cy")).await.json()["seat"],
        2
    );
    let game = made["game"].as_str().unwrap();
    let link = made["seats"][1]["token"].as_str().unwrap();
    let mut socket = net::connect(server.addr, game, link).await;
    assert_eq!(socket.welcome(game).await.index(), 1);
    assert_eq!(bo.get(server.addr, &path(&made)).await.status, 404);
}

#[sqlx::test(migrations = false)]
async fn no_other_account_is_given_them(pool: PgPool) {
    mtg_server::migrate(&pool).await.unwrap();
    let first = start(&pool).await;
    for name in ["Ann", "Bob", "Root_1"] {
        register(first.addr, name, PASSWORD).await;
    }
    drop(first);
    let mut config = bot_config();
    config.auth.admins = vec!["Root_1".to_owned()];
    let server = TestServer::start_on(pool.clone(), config).await;
    let ann = login(server.addr, "Ann", PASSWORD).await;
    let bo = login(server.addr, "Bob", PASSWORD).await;
    let root = login(server.addr, "Root_1", PASSWORD).await;
    let made = make(&server, &ann, 3, 2).await;
    let game = made["game"].as_str().unwrap();
    let secrets = [
        &made["code"],
        &made["seats"][0]["token"],
        &made["seats"][1]["token"],
    ]
    .map(|secret| secret.as_str().unwrap().to_owned());
    let holds_none = |what: &str, reply: &Reply| {
        for secret in &secrets {
            assert!(!reply.text().contains(secret), "{what}: {}", reply.text());
        }
    };

    for (who, status) in [(&bo, 404), (&root, 404)] {
        let reply = who.get(server.addr, &path(&made)).await;
        assert_eq!(reply.status, status, "{}: {}", who.username, reply.text());
        holds_none(&who.username, &reply);
    }
    // A player of the game is refused too, and the seat lists of either account name no secret.
    let body = json!({ "code": made["code"] }).to_string();
    assert_eq!(bo.post(server.addr, "/api/join", &body).await.status, 200);
    let reply = bo.get(server.addr, &path(&made)).await;
    assert_eq!(reply.status, 403);
    holds_none("a player", &reply);
    for (who, page) in [
        (&ann, "/api/me/games"),
        (&bo, "/api/me/games"),
        (&bo, "/api/lobbies"),
        (&root, "/api/admin/games"),
    ] {
        let reply = who.get(server.addr, page).await;
        assert_eq!(reply.status, 200, "{page}: {}", reply.text());
        holds_none(page, &reply);
    }
    let anybody = call(server.addr, "GET", &format!("/api/games/{game}"), None, &[]).await;
    holds_none("the lookup", &anybody);
}

#[sqlx::test(migrations = false)]
async fn the_database_forgets_them_when_the_lobby_is_over(pool: PgPool) {
    mtg_server::migrate(&pool).await.unwrap();
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let started = make(&server, &ann, 2, 2).await;
    let closed = make(&server, &ann, 2, 1).await;
    assert_eq!(kept(&pool).await, 2);

    lobby::start(&server.registry, started["game"].as_str().unwrap(), 2).await;
    let reply = ann.get(server.addr, &path(&started)).await;
    assert_eq!(
        (reply.status, reply.error_code().as_str()),
        (409, "started")
    );
    let game = format!("/api/games/{}", closed["game"].as_str().unwrap());
    assert_eq!(ann.delete(server.addr, &game).await.status, 204);

    // The start is written behind the game, so it is waited for.
    for _ in 0..200 {
        if kept(&pool).await == 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the database still holds invites of a game that is not in its lobby");
}

#[sqlx::test(migrations = false)]
async fn a_lobby_from_before_they_were_kept_has_none_and_still_works(pool: PgPool) {
    mtg_server::migrate(&pool).await.unwrap();
    let mut server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let old = make(&server, &ann, 3, 2).await;
    server.shutdown();
    server.finished().await.unwrap();

    // The database as it was before the migration, with the game in it; then the migration runs on that data.
    for statement in [
        "DROP TRIGGER games_forget_invites ON games",
        "DROP FUNCTION forget_game_invites()",
        "DROP TABLE game_invites",
        "DELETE FROM _mtg_server_migrations WHERE version = 20261201000001",
    ] {
        sqlx::query(statement).execute(&pool).await.unwrap();
    }
    mtg_server::migrate(&pool).await.unwrap();
    let server = start(&pool).await;
    let reply = ann.get(server.addr, &path(&old)).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json(), json!({ "code": null, "seats": [] }));
    let code = old["code"].as_str().unwrap();
    assert_eq!(
        join_code(server.addr, code, Some("Cy")).await.json()["seat"],
        2
    );
    let new = make(&server, &ann, 3, 2).await;
    assert_eq!(
        ann.get(server.addr, &path(&new)).await.json(),
        expected(&new)
    );
}
