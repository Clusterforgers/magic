//! Goal: who may see a hand by watching, over real sockets on Postgres: an account that holds or has held a seat of a game watches the table's side only, whatever it asks and on however many connections, also once it sits down while it watches, by its own seat or through somebody's link, and after a restart; everyone else changes sides freely; the account's "Spectators see my hand" is what its new games start with, in the lobby and through a seat link, a guest's holds for the game, and both a hand hidden in the lobby and one hidden in the game are still hidden after a restart, and shown again by whoever sits down next.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::net;

use mtg_core::ids::PlayerId;
use mtg_protocol::{ClientMessage, ServerMessage, WatchSide};
use mtg_server::{GameHandle, Registry, ServerConfig, migrate};
use net::{Browser, PASSWORD, TestServer, WsClient, bot_config, open, register};
use serde_json::{Value, json};
use sqlx::PgPool;

fn config() -> ServerConfig {
    let mut config = bot_config();
    config.auth.limits.register_per_ip = 10_000;
    config.auth.limits.lobby_requests_per_ip = 10_000;
    config
}

async fn start(pool: &PgPool) -> TestServer {
    migrate(pool).await.unwrap();
    TestServer::start_on(pool.clone(), config()).await
}

fn two_seats() -> Value {
    json!({ "format": "normal", "visibility": "public", "seats": [
        { "name": "Host", "deck": "mono-green" },
        { "name": "Friend", "deck": "mono-red" },
    ]})
}

fn handle_of(registry: &Registry, game: &str) -> GameHandle {
    registry.handle(game.parse().unwrap()).unwrap()
}

async fn run(registry: &Registry, game: &str) {
    let handle = handle_of(registry, game);
    for seat in [0, 1] {
        handle
            .send(PlayerId(seat), ClientMessage::Ready)
            .await
            .unwrap();
    }
    assert!(handle.status().await.unwrap().started);
}

/// What a spectator was last shown: its side, whether the table's is all it gets, whose hands it sees and who hides.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    side: Option<PlayerId>,
    table_only: bool,
    hands: Vec<PlayerId>,
    hiding: Vec<PlayerId>,
}

fn seen(side: Option<u64>, table_only: bool, hands: &[u64], hiding: &[u64]) -> Seen {
    let seats = |numbers: &[u64]| numbers.iter().copied().map(PlayerId).collect();
    Seen {
        side: side.map(PlayerId),
        table_only,
        hands: seats(hands),
        hiding: seats(hiding),
    }
}

/// Reads until the spectator is shown the game anew.
async fn shown(client: &mut WsClient) -> Seen {
    let mut place = None;
    loop {
        match client.message().await {
            ServerMessage::Watching { side, table_only } => place = Some((side, table_only)),
            ServerMessage::Snapshot { state, .. } => {
                let (side, table_only) = place.expect("its place comes first");
                let table = &state.table;
                assert!(table.spectator);
                return Seen {
                    side,
                    table_only,
                    hands: table
                        .players
                        .iter()
                        .filter(|player| player.hand.cards.is_some())
                        .map(|player| player.seat)
                        .collect(),
                    hiding: table.hiding.clone(),
                };
            }
            ServerMessage::Events(_) => assert!(place.is_none(), "a batch before its view"),
            _ => {}
        }
    }
}

async fn watch(server: &TestServer, game: &str, browser: &Browser) -> (WsClient, Seen) {
    let cookie = [("Cookie", browser.cookie.as_str())];
    let mut client = open(server.addr, &format!("/ws/{game}/watch"), &cookie).await;
    client.welcome(game).await;
    let first = shown(&mut client).await;
    (client, first)
}

async fn turn(client: &mut WsClient, side: WatchSide) -> Seen {
    client.send(&ClientMessage::WatchFrom { side }).await;
    shown(client).await
}

