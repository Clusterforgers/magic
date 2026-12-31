//! Goal: a player opens from a step of a replay a game of its own that begins there: in their old seat, with everything
//! on the table as the film shows it, the hands of the others hidden and the libraries in another order; against bots it
//! begins at once, a friend comes by the code, an account that sat there gets its own seat, and the waiting lobby finds
//! its position again after a restart. The game says where it comes from, counts in no statistics and leaves the old one
//! as it was. Who held no seat learns nothing, and a step it cannot begin at is refused with a sentence.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_engine::zones::Zone;
use mtg_protocol::rest::{GameInfo, NextGame, PlayOnOffer};
use mtg_protocol::{ClientMessage, Replay, ServerMessage, StateView};
use mtg_server::config::ServerConfig;
use mtg_server::{GameId, GameRecords, migrate};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::Client;
use crate::common::bot::{Bot, play_table};
use crate::net::{
    Browser, PASSWORD, Reply, TestServer, bot_config, get, open, register, table_config,
};

async fn start(pool: &PgPool) -> TestServer {
    start_with(pool, bot_config()).await
}

async fn start_with(pool: &PgPool, mut config: ServerConfig) -> TestServer {
    migrate(pool).await.unwrap();
    config.auth.limits.register_per_ip = 10_000;
    TestServer::start_on(pool.clone(), config).await
}

/// Ann and Bo, a duel of theirs that is over, and its id.
async fn evening(server: &TestServer, seed: u64) -> (Browser, Browser, String) {
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bo = register(server.addr, "Bob", PASSWORD).await;
    let body = json!({ "format": "normal", "seats": [
        { "name": "Ann", "deck": "mono-green" },
        { "name": "Bob", "deck": "mono-red" },
    ]});
    let (game, tokens) = ann.create_game(server.addr, &body).await;
    let path = format!("/ws/{game}/{}", tokens[1]);
    let mut socket = open(server.addr, &path, &[("Cookie", &bo.cookie)]).await;
    socket.welcome(&game).await;
    drop(socket);
    let handle = server.registry.handle(game.parse().unwrap()).unwrap();
    play_table(&handle, 2, seed).await;
    (ann, bo, game)
}

/// What `seat` sees after each step of the replay.
async fn film(server: &TestServer, who: &Browser, game: &str, seat: usize) -> Vec<StateView> {
    let mut views: Vec<StateView> = Vec::new();
    for page in 0.. {
        let path = format!("/api/games/{game}/replay?seat={seat}&page={page}");
        let answer = who.get(server.addr, &path).await;
        assert_eq!(answer.status, 200, "{}", answer.text());
        let replay: Replay = serde_json::from_slice(&answer.body).unwrap();
        for batch in &replay.steps {
            let mut view = views.last().cloned();
            match &mut view {
                None => view = StateView::from_first_batch(batch),
                Some(view) => view.apply(batch),
            }
            views.push(view.unwrap());
        }
        if views.len() >= usize::try_from(replay.total).unwrap() {
            break;
        }
    }
    views
}

/// Whether a creature on the table has damage that kills it.
fn kills(view: &StateView) -> bool {
    view.objects.iter().any(|object| {
        let damage = object.permanent.as_ref().map_or(0, |state| state.damage);
        let dies = |toughness| damage > 0 && i64::from(damage) >= i64::from(toughness);
        object.toughness.is_some_and(dies)
    })
}

/// The table `seat` finds in a game that goes on from `step` of the replay: that of the step, and for one that ends on
/// the damage of a combat the table after it at the same moment of the turn, for the creatures it killed die before
/// anyone acts (CR 704.3).
async fn filmed(
    server: &TestServer,
    who: &Browser,
    game: &str,
    seat: usize,
    step: u32,
) -> StateView {
    let mut views = film(server, who, game, seat).await;
    let step = usize::try_from(step).unwrap();
    let turn = views[step].table.turn.clone();
    let after = step + usize::from(kills(&views[step]));
    let mut view = views.swap_remove(after);
    view.table.turn = turn;
    view
}

