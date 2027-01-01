//! Goal: each seat is told the pictures of its own deck as the game starts and again when it reconnects, a spectator only the public ones, and no message to a seat names a card of another seat's hidden deck; at a table with open deck lists every seat and spectator is told every list whole, and as the game goes on each is told the same cards everybody has seen of them, whole again when it reconnects.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::common;

use common::{Client, game_id, roomy, start_table, table_setup};
use mtg_cards::{CardDefinition, CardIdentity};
use mtg_engine::GameSetup;
use mtg_protocol::{ClientMessage, ServerMessage};
use mtg_server::{GameHandle, MemoryStore, spawn_game_with};
use mtg_testkit::RandomBot;

/// The fuzz table with hidden lists and every library card pictured as `s<seat>-<index>`.
fn pictured(players: usize) -> GameSetup {
    let mut setup = table_setup(players, 3);
    setup.house_rules.open_decks = Some(false);
    for (at, seat) in setup.players.iter_mut().enumerate() {
        for (index, card) in seat.library.iter_mut().enumerate() {
            let mut def: CardDefinition = (**card).clone();
            def.identity = Some(CardIdentity {
                oracle_id: format!("s{at}-{index}"),
                printing_id: None,
            });
            *card = Arc::new(def);
        }
    }
    setup
}

fn started(players: usize) -> GameHandle {
    spawn_game_with(game_id(31), pictured(players), MemoryStore::new(), roomy()).unwrap()
}

/// The oracle ids of the one `DeckPictures` among `messages`.
fn told(messages: &[ServerMessage]) -> Vec<String> {
    let lists: Vec<_> = messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::DeckPictures { cards, .. } => Some(cards),
            _ => None,
        })
        .collect();
    assert_eq!(lists.len(), 1, "one list in {messages:?}");
    lists[0]
        .iter()
        .map(|card| card.identity.oracle_id.clone())
        .collect()
}

/// Whether any message to this client names a card of seat `other`'s library.
fn names_seat(messages: &[ServerMessage], other: usize) -> bool {
    let text = serde_json::to_string(messages).unwrap();
    text.contains(&format!("\"s{other}-"))
}

#[tokio::test]
async fn each_seat_is_told_its_own_deck_at_the_start_and_on_reconnect() {
    let handle = started(2);
    let mut clients = vec![
        Client::join(&handle, 0).await,
        Client::join(&handle, 1).await,
    ];
    for client in &mut clients {
        handle
            .send(client.seat, ClientMessage::Ready)
            .await
            .unwrap();
    }
    assert!(handle.status().await.unwrap().started);
    for (at, client) in clients.iter_mut().enumerate() {
        let messages = client.drain_all();
        let own = told(&messages);
        assert_ne!(own, Vec::<String>::new());
        assert!(
            own.iter().all(|id| id.starts_with(&format!("s{at}-"))),
            "{own:?}"
        );
        assert!(
            !names_seat(&messages, 1 - at),
            "seat {at} was told a hidden card"
        );
    }

    // A reconnect is told the same list with its snapshot.
    let mut again = Client::join(&handle, 0).await;
    let messages = again.drain_all();
    assert!(told(&messages).iter().all(|id| id.starts_with("s0-")));
    assert!(!names_seat(&messages, 1));
}

#[tokio::test]
async fn a_spectator_is_told_no_hidden_deck() {
    let handle = started(2);
    for seat in 0..2 {
        let client = Client::join(&handle, seat).await;
        handle
            .send(client.seat, ClientMessage::Ready)
            .await
            .unwrap();
    }
    assert!(handle.status().await.unwrap().started);
    let mut inbox = handle.watch().await.unwrap();
    let messages: Vec<_> = std::iter::from_fn(|| inbox.try_recv().ok()).collect();
    assert!(
        !messages
            .iter()
            .any(|message| matches!(message, ServerMessage::DeckPictures { .. })),
        "the fuzz decks have no commanders, so nothing is public"
    );
    assert!(!names_seat(&messages, 0) && !names_seat(&messages, 1));
}

/// The seats told whole, by the lists of the one `DeckPictures` among `messages`.
fn whole_seats(messages: &[ServerMessage]) -> Vec<usize> {
    messages
        .iter()
        .find_map(|message| match message {
            ServerMessage::DeckPictures { decks, .. } => Some(decks),
            _ => None,
        })
        .unwrap()
        .iter()
        .filter(|list| list.whole)
        .map(|list| list.seat.index())
        .collect()
}

