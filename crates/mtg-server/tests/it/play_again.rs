//! Goal: a finished game is played again by any of its players: the first press opens one invite-only lobby with the same seats, names, neighbours, decks, bots, format, house rules and teams, the presser is its host, every old token opens its new seat there and nobody is ready or moved; the others find that lobby and no second one, however many press at once, also from an older game of the evening; a seat given up is not handed back; a stranger, a bot's token, an unknown game and a game that is not over open nothing, a lesson is not played again, and the presses of one address are limited.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_protocol::ClientMessage;
use rstest::rstest;
use serde_json::{Value, json};

use crate::net::lobby::{self, bearer, call, post_as};
use crate::net::{self, Reply, TestServer, bot_config};

const PEOPLE: [&str; 4] = ["Ada", "Bo", "Cy", "Dee"];

async fn server() -> TestServer {
    let mut config = bot_config();
    config.auth.limits.again_per_ip = 1000;
    TestServer::start(config).await
}

/// A game of `seats` people, on the two built-in decks in turn, with `rules`; the last `bots` seats are bots.
async fn made(
    server: &TestServer,
    seats: usize,
    bots: usize,
    rules: Value,
) -> (String, Vec<String>) {
    let decks = ["mono-green", "mono-red"];
    let seats: Vec<Value> = (0..seats)
        .map(|n| {
            let mut seat = json!({ "name": PEOPLE[n], "deck": decks[n % 2] });
            if n >= seats - bots {
                seat["bot"] = json!(true);
                seat["level"] = json!("hard");
            }
            seat
        })
        .collect();
    let body = json!({ "format": "normal", "house_rules": rules, "seats": seats });
    net::create_game(server.addr, body).await
}

/// Starts `game` and ends it: everybody but seat 0 concedes.
async fn finish(server: &TestServer, game: &str, seats: usize) {
    lobby::start(&server.registry, game, seats).await;
    let handle = server.registry.handle(game.parse().unwrap()).unwrap();
    for seat in 1..seats {
        let seat = PlayerId::from_index(seat);
        handle.send(seat, ClientMessage::Concede).await.unwrap();
    }
    assert!(handle.status().await.unwrap().result.is_some());
}

async fn again(server: &TestServer, game: &str, token: &str) -> Reply {
    post_as(server.addr, &format!("/api/games/{game}/again"), token).await
}

async fn next(server: &TestServer, game: &str, token: &str) -> Value {
    let path = format!("/api/games/{game}/next");
    let headers = [("Authorization", bearer(token))];
    let headers: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let reply = call(server.addr, "GET", &path, None, &headers).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    reply.json()["next"].clone()
}

async fn info(server: &TestServer, game: &str) -> Value {
    let path = format!("/api/games/{game}");
    call(server.addr, "GET", &path, None, &[]).await.json()
}

fn names(info: &Value) -> Vec<&str> {
    let seats = info["seats"].as_array().unwrap();
    seats.iter().map(|s| s["name"].as_str().unwrap()).collect()
}

/// The rules a quick game is made with stay with its table.
#[rstest]
#[case::nothing_said(json!({}), Value::Null)]
#[case::free_new_hands(json!({ "free_mulligans": 100 }), json!({ "free_mulligans": 100 }))]
#[case::lists_hidden(json!({ "open_decks": false }), json!({ "open_decks": false }))]
#[tokio::test]
async fn the_next_game_has_the_new_hands_and_the_deck_lists_of_the_last(
    #[case] rules: Value,
    #[case] kept: Value,
) {
    let server = server().await;
    let (game, tokens) = made(&server, 2, 1, rules).await;
    finish(&server, &game, 2).await;
    let table = again(&server, &game, &tokens[0]).await.json();
    let told = info(&server, table["game"].as_str().unwrap()).await;
    assert_eq!(told["house_rules"], kept);
}

