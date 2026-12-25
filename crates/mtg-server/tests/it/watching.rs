//! Goal: a spectator sees a running game from the side they choose: the hand of the player there and no other, unless that player hides it, from the message after the hide on, whatever the game is doing; the batches of a side lead to the view a fresh spectator there is shown, through every change of side, hide and show of whole bot games; and the players are told who watches from where, each player alone whether their own hand is hidden.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_protocol::{ClientMessage, ServerMessage, StateView, WatchSide};
use mtg_server::{GameHandle, MemoryStore, WatchId, Watcher, spawn_game_with};
use rstest::rstest;
use tokio::sync::mpsc::Receiver;

use crate::common::bot::{Bot, drive};
use crate::common::{game_id, roomy, seat, start_table, table_setup, timed, windowed};

/// A spectator that keeps its view as a client does.
struct Spectator {
    id: WatchId,
    inbox: Receiver<ServerMessage>,
    /// The side it last asked for.
    asked: Option<PlayerId>,
    side: Option<PlayerId>,
    view: Option<StateView>,
    snapshots: usize,
}

fn wish(side: Option<PlayerId>) -> WatchSide {
    side.map_or(WatchSide::Table, WatchSide::Player)
}

async fn sit(handle: &GameHandle, name: &str, side: Option<PlayerId>) -> Spectator {
    let who = Watcher {
        name: name.to_owned(),
        ..Watcher::default()
    };
    let (id, inbox) = timed(handle.watch_as(who, Some(wish(side)))).await.unwrap();
    Spectator {
        id,
        inbox,
        asked: side,
        side: None,
        view: None,
        snapshots: 0,
    }
}

impl Spectator {
    /// Reads what it was sent, judging each view by who hides now; `hiding` must have been settled before the messages
    /// were made.
    fn read(&mut self, hiding: &[bool]) -> usize {
        let mut read = 0;
        while let Ok(message) = self.inbox.try_recv() {
            read += 1;
            match message {
                ServerMessage::Watching { side, table_only } => {
                    assert!(!table_only);
                    // The view it holds is still the old side's; the snapshot follows.
                    self.side = side;
                    continue;
                }
                ServerMessage::Snapshot { state, .. } => {
                    self.view = Some(*state);
                    self.snapshots += 1;
                }
                ServerMessage::Events(batch) => {
                    self.view.as_mut().expect("a view first").apply(&batch);
                }
                ServerMessage::Decision { .. }
                | ServerMessage::Forecast { .. }
                | ServerMessage::HandHidden { .. } => panic!("a spectator is told {message:?}"),
                // Who watches, for whoever writes to them; none of these has an account to be called by.
                ServerMessage::Spectators { count, watchers } => {
                    assert_eq!(watchers.len(), count as usize);
                    assert!(
                        watchers
                            .iter()
                            .all(|who| who.number.is_none() && !who.sees_hands)
                    );
                    continue;
                }
                _ => continue,
            }
            if let Some(view) = &self.view {
                self.judge(view, hiding);
            }
        }
        read
    }

    fn judge(&self, view: &StateView, hiding: &[bool]) {
        let table = &view.table;
        assert!(table.spectator);
        let spectator = seat(table.players.len());
        assert_eq!(table.viewer, self.side.unwrap_or(spectator));
        for player in &table.players {
            let open = self.side == Some(player.seat) && !hiding[player.seat.index()];
            assert_eq!(player.hand.cards.is_some(), open, "seat {:?}", player.seat);
        }
        let told: Vec<PlayerId> = (0..hiding.len()).filter(|n| hiding[*n]).map(seat).collect();
        assert_eq!(table.hiding, told);
    }
}

#[tokio::test]
async fn a_hide_takes_the_hand_away_at_once_and_only_the_one_who_hides_is_told() {
    let handle = spawn_game_with(
        game_id(1),
        table_setup(3, 5),
        MemoryStore::new(),
        windowed(),
    )
    .unwrap();
    let (mut clients, _) = start_table(&handle, 3).await;
    let mut gina = sit(&handle, "Gina", Some(seat(1))).await;
    let mut hal = sit(&handle, "Hal", None).await;
    let mut nobody = [false; 3];
    handle.status().await.unwrap();
    gina.read(&nobody);
    hal.read(&nobody);
    assert_eq!((gina.side, hal.side), (Some(seat(1)), None));
    for client in &mut clients {
        client.drain_all();
    }

    for on in [true, false] {
        handle
            .send(seat(1), ClientMessage::HideHand { on })
            .await
            .unwrap();
        handle.status().await.unwrap();
        nobody[1] = on;
        assert!(gina.read(&nobody) > 0);
        assert!(hal.read(&nobody) > 0, "the table's side hears who hides");
        for (n, client) in clients.iter_mut().enumerate() {
            let told = client.drain_all();
            if n == 1 {
                assert_eq!(told, [ServerMessage::HandHidden { on }]);
            } else {
                assert_eq!(told, [], "seat {n} is told nothing");
            }
        }
    }

    // She moves: everybody hears it, and nobody else is shown the game anew.
    handle
        .watch_from(gina.id, wish(Some(seat(2))))
        .await
        .unwrap();
    handle.status().await.unwrap();
    gina.read(&nobody);
    assert_eq!(gina.side, Some(seat(2)));
    let shown = hal.snapshots;
    assert_eq!(hal.read(&nobody), 1);
    assert_eq!(hal.snapshots, shown);
    for client in &mut clients {
        let [ServerMessage::Spectators { count: 2, watchers }] = &client.drain_all()[..] else {
            panic!("one word about who watches");
        };
        let sides: Vec<_> = watchers
            .iter()
            .map(|watcher| (watcher.name.as_str(), watcher.side))
            .collect();
        assert_eq!(sides, [("Gina", Some(seat(2))), ("Hal", None)]);
    }
}