#[rstest::rstest]
#[case::hidden(Some(false), &[0], &[1])]
#[case::open(Some(true), &[0, 1], &[0, 1])]
#[case::nothing_said(None, &[0, 1], &[0, 1])]
#[tokio::test]
async fn each_seat_looks_through_the_lists_the_table_makes_public(
    #[case] rule: Option<bool>,
    #[case] seat_0: &[usize],
    #[case] seat_1: &[usize],
) {
    let expected = [seat_0, seat_1];
    let open = rule.unwrap_or(true);
    let mut setup = pictured(2);
    setup.house_rules.open_decks = rule;
    let handle = spawn_game_with(game_id(32), setup, MemoryStore::new(), roomy()).unwrap();
    let mut clients = vec![
        Client::join(&handle, 0).await,
        Client::join(&handle, 1).await,
    ];
    for client in &mut clients {
        handle
            .send(client.seat, ClientMessage::Ready)
            .await
            .unwrap();
    }
    assert!(handle.status().await.unwrap().started);
    for (at, client) in clients.iter_mut().enumerate() {
        let messages = client.drain_all();
        assert_eq!(whole_seats(&messages), expected[at]);
        assert_eq!(names_seat(&messages, 1 - at), open, "seat {at}");
    }
    let mut inbox = handle.watch().await.unwrap();
    let messages: Vec<_> = std::iter::from_fn(|| inbox.try_recv().ok()).collect();
    assert_eq!(names_seat(&messages, 0) && names_seat(&messages, 1), open);
}

#[tokio::test]
async fn decks_without_pictures_are_listed_by_name() {
    let handle =
        spawn_game_with(game_id(34), table_setup(2, 3), MemoryStore::new(), roomy()).unwrap();
    start_table(&handle, 2).await;
    let mut again = Client::join(&handle, 1).await;
    let mut watching = handle.watch().await.unwrap();
    let watched: Vec<_> = std::iter::from_fn(|| watching.try_recv().ok()).collect();
    assert_eq!(whole_seats(&watched), [0, 1]);
    assert_eq!(whole_seats(&again.drain_all()), [0, 1]);
}

/// The marks a client that heard `messages` shows: the count of each line, by its picture.
fn marked(messages: &[ServerMessage]) -> BTreeMap<(usize, String), u32> {
    let mut marks = BTreeMap::new();
    for message in messages {
        match message {
            ServerMessage::DeckPictures { .. } => marks.clear(),
            ServerMessage::CardsSeen { cards } => {
                for card in cards {
                    let id = card.identity.clone().unwrap().oracle_id;
                    marks.insert((card.seat.index(), id), card.count);
                }
            }
            _ => {}
        }
    }
    marks
}

#[tokio::test]
async fn everybody_is_told_the_same_cards_everybody_has_seen() {
    let mut setup = pictured(2);
    setup.house_rules.open_decks = None;
    let handle = spawn_game_with(game_id(33), setup, MemoryStore::new(), roomy()).unwrap();
    let (mut clients, _) = start_table(&handle, 2).await;
    let mut heard = [Vec::new(), Vec::new()];
    let mut watching = handle.watch().await.unwrap();
    // Seeded random bots answer for both seats, for some turns.
    let mut brains = [RandomBot::new(5, 0), RandomBot::new(5, 1)];
    for _ in 0..400 {
        for (at, client) in clients.iter_mut().enumerate() {
            for message in client.drain_all() {
                if let ServerMessage::Decision { id, decision, .. } = &message {
                    let answer = brains[at].choose(decision);
                    let answer = ClientMessage::Answer {
                        decision: *id,
                        answer,
                    };
                    handle.send(client.seat, answer).await.unwrap();
                }
                heard[at].push(message);
            }
        }
        handle.status().await.unwrap();
    }
    let watched: Vec<_> = std::iter::from_fn(|| watching.try_recv().ok()).collect();
    for (at, client) in clients.iter_mut().enumerate() {
        heard[at].extend(client.drain_all());
    }
    let marks = marked(&heard[0]);
    assert!(marks.len() > 3, "only {marks:?}");
    assert_eq!(marked(&heard[1]), marks);
    assert_eq!(marked(&watched), marks);

    let mut again = Client::join(&handle, 0).await;
    assert_eq!(marked(&again.drain_all()), marks);
    let mut late = handle.watch().await.unwrap();
    let late: Vec<_> = std::iter::from_fn(|| late.try_recv().ok()).collect();
    assert_eq!(marked(&late), marks);
}
