//! Goal: favourite GIFs work end to end over real HTTP on Postgres: only a signed-in account reaches them and only its own, keeping and taking away are idempotent, they follow the account to another browser, only an address the chat takes is stored, the cap and the write limit answer with their codes, and deleting an account deletes them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::net;

use mtg_db::{Database, MAX_FAVOURITE_GIFS};
use mtg_server::{CardSource, ServerConfig, migrate};
use net::{Browser, PASSWORD, TestServer, bot_config, login, register, request};
use serde_json::{Value, json};
use sqlx::PgPool;

const ROUTE: &str = "/api/favourites/gifs";

fn gif(id: &str) -> Value {
    json!({
        "gif": {
            "id": id,
            "url": format!("https://static.klipy.com/ii/{id}-md.webp"),
            "width": 300,
            "height": 200,
            "title": format!("The {id}"),
        },
        "small": format!("https://static.klipy.com/ii/{id}-xs.webp"),
    })
}

async fn start_with(pool: &PgPool, change: impl FnOnce(&mut ServerConfig)) -> TestServer {
    migrate(pool).await.unwrap();
    Database::from_pool(pool.clone()).migrate().await.unwrap();
    let mut config = bot_config();
    change(&mut config);
    TestServer::start_with_cards(pool.clone(), config, CardSource::new(pool.clone())).await
}

async fn start(pool: &PgPool) -> TestServer {
    start_with(pool, |_| {}).await
}

async fn keep(server: &TestServer, who: &Browser, body: &Value) -> net::Reply {
    who.put(server.addr, ROUTE, &body.to_string()).await
}

async fn take_away(server: &TestServer, who: &Browser, id: &str) -> net::Reply {
    who.delete(server.addr, &format!("{ROUTE}/{id}")).await
}

async fn kept(server: &TestServer, who: &Browser) -> Vec<Value> {
    let reply = who.get(server.addr, ROUTE).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    reply.json()["gifs"].as_array().unwrap().clone()
}

const ROUTES: [(&str, &str); 3] = [
    ("GET", ROUTE),
    ("PUT", ROUTE),
    ("DELETE", "/api/favourites/gifs/cat"),
];

#[tokio::test]
async fn a_server_without_a_database_keeps_none() {
    let server = TestServer::start(bot_config()).await;
    for (method, route) in ROUTES {
        let reply = request(server.addr, method, route, &[], b"").await;
        assert_eq!(reply.status, 503, "{method}");
        assert_eq!(reply.error_code(), "cards_unavailable", "{method}");
    }
}

#[sqlx::test(migrations = false)]
async fn every_route_needs_an_account(pool: PgPool) {
    let server = start(&pool).await;
    for (method, route) in ROUTES {
        let reply = request(server.addr, method, route, &[], b"").await;
        assert_eq!(reply.status, 401, "{method}");
        assert_eq!(reply.error_code(), "unauthenticated", "{method}");
    }
}

#[sqlx::test(migrations = false)]
async fn favourites_follow_the_account_and_are_nobody_else_s(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    let bob = register(server.addr, "bob", PASSWORD).await;
    let mut from_a_line = gif("dog");
    from_a_line.as_object_mut().unwrap().remove("small");
    for body in [&gif("cat"), &from_a_line, &gif("cat")] {
        assert_eq!(keep(&server, &ann, body).await.status, 204);
    }
    let phone = login(server.addr, "ann", PASSWORD).await;
    assert_eq!(kept(&server, &phone).await, [from_a_line, gif("cat")]);
    assert_eq!(kept(&server, &bob).await, Vec::<Value>::new());

    assert_eq!(take_away(&server, &bob, "cat").await.status, 204);
    assert_eq!(kept(&server, &ann).await.len(), 2);
    for _ in 0..2 {
        assert_eq!(take_away(&server, &phone, "dog").await.status, 204);
    }
    assert_eq!(kept(&server, &ann).await, [gif("cat")]);
}

#[sqlx::test(migrations = false)]
async fn only_what_the_chat_takes_is_kept(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    let wrong = [
        ("/gif/url", json!("https://example.com/cat.gif")),
        (
            "/gif/url",
            json!("https://static.klipy.com/cat.gif?who=ann"),
        ),
        ("/small", json!("https://example.com/cat.gif")),
        ("/gif/id", json!("")),
        ("/gif/id", json!("cat\u{0}")),
        ("/gif/width", json!(0)),
        ("/gif/width", json!(3_000_000_000_u32)),
        ("/gif/title", json!("x".repeat(301))),
        ("/gif", json!(null)),
    ];
    for (part, value) in wrong {
        let mut body = gif("cat");
        *body.pointer_mut(part).unwrap() = value.clone();
        let reply = keep(&server, &ann, &body).await;
        assert_eq!(reply.status, 400, "{part} {value}: {}", reply.text());
        assert_eq!(reply.error_code(), "invalid_request", "{part} {value}");
    }
    assert_eq!(kept(&server, &ann).await, Vec::<Value>::new());
}

#[sqlx::test(migrations = false)]
async fn an_account_at_the_cap_is_told_and_makes_room(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    sqlx::query(
        "INSERT INTO favourite_gifs (user_id, gif_id, title, url, width, height)
         SELECT id, 'g' || n, '', 'https://static.klipy.com/' || n || '.gif', 9, 9
         FROM users, generate_series(1, $1) AS n WHERE username = 'ann'",
    )
    .bind(i32::try_from(MAX_FAVOURITE_GIFS).unwrap())
    .execute(&pool)
    .await
    .unwrap();
    let full = keep(&server, &ann, &gif("cat")).await;
    assert_eq!(full.status, 409, "{}", full.text());
    assert_eq!(full.error_code(), "gif_limit");
    assert_eq!(take_away(&server, &ann, "g1").await.status, 204);
    assert_eq!(keep(&server, &ann, &gif("cat")).await.status, 204);
}

#[sqlx::test(migrations = false)]
async fn changes_count_per_account_and_reads_do_not(pool: PgPool) {
    let server = start_with(&pool, |config| {
        config.auth.limits.favourite_writes_per_user = 2;
    })
    .await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    let bob = register(server.addr, "bob", PASSWORD).await;
    assert_eq!(keep(&server, &ann, &gif("cat")).await.status, 204);
    assert_eq!(take_away(&server, &ann, "dog").await.status, 204);
    let refused = keep(&server, &ann, &gif("dog")).await;
    assert_eq!(refused.status, 429);
    assert_eq!(refused.error_code(), "rate_limited");
    assert!(refused.header("retry-after").is_some());
    assert_eq!(kept(&server, &ann).await, [gif("cat")]);
    assert_eq!(keep(&server, &bob, &gif("cat")).await.status, 204);
}

#[sqlx::test(migrations = false)]
async fn deleting_an_account_deletes_its_favourites_alone(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "ann", PASSWORD).await;
    let bob = register(server.addr, "bob", PASSWORD).await;
    keep(&server, &ann, &gif("cat")).await;
    keep(&server, &bob, &gif("cat")).await;
    let body = json!({"password": PASSWORD}).to_string();
    let gone = ann
        .send(server.addr, "DELETE", "/api/auth/account", &body, &[])
        .await;
    assert_eq!(gone.status, 204, "{}", gone.text());
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM favourite_gifs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 1);
    assert_eq!(kept(&server, &bob).await, [gif("cat")]);
}
