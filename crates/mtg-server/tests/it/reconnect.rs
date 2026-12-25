//! Goal: a client that drops and comes back, holder or spectator, is resynced with a snapshot and its pending decision and the game continues to exactly the final state of an uninterrupted game; a replaced or too-slow connection is closed without ever blocking the game.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use common::{
    Bot, Client, drive, game_id, passive_until_priority, reference, roomy, seat, silent,
    start_table, table_setup,
};
use mtg_engine::replay;
use mtg_protocol::{ClientMessage, EventView, SNAPSHOT_LOG, SNAPSHOT_NAMES, ServerMessage};
use mtg_server::{EventStore, GameConfig, MIN_QUEUE, MemoryStore, Pace, spawn_game_with};
use rstest::rstest;
use tokio::sync::mpsc::error::TryRecvError;

#[derive(Debug, Clone, Copy)]
enum Dropped {
    /// The seat the game is waiting for.
    Holder,
    /// A seat the game is not waiting for.
    Spectator,
}

#[rstest]
#[tokio::test]
async fn a_client_that_drops_mid_game_resyncs_and_the_game_ends_exactly_as_if_nothing_happened(
    #[values(2, 3, 4)] players: usize,
    #[values(Dropped::Holder, Dropped::Spectator)] dropped: Dropped,
    #[values(0, 3, 40, 300)] answers_before: usize,
) {
    let seed = 7;
    let store = MemoryStore::new();
    let setup = table_setup(players, seed);
    let handle = spawn_game_with(game_id(1), setup.clone(), store.clone(), roomy()).unwrap();
    let mut bots = Vec::new();
    for n in 0..players {
        bots.push(Bot::join(&handle, n, seed).await);
    }
    for bot in &bots {
        handle.send(bot.seat, ClientMessage::Ready).await.unwrap();
    }
    assert_eq!(drive(&mut bots, &handle, answers_before).await, None);
    assert_eq!(
        bots.iter().map(|b| b.answers).sum::<usize>(),
        answers_before
    );

    // The game now waits for one seat. Cut a connection and look at what the table does meanwhile.
    let waiting = handle.status().await.unwrap().waiting_on.unwrap().index();
    let victim = match dropped {
        Dropped::Holder => waiting,
        Dropped::Spectator => (waiting + 1) % players,
    };
    handle.leave(seat(victim)).await;
    let frozen = handle.status().await.unwrap();
    assert!(!frozen.connected.contains(&seat(victim)));
    assert_eq!(frozen.waiting_on, Some(seat(waiting)));
    // Everyone else keeps answering whatever they are asked; if the game skipped the missing
    // seat they would move it along.
    assert_eq!(drive(&mut bots, &handle, usize::MAX).await, None);
    assert_eq!(
        handle.status().await.unwrap(),
        frozen,
        "nothing moves without the missing player"
    );

    // Back again: the new queue starts with a welcome, a snapshot and, for the holder, its decision.
    bots[victim].rejoin(&handle).await;
    // The other seats lost nothing, but a bot asked something (the waiting seat, or every seat in the opening) holds an
    // answer; a resync hands it the decision again.
    for other in (0..players).filter(|other| *other != victim) {
        handle
            .send(seat(other), ClientMessage::Resync)
            .await
            .unwrap();
    }
    let result = drive(&mut bots, &handle, usize::MAX).await;
    assert_eq!(bots[victim].snapshots, 1);

    let straight = reference(players, seed);
    assert_eq!(result, Some(straight.result));
    let logged = store.load(game_id(1)).await.unwrap();
    common::assert_same_game(&logged, &straight.events);
    // The snapshot brought the latest events of the game, aligned with the stored log: a public one is the logged
    // event itself, a hidden one stands where a hidden card moved.
    let (seq, log) = &bots[victim].snapshot_logs[0];
    assert_eq!(log.len(), usize::try_from(*seq).unwrap().min(SNAPSHOT_LOG));
    let start = usize::try_from(*seq).unwrap() - log.len();
    for (view, event) in log.iter().zip(&logged[start..]) {
        if let EventView::Public(shown) = view {
            assert_eq!(shown, event, "the log is aligned with the game's events");
        }
    }
    // The names are the snapshot's own: bounded, in id order, and of objects the seat could read while they were in sight.
    let names = &bots[victim].snapshot_names[0];
    assert!(names.len() <= SNAPSHOT_NAMES);
    assert!(names.windows(2).all(|pair| pair[0].object < pair[1].object));
    assert!(names.iter().all(|name| !name.name.is_empty()));
    let status = handle.status().await.unwrap();
    assert_eq!(status.state_hash, Some(straight.final_hash));
    assert_eq!(
        status.state_hash,
        Some(replay(&setup, &logged).unwrap().state_hash())
    );
    for bot in &bots {
        assert_eq!(
            bot.next_seq,
            logged.len() as u64,
            "{:?} caught up",
            bot.seat
        );
        assert_eq!(bot.errors, []);
    }
}

