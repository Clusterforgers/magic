//! Goal: `GET /api/games/{id}/replay?seat=N&page=P` gives a finished recorded game in pages of steps that fold into exactly seat N's view, its hand and nothing of another hand, for any signed-in account (the asker's own seat by default, else the first); a guest is refused (401) as for watching; an unknown, malformed or unfinished game, a seat or page it lacks are one 404; a seat that is no number is 400; a game stored before deck lists were open replays with them hidden and a later one with them open.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use crate::common::{self, Client};
use crate::net::{self, Browser, PASSWORD, TestServer, bot_config, register};
use mtg_core::ids::PlayerId;
use mtg_engine::zones::Zone;
use mtg_protocol::{ClientMessage, Replay, ServerMessage, StateView};
use mtg_server::{GameId, migrate};
use serde_json::json;
use sqlx::PgPool;

/// Plays seat 0 of `game` passively to the end while a bot plays seat 1.
async fn play_out(server: &TestServer, game: GameId) {
    let handle = server.registry.handle(game).unwrap();
    let mut me = Client::join(&handle, 0).await;
    me.say(&handle, ClientMessage::Ready).await;
    tokio::time::timeout(Duration::from_secs(600), async {
        loop {
            match me.inbox.recv().await.expect("the table closed seat 0") {
                ServerMessage::Decision { id, decision, .. } => {
                    let answer = common::passive(&decision);
                    me.say(
                        &handle,
                        ClientMessage::Answer {
                            decision: id,
                            answer,
                        },
                    )
                    .await;
                }
                ServerMessage::GameOver { .. } => return,
                _ => {}
            }
        }
    })
    .await
    .expect("the game ended");
}

/// Every page of the replay at `path` (a query already in it) as `client` gets it: the first page's head with all the
/// steps.
async fn whole(server: &TestServer, client: &Browser, path: &str) -> Replay {
    let mut replay: Option<Replay> = None;
    for page in 0.. {
        let answer = client
            .get(server.addr, &format!("{path}&page={page}"))
            .await;
        assert_eq!(answer.status, 200, "{path} page {page}: {}", answer.text());
        let mut part: Replay = serde_json::from_slice(&answer.body).unwrap();
        let have = replay.as_ref().map_or(0, |replay| replay.steps.len());
        assert_eq!(part.first as usize, have, "pages follow each other");
        match replay.as_mut() {
            Some(replay) => replay.steps.append(&mut part.steps),
            None => replay = Some(part),
        }
        let replay = replay.as_ref().unwrap();
        if replay.steps.len() >= replay.total as usize {
            break;
        }
    }
    replay.unwrap()
}

/// The views a replay's steps fold into, one after each step.
fn folds(replay: &Replay) -> Vec<StateView> {
    let mut view = StateView::from_first_batch(&replay.steps[0]).unwrap();
    let mut views = vec![view.clone()];
    for step in &replay.steps[1..] {
        view.apply(step);
        views.push(view.clone());
    }
    views
}

/// Whether some view names a card in `seat`'s hand.
fn names_a_hand_card(views: &[StateView], seat: PlayerId) -> bool {
    views.iter().any(|view| {
        view.objects
            .iter()
            .any(|object| object.zone == Zone::Hand(seat) && !object.name.is_empty())
    })
}