/// What a seat sees of the table: every known card with its zone, the lives, the turn and how many cards the zones hold.
/// The ids of cards nobody knows are left out, for the libraries are dealt anew.
fn seen(view: &StateView) -> Value {
    let mut cards: Vec<String> = view
        .objects
        .iter()
        .filter(|object| !matches!(object.zone, Zone::Library(_)) && !object.name.is_empty())
        .map(|object| {
            format!(
                "{:?} {} {:?} {:?}",
                object.zone, object.name, object.id, object.controller
            )
        })
        .collect();
    cards.sort();
    let players: Vec<Value> = view
        .table
        .players
        .iter()
        .map(|player| {
            let mut player = serde_json::to_value(player).unwrap();
            let clock = player.as_object_mut().unwrap();
            clock.remove("turn_time_ms");
            clock.remove("turn_time_running");
            player
        })
        .collect();
    json!({ "cards": cards, "players": players, "turn": view.table.turn })
}

/// The first view a seat is sent once the game runs.
async fn first_view(client: &mut Client) -> StateView {
    client
        .until(|message| match message {
            ServerMessage::Snapshot { state, .. } => Some(StateView::clone(state)),
            _ => None,
        })
        .await
}

async fn offer(server: &TestServer, who: &Browser, game: &str) -> PlayOnOffer {
    let path = format!("/api/games/{game}/play-on");
    let reply = who.get(server.addr, &path).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    serde_json::from_slice(&reply.body).unwrap()
}

async fn ask(server: &TestServer, who: &Browser, game: &str, body: &Value) -> Reply {
    let path = format!("/api/games/{game}/play-on");
    who.post(server.addr, &path, &body.to_string()).await
}

async fn opened(server: &TestServer, who: &Browser, game: &str, body: &Value) -> NextGame {
    let reply = ask(server, who, game, body).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    serde_json::from_slice(&reply.body).unwrap()
}

async fn info(server: &TestServer, game: &str) -> GameInfo {
    let reply = get(server.addr, &format!("/api/games/{game}")).await;
    assert_eq!(reply.status, 200, "{}", reply.text());
    serde_json::from_slice(&reply.body).unwrap()
}