#[tokio::test]
async fn joining_a_taken_seat_replaces_the_old_connection() {
    let store = MemoryStore::new();
    let handle = spawn_game_with(game_id(1), table_setup(2, 3), store, roomy()).unwrap();
    let mut old = Client::join(&handle, 0).await;
    let mut new = Client::join(&handle, 0).await;

    // The old connection heard its own welcome and roster before it was replaced; the new one is told the same.
    assert!(matches!(
        old.inbox.try_recv(),
        Ok(ServerMessage::Welcome { .. })
    ));
    assert!(matches!(
        old.inbox.try_recv(),
        Ok(ServerMessage::Lobby { .. })
    ));
    assert_eq!(
        old.inbox.try_recv().unwrap_err(),
        TryRecvError::Disconnected
    );
    assert!(matches!(
        new.inbox.try_recv(),
        Ok(ServerMessage::Welcome { .. })
    ));
    assert!(matches!(
        new.inbox.try_recv(),
        Ok(ServerMessage::Lobby { .. })
    ));

    let line = ClientMessage::Chat {
        text: "hello".to_owned(),
        calls: vec![],
    };
    handle.send(seat(0), line).await.unwrap();
    handle.status().await.unwrap();
    assert!(matches!(new.drain().as_slice(), [ServerMessage::Chat(_)]));
    assert_eq!(handle.status().await.unwrap().connected, [seat(0)]);
}

#[tokio::test]
async fn a_joining_seat_gets_welcome_then_snapshot_then_its_pending_decision() {
    let store = MemoryStore::new();
    let handle = spawn_game_with(game_id(1), table_setup(3, 3), store, roomy()).unwrap();
    let (mut clients, _) = start_table(&handle, 3).await;
    let (holder, id, decision) = passive_until_priority(&handle, &mut clients).await;
    let status = handle.status().await.unwrap();

    for n in 0..3 {
        handle.leave(seat(n)).await;
        let mut back = Client::join(&handle, n).await;
        assert!(
            matches!(back.next().await, ServerMessage::Welcome { player, .. } if player == seat(n))
        );
        let ServerMessage::Snapshot { seq, state, .. } = back.next().await else {
            panic!("the snapshot comes right after the welcome");
        };
        assert_eq!(seq, status.events);
        assert_eq!(state.table.viewer, seat(n));
        if n == holder {
            assert_eq!(
                back.next().await,
                ServerMessage::Decision {
                    id,
                    decision: decision.clone(),
                    deadline_ms: None,
                    show_after_ms: None,
                    asking: None,
                }
            );
        }
        silent(&back.drain());
    }
}

#[tokio::test]
async fn resync_repeats_the_snapshot_and_the_pending_decision() {
    let store = MemoryStore::new();
    let handle = spawn_game_with(game_id(1), table_setup(3, 3), store, roomy()).unwrap();
    let (mut clients, _) = start_table(&handle, 3).await;
    // The opening asks every seat at once.
    let mut asked = Vec::new();
    for client in &mut clients {
        asked.push(client.decision().await);
        client.drain();
    }
    let status = handle.status().await.unwrap();

    for n in 0..3 {
        handle.send(seat(n), ClientMessage::Resync).await.unwrap();
    }
    handle.status().await.unwrap();
    for (n, client) in clients.iter_mut().enumerate() {
        let messages = client.drain();
        let Some(ServerMessage::Snapshot { seq, state, .. }) = messages.first() else {
            panic!("seat {n} got no snapshot: {messages:?}");
        };
        assert_eq!(*seq, status.events);
        assert_eq!(state.table.viewer, seat(n));
        let (id, decision) = &asked[n];
        assert_eq!(
            messages[1..],
            [ServerMessage::Decision {
                id: *id,
                decision: decision.clone(),
                deadline_ms: None,
                show_after_ms: None,
                asking: None,
            }],
            "each seat's pending decision keeps its id"
        );
    }
    assert_eq!(handle.status().await.unwrap(), status);
}

#[tokio::test]
async fn a_client_that_stops_reading_is_dropped_and_the_game_never_waits_for_it() {
    let store = MemoryStore::new();
    let config = GameConfig {
        seat_queue: MIN_QUEUE,
        command_queue: 64,
        pace: Pace::MANUAL,
        ..GameConfig::default()
    };
    let handle = spawn_game_with(game_id(1), table_setup(2, 3), store, config).unwrap();
    let mut idle = Client::join(&handle, 0).await;
    let mut chatty = Client::join(&handle, 1).await;

    // The idle client never reads; the queue holds MIN_QUEUE messages, and its welcome and the rosters of two joins are three.
    let lines = MIN_QUEUE as u64 + 6;
    for n in 0..lines {
        // Each change of mind tells the whole table the roster.
        let ready = n % 2 == 0;
        let mind = if ready {
            ClientMessage::Ready
        } else {
            ClientMessage::NotReady
        };
        handle.send(seat(1), mind).await.unwrap();
        // Keeping up with the news proves the actor is not stuck on the idle seat.
        loop {
            if let ServerMessage::Lobby { seats, .. } = chatty.next().await
                && seats[1].ready == ready
            {
                break;
            }
        }
    }
    let status = handle.status().await.unwrap();
    assert_eq!(status.connected, [seat(1)], "the idle client was dropped");

    let mut buffered = 0;
    while idle.inbox.try_recv().is_ok() {
        buffered += 1;
    }
    assert_eq!(buffered, MIN_QUEUE);
    assert_eq!(
        idle.inbox.try_recv().unwrap_err(),
        TryRecvError::Disconnected
    );

    // It reconnects and is served again.
    let mut again = Client::join(&handle, 0).await;
    assert!(matches!(again.next().await, ServerMessage::Welcome { .. }));
    assert!(matches!(again.next().await, ServerMessage::Lobby { .. }));
    handle
        .send(
            seat(1),
            ClientMessage::Chat {
                text: "back".to_owned(),
                calls: vec![],
            },
        )
        .await
        .unwrap();
    assert!(matches!(again.next().await, ServerMessage::Chat(_)));
    silent(&idle.drain());
}
