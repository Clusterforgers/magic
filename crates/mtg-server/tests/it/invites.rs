//! Goal: `GET /api/games/{id}/invites` hands the host of a lobby the join code and the links of the seats made with the game, the same ones creating it answered; every other holder of a seat is refused, a stranger learns nothing (one 404 whatever is wrong), a started game answers 409 and a closed one 404, and no list, lookup, join answer, socket roster or log line holds any of them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::{common, net};

use net::lobby::{self, Made, bearer, call, join, lobbies};
use net::{Reply, TestServer, bot_config};
use rstest::rstest;
use serde_json::{Value, json};

async fn server() -> TestServer {
    TestServer::start(bot_config()).await
}

async fn invites(server: &TestServer, game: &str, token: &str) -> Reply {
    let path = format!("/api/games/{game}/invites");
    let headers = [("Authorization", bearer(token))];
    let headers = headers
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    call(server.addr, "GET", &path, None, &headers).await
}

/// The seat links of an answer as (seat, name, token).
fn links(reply: &Reply) -> Vec<(u64, String, String)> {
    let body = reply.json();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    body["seats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|seat| {
            (
                seat["seat"].as_u64().unwrap(),
                text(&seat["name"]),
                text(&seat["token"]),
            )
        })
        .collect()
}

#[rstest]
#[case::every_other_seat_open(4, 1)]
#[case::one_link_and_open_seats(4, 2)]
#[case::one_open_seat(3, 2)]
#[case::a_link_for_every_seat(3, 3)]
#[tokio::test]
async fn the_host_is_given_what_creating_the_game_gave(
    #[case] seats: usize,
    #[case] held: usize,
    #[values("public", "invite")] visibility: &str,
) {
    let server = server().await;
    let game = lobby::make(server.addr, "Ann", seats, held, visibility).await;
    let reply = invites(&server, &game.id, game.host()).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.header("cache-control"), Some("no-store"));
    // Nobody joins by code where no seat is open, and the host's own link is never in the answer.
    let code = if held < seats {
        json!(game.code)
    } else {
        Value::Null
    };
    assert_eq!(reply.json()["code"], code);
    let expected: Vec<(u64, String, String)> = (1..held)
        .map(|seat| {
            (
                seat as u64,
                format!("Player {seat}"),
                game.tokens[seat].clone(),
            )
        })
        .collect();
    assert_eq!(links(&reply), expected);
    // Asked again, from anywhere else, the answer is the same.
    assert_eq!(
        invites(&server, &game.id, game.host()).await.body,
        reply.body
    );
}

#[tokio::test]
async fn a_bots_seat_has_no_link() {
    let server = server().await;
    let mut body = lobby::body("Ann", 3, 2, "public");
    body["seats"][1]["bot"] = json!(true);
    let made = call(
        server.addr,
        "POST",
        "/api/games",
        Some(&body.to_string()),
        &[],
    )
    .await;
    assert_eq!(made.status, 201, "{}", made.text());
    let made = made.json();
    let host = made["seats"][0]["token"].as_str().unwrap();
    let reply = invites(&server, made["game"].as_str().unwrap(), host).await;
    assert_eq!(reply.json(), json!({ "code": made["code"], "seats": [] }));
}