#[rstest]
#[case::two(2, 0)]
#[case::four(4, 1)]
#[case::the_host_presses(3, 0)]
#[tokio::test]
async fn the_table_meets_again_with_whoever_presses_as_its_host(
    #[case] seats: usize,
    #[case] presser: usize,
) {
    let server = server().await;
    let rules = json!({ "starting_life": 30, "handicaps": [{ "seat": 0, "starting_life": 11 }] });
    let (game, tokens) = made(&server, seats, 0, rules).await;
    finish(&server, &game, seats).await;
    for token in &tokens {
        assert_eq!(next(&server, &game, token).await, Value::Null);
    }

    let reply = again(&server, &game, &tokens[presser]).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    let table = reply.json();
    let new = table["game"].as_str().unwrap().to_owned();
    assert_eq!(table["seat"], 0);

    let told = info(&server, &new).await;
    let mut expected = PEOPLE[..seats].to_vec();
    expected.rotate_left(presser);
    assert_eq!(names(&told), expected);
    assert_eq!(told["visibility"], "invite");
    assert_eq!(told["ready"], json!([]));
    assert_eq!(told["started"], false);
    assert_eq!(told["house_rules"]["starting_life"], 30);
    // What was set for a player follows them to their new seat.
    assert_eq!(
        told["house_rules"]["handicaps"][0]["seat"],
        (seats - presser) % seats
    );

    // Every old token opens the seat that carries its player's name.
    for (old, token) in tokens.iter().enumerate() {
        let seat = next(&server, &game, token).await["seat"].as_u64().unwrap();
        assert_eq!(expected[usize::try_from(seat).unwrap()], PEOPLE[old]);
        let mut socket = net::connect(server.addr, &new, token).await;
        assert_eq!(socket.welcome(&new).await.get(), seat);
    }
    // Everybody has the deck they played, so Ready is all it takes.
    lobby::start(&server.registry, &new, seats).await;
}

#[tokio::test]
async fn presses_at_once_meet_at_one_table() {
    let server = server().await;
    let (game, tokens) = made(&server, 4, 0, json!({})).await;
    finish(&server, &game, 4).await;
    let (a, b, c, d) = tokio::join!(
        again(&server, &game, &tokens[3]),
        again(&server, &game, &tokens[1]),
        again(&server, &game, &tokens[0]),
        again(&server, &game, &tokens[3]),
    );
    let tables: Vec<Value> = [a, b, c, d].iter().map(Reply::json).collect();
    assert!(
        tables.iter().all(|t| t["game"] == tables[0]["game"]),
        "{tables:?}"
    );
    assert_eq!(server.registry.len(), 2);
}

#[tokio::test]
async fn the_others_hear_who_is_in_and_an_older_game_leads_to_the_newest_table() {
    let server = server().await;
    let (first, tokens) = made(&server, 3, 1, json!({})).await;
    finish(&server, &first, 3).await;
    let second = again(&server, &first, &tokens[1]).await.json()["game"].clone();
    let second = second.as_str().unwrap();
    let mut socket = net::connect(server.addr, second, &tokens[1]).await;
    socket.welcome(second).await;
    // The bot is at the table too, and no news.
    // The table says who is connected a moment after its welcome.
    let mut heard = next(&server, &first, &tokens[0]).await;
    for _ in 0..200 {
        if heard["here"] != json!([]) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        heard = next(&server, &first, &tokens[0]).await;
    }
    assert_eq!(heard["here"], json!(["Bo"]));
    assert_eq!(heard["started"], false);
    assert_eq!(next(&server, &first, &tokens[1]).await["here"], json!([]));

    finish(&server, second, 3).await;
    let third = again(&server, &first, &tokens[0]).await.json();
    assert_ne!(third["game"], second);
    for token in &tokens[..2] {
        for old in [first.as_str(), second] {
            assert_eq!(next(&server, old, token).await["game"], third["game"]);
        }
    }
}