/// The log of a stored game.
async fn log(pool: &PgPool, game: &str) -> Vec<Value> {
    sqlx::query_scalar("SELECT event FROM game_events WHERE game_id = $1::uuid ORDER BY seq")
        .bind(game)
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_player_goes_on_from_any_step_against_bots(pool: PgPool) {
    // A bot starts with the game, before the player's page is there: it waits, so the first view is the step itself.
    let slow_bots = ServerConfig {
        bot_delay: Duration::from_secs(600),
        ..table_config()
    };
    let server = start_with(&pool, slow_bots).await;
    let (ann, bo, game) = evening(&server, 5).await;
    let told = offer(&server, &ann, &game).await;
    let head = ann
        .get(server.addr, &format!("/api/games/{game}/replay/head"))
        .await
        .json();
    let total = u32::try_from(head["total"].as_u64().unwrap()).unwrap();
    assert_eq!(told.seat, PlayerId::from_index(0));
    // The last step ends the game, and the one before may hold the damage that does.
    assert!([total - 1, total - 2].contains(&told.until));
    assert!(told.why.contains("over"), "{}", told.why);
    let seats: Vec<_> = told
        .seats
        .iter()
        .map(|seat| (seat.name.as_str(), seat.bot))
        .collect();
    assert_eq!(seats, [("Ann", false), ("Bob", false)]);
    let before = log(&pool, &game).await;
    let views = film(&server, &ann, &game, 0).await;
    let deadly = views.iter().position(kills).unwrap();

    // Either player goes on, each from the seat they had.
    let steps = [
        (&ann, 0, 0),
        (&ann, 0, total / 3),
        (&bo, 1, total / 2),
        (&ann, 0, u32::try_from(deadly).unwrap()),
        (&ann, 0, told.until - 1),
    ];
    for (who, seat, step) in steps {
        let body = json!({ "step": step, "level": "easy" });
        let next = opened(&server, who, &game, &body).await;
        assert_eq!(next.seat.index(), seat);
        assert_ne!(next.game, game);
        let id: GameId = next.game.parse().unwrap();
        let handle = server.registry.handle(id).unwrap();
        let mut client = Client::join(&handle, seat).await;
        client.say(&handle, ClientMessage::Ready).await;
        let view = first_view(&mut client).await;
        let film = filmed(&server, who, &game, seat, step).await;
        assert_eq!(seen(&view), seen(&film), "step {step}");
        let other = PlayerId::from_index(1 - seat);
        assert!(
            view.objects
                .iter()
                .filter(|object| object.zone == Zone::Hand(other))
                .all(|object| object.name.is_empty())
        );
        let there = info(&server, &next.game).await;
        let from = there.from.unwrap();
        assert_eq!((from.game, from.step), (game.clone(), step));
        assert_eq!(there.host.unwrap_or(PlayerId::from_index(0)).index(), seat);
        assert!(there.started);
        assert!(
            there.seats[1 - seat].name.ends_with(" (bot)"),
            "{:?}",
            there.seats
        );
    }
    // The old game is what it was, and its replay too.
    assert_eq!(log(&pool, &game).await, before);
    assert_eq!(offer(&server, &ann, &game).await, told);
}

#[sqlx::test(migrations = false)]
async fn the_new_game_is_played_out_and_counts_nowhere(pool: PgPool) {
    let server = start(&pool).await;
    let (ann, _, game) = evening(&server, 6).await;
    let body = json!({ "step": 30, "level": "easy" });
    let next = opened(&server, &ann, &game, &body).await;
    let handle = server.registry.handle(next.game.parse().unwrap()).unwrap();
    // The server's bot plays Bob; this one plays Ann, and gives up after a while.
    let mut bot = Bot::join(&handle, 0, 3).await;
    bot.concede_at = Some(12);
    handle
        .send(PlayerId::from_index(0), ClientMessage::Ready)
        .await
        .unwrap();
    let played = tokio::time::timeout(Duration::from_secs(90), bot.play(handle)).await;
    assert!(played.is_ok(), "the game never ended");

    let facts = "SELECT count(*) FROM game_facts WHERE game_id = $1::uuid AND version > 0";
    let counted = async |game: &str| -> i64 {
        sqlx::query_scalar(facts)
            .bind(game)
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let films = "SELECT count(*) FROM game_films WHERE game_id = $1::uuid";
    for _ in 0..600 {
        let film: i64 = sqlx::query_scalar(films)
            .bind(&next.game)
            .fetch_one(&pool)
            .await
            .unwrap();
        if film == 1 && counted(&game).await == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!((counted(&game).await, counted(&next.game).await), (1, 0));
    let circle = ann.get(server.addr, "/api/stats").await.json();
    assert!(!circle.to_string().contains(&next.game));

    let games = ann.games(server.addr).await;
    let row = |id: &str| games.iter().find(|row| row["game"] == id).unwrap().clone();
    assert_eq!(row(&next.game)["from"]["game"], json!(game));
    assert_eq!(row(&next.game)["from"]["step"], json!(30));
    assert!(row(&game).get("from").is_none());
    // Its own replay holds the whole game, and can be played on again.
    assert!(offer(&server, &ann, &next.game).await.until > 30);
}

#[sqlx::test(migrations = false)]
async fn a_friend_comes_by_the_code_also_after_a_restart(pool: PgPool) {
    let mut server = start(&pool).await;
    let (ann, bo, game) = evening(&server, 7).await;
    // Bo opens it, so the host sits at seat 1 and Ann's seat waits for a friend.
    let step = 25;
    let body = json!({ "step": step, "friends": [0], "level": "normal" });
    let next = opened(&server, &bo, &game, &body).await;
    assert_eq!(next.seat.index(), 1);
    let before = GameRecords::new(pool.clone())
        .get(next.game.parse().unwrap())
        .await
        .unwrap()
        .unwrap();
    server.shutdown();
    server.finished().await.unwrap();
    server = start(&pool).await;
    let there = info(&server, &next.game).await;
    assert_eq!(there.host, Some(PlayerId::from_index(1)));
    assert_eq!(there.from.unwrap().step, step);
    assert!(!there.started);
    let after = GameRecords::new(pool.clone())
        .get(next.game.parse().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!((before.recipe, before.origin), (after.recipe, after.origin));

    // The host has the code; the decks stay what they were.
    let invites = format!("/api/games/{}/invites", next.game);
    let code = bo.get(server.addr, &invites).await.json()["code"].clone();
    assert!(code.is_string(), "{code}");
    let join = json!({ "code": code, "name": "Ann" }).to_string();
    let joined = ann.post(server.addr, "/api/join", &join).await;
    assert_eq!(joined.status, 200, "{}", joined.text());
    assert_eq!(joined.json()["seat"], 0);
    let deck = format!("/api/games/{}/seats/0/deck", next.game);
    let fixed = ann.put(server.addr, &deck, r#"{"deck":"mono-red"}"#).await;
    assert!(fixed.status >= 400, "{}", fixed.text());

    let handle = server.registry.handle(next.game.parse().unwrap()).unwrap();
    let mut clients = [
        Client::join(&handle, 0).await,
        Client::join(&handle, 1).await,
    ];
    for client in &clients {
        client.say(&handle, ClientMessage::Ready).await;
    }
    for (seat, client) in clients.iter_mut().enumerate() {
        let view = first_view(client).await;
        let film = filmed(&server, &ann, &game, seat, step).await;
        assert_eq!(seen(&view), seen(&film), "seat {seat}");
    }
}

#[sqlx::test(migrations = false)]
async fn what_cannot_be_played_on_is_refused(pool: PgPool) {
    let server = start(&pool).await;
    let (ann, _, game) = evening(&server, 8).await;
    let cy = register(server.addr, "Cyd", PASSWORD).await;
    let path = format!("/api/games/{game}/play-on");
    let good = json!({ "step": 3, "level": "easy" });
    for who in [&cy, &ann] {
        let game = if who.username == ann.username {
            "00000000-0000-4000-8000-000000000001"
        } else {
            game.as_str()
        };
        let reply = ask(&server, who, game, &good).await;
        assert_eq!(reply.status, 404, "{}", reply.text());
        let reply = who
            .get(server.addr, &format!("/api/games/{game}/play-on"))
            .await;
        assert_eq!(reply.status, 404, "{}", reply.text());
    }
    assert_eq!(get(server.addr, &path).await.status, 401);

    let until = offer(&server, &ann, &game).await.until;
    for step in [until, until + 1, u32::MAX] {
        let body = json!({ "step": step, "level": "easy" });
        let reply = ask(&server, &ann, &game, &body).await;
        assert_eq!(
            (reply.status, reply.error_code().as_str()),
            (409, "not_from_here")
        );
    }
    for body in [
        json!({ "step": 3, "level": "godlike" }),
        json!({ "step": 3, "level": "easy", "friends": [0] }),
        json!({ "step": 3, "level": "easy", "friends": [2] }),
        json!({ "step": 3, "level": "easy", "seed": 1 }),
        json!({ "level": "easy" }),
    ] {
        let reply = ask(&server, &ann, &game, &body).await;
        assert!(
            (400..=422).contains(&reply.status),
            "{body}: {}",
            reply.text()
        );
    }
    // A running game has no replay to go on from.
    let next = opened(&server, &ann, &game, &good).await;
    let path = format!("/api/games/{}/play-on", next.game);
    assert_eq!(ann.get(server.addr, &path).await.status, 404);
}