#[sqlx::test(migrations = false)]
async fn a_finished_game_replays_from_any_seat_with_its_hand_for_any_account(pool: PgPool) {
    migrate(&pool).await.unwrap();
    let config = mtg_server::ServerConfig {
        bot_delay: Duration::from_millis(5),
        fixed_seed: Some(21),
        ..bot_config()
    };
    let server = TestServer::start_on(pool.clone(), config).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let bob = register(server.addr, "Bob", PASSWORD).await;
    let body = json!({"format": "normal", "held": 2, "seats": [
        {"name": "Ann", "deck": "mono-green"},
        {"deck": "mono-red", "bot": true},
    ]});
    let created = ann.post(server.addr, "/api/games", &body.to_string()).await;
    assert_eq!(created.status, 201, "{}", created.text());
    let game: GameId = created.json()["game"].as_str().unwrap().parse().unwrap();
    let path = format!("/api/games/{game}/replay");
    for asked in [path.clone(), format!("{path}?seat=1")] {
        assert_eq!(
            bob.get(server.addr, &asked).await.status,
            404,
            "not finished yet: {asked}"
        );
    }

    play_out(&server, game).await;
    // The record is marked finished just after the end; ask until it is.
    let mut first = ann.get(server.addr, &path).await;
    for _ in 0..100 {
        if first.status == 200 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        first = ann.get(server.addr, &path).await;
    }
    assert_eq!(first.status, 200, "{}", first.text());
    let first: Replay = serde_json::from_slice(&first.body).unwrap();
    let (seat0, seat1) = (PlayerId::from_index(0), PlayerId::from_index(1));
    assert_eq!(
        (first.seat, first.viewer),
        (Some(seat0), seat0),
        "Ann's own seat"
    );
    assert_eq!(first.names, ["Ann", "Bot"]);
    assert!(first.result.is_some());
    assert_eq!(first.first, 0);
    let theirs: Replay = serde_json::from_slice(&bob.get(server.addr, &path).await.body).unwrap();
    assert_eq!(
        (theirs.seat, theirs.viewer),
        (None, seat0),
        "a stranger starts at the first seat"
    );
    assert_eq!(theirs.steps, first.steps);

    let guest = net::get(server.addr, &path).await;
    assert_eq!(
        guest.status, 401,
        "a replay is for the signed-in, as watching is"
    );
    for (asked, status) in [
        (format!("{path}?seat=2"), 404),
        (format!("{path}?page=999"), 404),
        (format!("{path}?seat=x"), 400),
    ] {
        assert_eq!(bob.get(server.addr, &asked).await.status, status, "{asked}");
    }

    let status = server
        .registry
        .handle(game)
        .unwrap()
        .status()
        .await
        .unwrap();
    let anns = whole(&server, &bob, &format!("{path}?seat=0")).await;
    let bots = whole(&server, &bob, &format!("{path}?seat=1")).await;
    assert_eq!(
        whole(&server, &ann, &format!("{path}?seat=1")).await,
        Replay {
            seat: Some(seat0),
            ..bots.clone()
        }
    );
    assert_eq!(anns.steps.len(), bots.steps.len());
    for (replay, seat, other) in [(&anns, seat0, seat1), (&bots, seat1, seat0)] {
        assert_eq!(replay.viewer, seat);
        assert_eq!(replay.steps.len(), replay.total as usize);
        let events: usize = replay.steps.iter().map(|step| step.events.len()).sum();
        assert_eq!(events as u64, status.events);
        let views = folds(replay);
        let last = views.last().unwrap();
        assert!(!last.table.spectator);
        assert_eq!(last.table.viewer, seat);
        assert!(
            names_a_hand_card(&views, seat),
            "{seat:?} sees its own hand"
        );
        assert!(
            !names_a_hand_card(&views, other),
            "{seat:?} never sees the other hand"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn an_unknown_or_malformed_game_has_no_replay(pool: PgPool) {
    migrate(&pool).await.unwrap();
    let server = TestServer::start_on(pool, bot_config()).await;
    let ann = register(server.addr, "Ann", PASSWORD).await;
    let unknown = format!("/api/games/{}/replay", GameId::random());
    let guest = net::get(server.addr, &unknown).await;
    assert_eq!(guest.status, 401, "a guest is asked to sign in first");
    for path in [unknown, "/api/games/not-a-game/replay".to_owned()] {
        let reply = ann.get(server.addr, &path).await;
        assert_eq!(reply.status, 404, "{path}");
        assert_eq!(reply.json()["error"], "not_found");
    }
}

#[sqlx::test(migrations = false)]
async fn a_replay_keeps_the_deck_lists_open_or_hidden_as_its_game_was_stored(pool: PgPool) {
    migrate(&pool).await.unwrap();
    for (older, hidden) in [(false, None), (true, Some(false))] {
        let server = TestServer::start_on(pool.clone(), bot_config()).await;
        let ann = register(server.addr, &format!("Ann{older}"), PASSWORD).await;
        let body = json!({"format": "normal", "held": 2, "seats": [
            {"name": "Ann", "deck": "mono-green"},
            {"deck": "mono-red", "bot": true},
        ]});
        let created = ann.post(server.addr, "/api/games", &body.to_string()).await;
        let game: GameId = created.json()["game"].as_str().unwrap().parse().unwrap();
        if older {
            sqlx::query("UPDATE games SET recipe = recipe - 'house_rules' WHERE id::text = $1")
                .bind(game.to_string())
                .execute(&pool)
                .await
                .unwrap();
        }
        // A server started anew has the game from its record alone.
        let server = TestServer::start_on(pool.clone(), bot_config()).await;
        server.registry.resume().await.unwrap();
        let handle = server.registry.handle(game).unwrap();
        let mut me = Client::join(&handle, 0).await;
        me.say(&handle, ClientMessage::Ready).await;
        me.say(&handle, ClientMessage::Concede).await;
        me.until(|message| matches!(message, ServerMessage::GameOver { .. }).then_some(()))
            .await;

        let path = format!("/api/games/{game}/replay?seat=0");
        for _ in 0..100 {
            if ann.get(server.addr, &path).await.status == 200 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        for view in folds(&whole(&server, &ann, &path).await) {
            let said = view.table.house_rules.and_then(|house| house.open_decks);
            assert_eq!(said, hidden, "older: {older}");
        }
    }
}