/// Has the client ask for a side it is refused, and shows that nothing but what it had follows: the next hide of `seat`
/// still finds it at the table.
async fn asks_in_vain(client: &mut WsClient, handle: &GameHandle, seat: u64) {
    let side = WatchSide::Player(PlayerId(seat));
    client.send(&ClientMessage::WatchFrom { side }).await;
    for on in [true, false] {
        handle
            .send(PlayerId(1 - seat), ClientMessage::HideHand { on })
            .await
            .unwrap();
        let hiding: &[u64] = if on { &[1 - seat] } else { &[] };
        assert_eq!(shown(client).await, seen(None, true, &[], hiding));
    }
}

async fn setting(server: &TestServer, browser: &Browser) -> bool {
    let reply = browser.get(server.addr, "/api/me/watching").await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    reply.json()["show_hand"].as_bool().unwrap()
}

async fn set(server: &TestServer, browser: &Browser, on: bool) {
    let body = json!({ "show_hand": on }).to_string();
    let reply = browser.put(server.addr, "/api/me/watching", &body).await;
    assert_eq!(
        (reply.status, reply.json()["show_hand"].as_bool()),
        (200, Some(on))
    );
}

#[sqlx::test(migrations = false)]
async fn a_stranger_changes_sides_and_an_account_of_the_game_stays_at_the_table(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let eve = register(server.addr, "Eve", PASSWORD).await;
    let (game, _) = ann.create_game(server.addr, &two_seats()).await;
    run(&server.registry, &game).await;
    let handle = handle_of(&server.registry, &game);

    let (mut stranger, first) = watch(&server, &game, &eve).await;
    assert_eq!(first, seen(Some(0), false, &[0], &[]));
    let one = WatchSide::Player(PlayerId(1));
    assert_eq!(
        turn(&mut stranger, one).await,
        seen(Some(1), false, &[1], &[])
    );
    assert_eq!(
        turn(&mut stranger, WatchSide::Table).await,
        seen(None, false, &[], &[])
    );

    // Her own game, on two connections, from another browser signed in as she is.
    let again = net::login(server.addr, "Ann", PASSWORD).await;
    for browser in [&ann, &again] {
        let (mut own, first) = watch(&server, &game, browser).await;
        assert_eq!(first, seen(None, true, &[], &[]));
        asks_in_vain(&mut own, &handle, 1).await;
    }
}

#[sqlx::test(migrations = false)]
async fn who_sits_down_while_watching_loses_the_side(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let eve = register(server.addr, "Eve", PASSWORD).await;
    let cookie = [("Cookie", eve.cookie.as_str())];
    // Through the link of a free seat, which the account then holds, and through the link of Ann's.
    for link in [1, 0] {
        let (game, tokens) = ann.create_game(server.addr, &two_seats()).await;
        run(&server.registry, &game).await;
        let handle = handle_of(&server.registry, &game);
        let (mut watching, first) = watch(&server, &game, &eve).await;
        assert_eq!(first.hands, [PlayerId(0)]);
        // A socket that is let in now and says nothing until the account has sat down.
        let mut silent = open(server.addr, &format!("/ws/{game}/watch"), &cookie).await;
        let path = format!("/ws/{game}/{}", tokens[link]);
        let sat = net::try_open(server.addr, &path, &cookie).await;
        if link == 1 {
            sat.unwrap().welcome(&game).await;
        }
        assert_eq!(shown(&mut watching).await, seen(None, true, &[], &[]));
        silent.welcome(&game).await;
        assert_eq!(shown(&mut silent).await, seen(None, true, &[], &[]));
        asks_in_vain(&mut watching, &handle, 0).await;
        let (_, second) = watch(&server, &game, &eve).await;
        assert_eq!(second, seen(None, true, &[], &[]));
    }
}