#[tokio::test]
async fn bots_keep_their_seat_and_teams_follow_their_players() {
    let server = server().await;
    let rules = json!({ "teams": { "mode": "two_headed_giant", "seats": [0, 0, 1, 1] } });
    let (game, tokens) = made(&server, 4, 1, rules).await;
    finish(&server, &game, 4).await;
    let table = again(&server, &game, &tokens[2]).await.json();
    let new = table["game"].as_str().unwrap();
    let told = info(&server, new).await;
    assert_eq!(names(&told)[..3], ["Cy", names(&told)[1], "Ada"]);
    assert_eq!(told["house_rules"]["teams"]["seats"], json!([1, 1, 0, 0]));
    // The bot sits down on its own and is ready.
    let handle = server.registry.handle(new.parse().unwrap()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while handle.status().await.unwrap().ready != [PlayerId(1)] {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_seat_given_up_is_gone_and_its_deck_with_a_built_in_list_stays() {
    let server = server().await;
    let (game, tokens) = made(&server, 3, 0, json!({})).await;
    finish(&server, &game, 3).await;
    let table = again(&server, &game, &tokens[0]).await.json();
    let new = table["game"].as_str().unwrap();
    // The host frees one seat, a player gives up another.
    let freed = post_as(
        server.addr,
        &format!("/api/games/{new}/seats/1/release"),
        &tokens[0],
    )
    .await;
    assert_eq!(freed.status, 204, "{}", freed.text());
    let left = post_as(server.addr, &format!("/api/games/{new}/leave"), &tokens[2]).await;
    assert_eq!(left.status, 204, "{}", left.text());
    for token in &tokens[1..] {
        assert_eq!(next(&server, &game, token).await, Value::Null);
        let reply = again(&server, &game, token).await;
        assert_eq!(
            (reply.status, reply.error_code().as_str()),
            (409, "seat_gone")
        );
    }
}

#[tokio::test]
async fn strangers_bots_and_unfinished_games_open_nothing() {
    let server = server().await;
    let (game, tokens) = made(&server, 3, 1, json!({})).await;
    let early = again(&server, &game, &tokens[0]).await;
    assert_eq!(
        (early.status, early.error_code().as_str()),
        (409, "not_over")
    );
    finish(&server, &game, 3).await;

    let unknown = "00000000-0000-4000-8000-000000000000";
    let stranger = "ab".repeat(32);
    let missing = again(&server, unknown, &stranger).await;
    assert_eq!(missing.status, 404);
    for reply in [
        again(&server, &game, &stranger).await,
        again(&server, &game, "no token").await,
        again(&server, &game, &tokens[2]).await,
    ] {
        assert_eq!((reply.status, reply.text()), (404, missing.text()));
    }
    assert_eq!(server.registry.len(), 1);

    // Once the table is open a stranger still hears nothing.
    assert_eq!(again(&server, &game, &tokens[0]).await.status, 200);
    let late = again(&server, &game, &stranger).await;
    assert_eq!((late.status, late.text()), (404, missing.text()));
    assert_eq!(next(&server, &game, &stranger).await, Value::Null);
    let nobody = call(
        server.addr,
        "GET",
        &format!("/api/games/{game}/next"),
        None,
        &[],
    )
    .await;
    assert_eq!(
        (nobody.status, nobody.json()["next"].clone()),
        (200, Value::Null)
    );
}

#[tokio::test]
async fn the_presses_of_one_address_are_limited() {
    let mut config = bot_config();
    config.auth.limits.again_per_ip = 2;
    let server = TestServer::start(config).await;
    let (game, tokens) = made(&server, 2, 0, json!({})).await;
    finish(&server, &game, 2).await;
    for _ in 0..2 {
        assert_eq!(again(&server, &game, &tokens[0]).await.status, 200);
    }
    let reply = again(&server, &game, &tokens[0]).await;
    assert_eq!(
        (reply.status, reply.error_code().as_str()),
        (429, "rate_limited")
    );
    assert!(reply.header("retry-after").is_some());
}

#[tokio::test]
async fn a_lesson_is_not_played_again() {
    let server = server().await;
    let made = net::post_json(server.addr, "/api/tutorial", "{}").await;
    let made = made.json();
    let (game, token) = (
        made["game"].as_str().unwrap(),
        made["token"].as_str().unwrap(),
    );
    let handle = server.registry.handle(game.parse().unwrap()).unwrap();
    handle
        .send(PlayerId(0), ClientMessage::Ready)
        .await
        .unwrap();
    handle
        .send(PlayerId(0), ClientMessage::Concede)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while handle.status().await.unwrap().result.is_none() {
            tokio::time::sleep(Duration::from_millis(20)).await;
            handle
                .send(PlayerId(0), ClientMessage::Concede)
                .await
                .unwrap();
        }
    })
    .await
    .unwrap();
    let reply = again(&server, game, token).await;
    assert_eq!(
        (reply.status, reply.error_code().as_str()),
        (409, "not_again")
    );
}