#[tokio::test]
async fn only_the_host_is_answered() {
    let server = server().await;
    let game = lobby::make(server.addr, "Ann", 4, 2, "public").await;
    let other = lobby::make(server.addr, "Zed", 2, 2, "invite").await;
    let guest = join(server.addr, &game.id, &json!({ "name": "Bo" }), &[])
        .await
        .json();
    let guest = guest["token"].as_str().unwrap();

    // The seat with a link of its own and the one taken in the lobby are told they are not the host.
    for token in [game.tokens[1].as_str(), guest] {
        let reply = invites(&server, &game.id, token).await;
        assert_eq!(reply.status, 403, "{}", reply.text());
        holds_no_secret(&reply.text(), &game);
    }
    let unknown = "6f1e0c1a-3b1f-4d9e-8a3e-0d3c2d1b7a55";
    let nobody = "0".repeat(64);
    let first = invites(&server, unknown, &nobody).await;
    assert_eq!(first.status, 404);
    for id in [game.id.as_str(), unknown, "not-a-game"] {
        for token in [nobody.as_str(), other.host(), "not a token"] {
            let reply = invites(&server, id, token).await;
            assert_eq!(
                (reply.status, &reply.body),
                (404, &first.body),
                "{id} {token}"
            );
        }
    }

    // No credential at all reads alike for a game that is there and one that is not.
    let bare = invites(&server, &game.id, "").await;
    assert!(bare.status >= 400, "{}", bare.text());
    let other = invites(&server, unknown, "").await;
    assert_eq!((bare.status, bare.body), (other.status, other.body));
}

#[tokio::test]
async fn a_started_game_and_a_closed_one_have_none() {
    let server = server().await;
    let started = lobby::make(server.addr, "Ann", 2, 2, "invite").await;
    lobby::start(&server.registry, &started.id, 2).await;
    let reply = invites(&server, &started.id, started.host()).await;
    assert_eq!(
        (reply.status, reply.error_code().as_str()),
        (409, "started")
    );
    holds_no_secret(&reply.text(), &started);

    let closed = lobby::make(server.addr, "Ann", 2, 1, "invite").await;
    let path = format!("/api/games/{}", closed.id);
    let host = bearer(closed.host());
    let gone = call(
        server.addr,
        "DELETE",
        &path,
        None,
        &[("Authorization", &host)],
    )
    .await;
    assert_eq!(gone.status, 204);
    assert_eq!(
        invites(&server, &closed.id, closed.host()).await.status,
        404
    );
}

/// `text` holds neither the code of `game` nor any of its tokens.
fn holds_no_secret(text: &str, game: &Made) {
    let shown = format!("{}-{}", &game.code[..4], &game.code[4..]);
    assert!(
        !text.contains(&game.code) && !text.contains(&shown),
        "the code is in {text}"
    );
    for (seat, token) in game.tokens.iter().enumerate() {
        assert!(
            !text.contains(token.as_str()),
            "the token of seat {seat} is in {text}"
        );
    }
}

#[tokio::test]
async fn no_other_answer_and_no_log_line_holds_them() {
    let logs = common::capture_logs();
    let server = server().await;
    let game = lobby::make(server.addr, "Ann", 4, 2, "public").await;
    assert_eq!(invites(&server, &game.id, game.host()).await.status, 200);

    let guest = join(server.addr, &game.id, &json!({ "name": "Bo" }), &[]).await;
    holds_no_secret(&guest.text(), &game);
    let token = guest.json()["token"].as_str().unwrap().to_owned();
    invites(&server, &game.id, &token).await;
    holds_no_secret(&lobbies(server.addr, &[]).await.text(), &game);
    for who in [None, Some(token.as_str()), Some(game.tokens[1].as_str())] {
        let header = who.map(bearer);
        let headers: Vec<(&str, &str)> = header
            .iter()
            .map(|h| ("Authorization", h.as_str()))
            .collect();
        let path = format!("/api/games/{}", game.id);
        let reply = call(server.addr, "GET", &path, None, &headers).await;
        assert_eq!(reply.status, 200);
        holds_no_secret(&reply.text(), &game);
    }
    // What the guest's socket is told of the lobby.
    let mut socket = net::connect(server.addr, &game.id, &token).await;
    let welcome = socket.welcome(&game.id).await;
    assert_eq!(welcome.index(), 2);
    let roster = socket.message().await;
    holds_no_secret(&serde_json::to_string(&roster).unwrap(), &game);
    holds_no_secret(&format!("{roster:?}"), &game);

    let logged = String::from_utf8_lossy(&logs.lock().unwrap()).into_owned();
    assert!(logged.contains(&game.id), "the game was logged at all");
    holds_no_secret(&logged, &game);
}