#[sqlx::test(migrations = false)]
async fn a_hidden_hand_and_who_held_a_seat_survive_a_restart(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let eve = register(server.addr, "Eve", PASSWORD).await;
    let (game, _) = ann.create_game(server.addr, &two_seats()).await;
    // One hides in the lobby, one in the game, and one hides and shows again.
    let hide = |seat: u64, on: bool| {
        let handle = handle_of(&server.registry, &game);
        async move {
            handle
                .send(PlayerId(seat), ClientMessage::HideHand { on })
                .await
                .unwrap();
            handle.status().await.unwrap();
        }
    };
    hide(0, true).await;
    run(&server.registry, &game).await;
    hide(1, true).await;
    hide(1, false).await;
    drop(server);

    let server = TestServer::start_on(pool.clone(), config()).await;
    server.registry.resume().await.unwrap();
    let (mut stranger, first) = watch(&server, &game, &eve).await;
    assert_eq!(first, seen(Some(1), false, &[1], &[0]));
    assert_eq!(
        turn(&mut stranger, WatchSide::Player(PlayerId(0))).await,
        seen(Some(0), false, &[], &[0])
    );
    let (_, own) = watch(&server, &game, &ann).await;
    assert_eq!(own, seen(None, true, &[], &[0]));
}

#[sqlx::test(migrations = false)]
async fn the_accounts_setting_is_what_a_new_game_starts_with(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bob = register(server.addr, "Bob", PASSWORD).await;
    let eve = register(server.addr, "Eve", PASSWORD).await;
    assert!(setting(&server, &ann).await, "a hand is open by default");
    let (before, _) = ann.create_game(server.addr, &two_seats()).await;
    set(&server, &ann, false).await;
    set(&server, &bob, false).await;
    assert!(!setting(&server, &ann).await);
    assert!(setting(&server, &eve).await, "each account has its own");

    // Ann as the host, Bob through a link, Eve as somebody who shows, a guest.
    for (friend, hiding) in [
        (Some(&bob), &[0, 1][..]),
        (Some(&eve), &[0][..]),
        (None, &[0][..]),
    ] {
        let (game, tokens) = ann.create_game(server.addr, &two_seats()).await;
        let cookie: Vec<_> = friend
            .map(|browser| ("Cookie", browser.cookie.as_str()))
            .into_iter()
            .collect();
        let path = format!("/ws/{game}/{}", tokens[1]);
        let mut joined = open(server.addr, &path, &cookie).await;
        joined.welcome(&game).await;
        run(&server.registry, &game).await;
        let watcher = register(server.addr, &format!("W{}", &game[..8]), PASSWORD).await;
        let (_, first) = watch(&server, &game, &watcher).await;
        let hiding: Vec<_> = hiding.iter().copied().map(PlayerId).collect();
        assert_eq!(first.hiding, hiding);
    }

    // What was under way keeps what it had, and changing it in a game leaves the account's alone.
    run(&server.registry, &before).await;
    let (_, first) = watch(&server, &before, &eve).await;
    assert_eq!(first.hiding, []);
    handle_of(&server.registry, &before)
        .send(PlayerId(0), ClientMessage::HideHand { on: true })
        .await
        .unwrap();
    set(&server, &ann, true).await;
    assert!(setting(&server, &ann).await);
    let (_, still) = watch(&server, &before, &eve).await;
    assert_eq!(still.hiding, [PlayerId(0)]);
}

#[sqlx::test(migrations = false)]
async fn the_setting_is_for_accounts_and_takes_only_itself(pool: PgPool) {
    let server = start(&pool).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    assert_eq!(net::get(server.addr, "/api/me/watching").await.status, 401);
    let guest = net::request(server.addr, "PUT", "/api/me/watching", &[], b"{}").await;
    assert_eq!(guest.status, 401);
    for body in ["", "{}", r#"{"show_hand":1}"#, r#"{"show_hand":null}"#] {
        let reply = ann.put(server.addr, "/api/me/watching", body).await;
        assert!(
            (400..500).contains(&reply.status),
            "{body}: {}",
            reply.status
        );
    }
    assert!(setting(&server, &ann).await);
}