#[rstest]
#[case::nobody_hides(&[], Some(0))]
#[case::the_first_hides(&[0], Some(1))]
#[case::only_the_last_shows(&[0, 1], Some(2))]
#[case::everybody_hides(&[0, 1, 2], None)]
#[tokio::test]
async fn without_a_wish_one_sits_beside_the_first_player_who_shows(
    #[case] hiding: &[usize],
    #[case] side: Option<usize>,
) {
    let handle = spawn_game_with(
        game_id(1),
        table_setup(3, 5),
        MemoryStore::new(),
        windowed(),
    )
    .unwrap();
    // A hand may be hidden before the game starts.
    for n in hiding {
        handle
            .send(seat(*n), ClientMessage::HideHand { on: true })
            .await
            .unwrap();
    }
    let _clients = start_table(&handle, 3).await;
    let (_, mut inbox) = handle.watch_as(Watcher::default(), None).await.unwrap();
    assert!(matches!(
        timed(inbox.recv()).await,
        Some(ServerMessage::Welcome { player, .. }) if player == seat(3)
    ));
    let Some(ServerMessage::Watching { side: sat, .. }) = timed(inbox.recv()).await else {
        panic!("it is told where it sits");
    };
    assert_eq!(sat, side.map(seat));
}

#[rstest]
#[tokio::test]
async fn a_side_followed_batch_by_batch_is_the_side_a_newcomer_is_shown(
    #[values(2, 3, 4)] players: usize,
    #[values(1, 2, 3)] seed: u64,
) {
    let handle = spawn_game_with(
        game_id(1),
        table_setup(players, seed),
        MemoryStore::new(),
        roomy(),
    )
    .unwrap();
    let mut bots = Vec::new();
    for n in 0..players {
        bots.push(Bot::join(&handle, n, seed).await);
    }
    for n in 0..players {
        handle.send(seat(n), ClientMessage::Ready).await.unwrap();
    }
    let mut hiding = vec![false; players];
    let mut watching = Vec::new();
    for n in 0..6 {
        let side = (n % (players + 1) < players).then(|| seat(n % (players + 1)));
        watching.push(sit(&handle, &format!("Eve {n}"), side).await);
    }
    for round in 1..40_usize {
        let over = drive(&mut bots, &handle, round * 6).await.is_some();
        for spectator in &mut watching {
            spectator.read(&hiding);
        }
        // What each has folded is what somebody who comes now is shown.
        for spectator in &watching {
            let mut fresh = sit(&handle, "New", spectator.asked).await;
            handle.status().await.unwrap();
            fresh.read(&hiding);
            assert_eq!(spectator.side, spectator.asked);
            let [mut folded, mut shown] = [&spectator.view, &fresh.view]
                .map(|view| serde_json::to_value(view.as_ref().unwrap()).unwrap());
            // The clocks run on between the two.
            for view in [&mut folded, &mut shown] {
                for player in view["players"].as_array_mut().unwrap() {
                    player.as_object_mut().unwrap().remove("turn_time_ms");
                }
            }
            for (part, value) in shown.as_object().unwrap() {
                assert_eq!(&folded[part], value, "{part} in round {round}");
            }
        }
        if over {
            break;
        }
        // A player hides or shows, and one spectator moves on, before the next answers.
        let turned = (round * 7 + usize::try_from(seed).unwrap()) % players;
        hiding[turned] = !hiding[turned];
        let on = hiding[turned];
        handle
            .send(seat(turned), ClientMessage::HideHand { on })
            .await
            .unwrap();
        let mover = round % watching.len();
        let next = (round * 5) % (players + 1);
        let side = (next < players).then(|| seat(next));
        watching[mover].asked = side;
        handle
            .watch_from(watching[mover].id, wish(side))
            .await
            .unwrap();
        handle.status().await.unwrap();
        for spectator in &mut watching {
            spectator.read(&hiding);
        }
    }
    assert!(watching.iter().all(|spectator| spectator.snapshots > 1));
}
