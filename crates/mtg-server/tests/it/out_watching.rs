//! Goal: a player who is out with their whole team looks at the rest of the game from any side as a spectator does: refused while one of the team still plays, for every side and around every hidden hand, with batches that lead to the view a spectator there is shown; the others read who looks at which hand, the player keeps their seat, its chat and one copy of what the table hears, and is back at their own seat on a new connection. No take-back undoes a loss.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::GameSetup;
use mtg_engine::take_back::TakeBackRefusal;
use mtg_protocol::{ClientMessage, ServerMessage, StateView, WatchSide};
use mtg_server::{GameHandle, MemoryStore, Watcher, spawn_game_with};
use rstest::rstest;

use crate::common::{Client, game_id, roomy, seat, start_table, table_setup, timed};

fn table(seats: usize, teams: Option<Teams>) -> GameHandle {
    let setup = GameSetup {
        house_rules: HouseRules {
            teams,
            ..HouseRules::default()
        },
        ..table_setup(seats, 7)
    };
    spawn_game_with(game_id(1), setup, MemoryStore::new(), roomy()).unwrap()
}

async fn say(handle: &GameHandle, from: usize, message: ClientMessage) {
    timed(handle.send(seat(from), message)).await.unwrap();
    timed(handle.status()).await.unwrap();
}

fn look(side: Option<usize>) -> ClientMessage {
    let side = side.map_or(WatchSide::Table, |side| WatchSide::Player(seat(side)));
    ClientMessage::WatchFrom { side }
}

/// The view a client holds after `messages`, from the last snapshot on, and the sides it was told.
fn seen(messages: Vec<ServerMessage>) -> (Vec<Option<PlayerId>>, Option<StateView>) {
    let (mut sides, mut view) = (Vec::new(), None);
    for message in messages {
        match message {
            ServerMessage::Watching {
                side: from,
                table_only,
            } => {
                assert!(!table_only);
                sides.push(from);
            }
            ServerMessage::Snapshot { state, .. } => view = Some(*state),
            ServerMessage::Events(batch) => {
                if let Some(view) = view.as_mut() {
                    view.apply(&batch);
                }
            }
            _ => {}
        }
    }
    (sides, view)
}

/// What a spectator who comes now is shown from `side`.
async fn fresh(handle: &GameHandle, side: Option<usize>) -> StateView {
    let ClientMessage::WatchFrom { side } = look(side) else {
        unreachable!()
    };
    let (_, mut inbox) = timed(handle.watch_as(Watcher::default(), Some(side)))
        .await
        .unwrap();
    timed(handle.status()).await.unwrap();
    let mut messages = Vec::new();
    while let Ok(message) = inbox.try_recv() {
        messages.push(message);
    }
    seen(messages).1.expect("a spectator is shown the game")
}

/// The open hands of a view, by seat.
fn open_hands(view: &StateView) -> Vec<usize> {
    let players = view.table.players.iter();
    players
        .filter(|player| player.hand.cards.is_some())
        .map(|player| player.seat.index())
        .collect()
}

fn refused(messages: &[ServerMessage]) -> bool {
    messages
        .iter()
        .any(|message| matches!(message, ServerMessage::Error { .. }))
}

#[rstest]
#[case::nobody_out(3, None, &[], false)]
#[case::out_alone(3, None, &[0], true)]
#[case::a_mate_plays_on(4, Some(Teams::even(TeamMode::Teams, 2, 2)), &[0], false)]
#[case::the_other_team_is_out(6, Some(Teams::even(TeamMode::Teams, 3, 2)), &[1, 4], false)]
#[case::the_team_is_out(6, Some(Teams::even(TeamMode::Teams, 3, 2)), &[0, 3], true)]
#[tokio::test]
async fn only_a_player_whose_team_is_out_looks_around(
    #[case] seats: usize,
    #[case] teams: Option<Teams>,
    #[case] out: &[usize],
    #[case] may: bool,
) {
    let handle = table(seats, teams);
    let (mut clients, _) = start_table(&handle, seats).await;
    for loser in out {
        say(&handle, *loser, ClientMessage::Concede).await;
    }
    clients[0].drain_all();
    for side in (0..seats).map(Some).chain([None]) {
        say(&handle, 0, look(side)).await;
        let heard = clients[0].drain_all();
        assert_eq!(refused(&heard), !may, "side {side:?}");
        let (told, view) = seen(heard);
        assert_eq!(told, Vec::from_iter(may.then_some(side.map(seat))));
        assert_eq!(view.is_some(), may);
        if let Some(view) = view {
            assert!(view.table.spectator);
            assert_eq!(view, fresh(&handle, side).await);
        }
    }
}

#[tokio::test]
async fn a_side_shows_its_hand_unless_the_player_hides_it_and_the_others_read_who_looks() {
    let handle = table(4, None);
    let (mut clients, _) = start_table(&handle, 4).await;
    say(&handle, 0, ClientMessage::Concede).await;
    say(&handle, 0, look(Some(2))).await;
    let (_, view) = seen(clients[0].drain_all());
    assert_eq!(open_hands(&view.unwrap()), [2]);
    let watchers = |messages: &[ServerMessage]| {
        messages.iter().rev().find_map(|message| match message {
            ServerMessage::Spectators { watchers, .. } => Some(
                watchers
                    .iter()
                    .map(|who| (who.side, who.sees_hands))
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
    };
    assert_eq!(
        watchers(&clients[2].drain_all()),
        Some(vec![(Some(seat(2)), true)])
    );

    say(&handle, 2, ClientMessage::HideHand { on: true }).await;
    let (_, view) = seen(clients[0].drain_all());
    assert_eq!(open_hands(&view.unwrap()), [] as [usize; 0]);
    say(&handle, 0, look(Some(3))).await;
    let (_, view) = seen(clients[0].drain_all());
    assert_eq!(open_hands(&view.unwrap()), [3]);

    // On the table's side they look at nobody's cards, so there is nothing to tell.
    clients[2].drain_all();
    say(&handle, 0, look(None)).await;
    let (_, view) = seen(clients[0].drain_all());
    assert_eq!(open_hands(&view.unwrap()), [] as [usize; 0]);
    assert_eq!(watchers(&clients[2].drain_all()), Some(vec![]));
}

#[tokio::test]
async fn the_batches_of_a_side_lead_to_what_a_spectator_there_is_shown() {
    let handle = table(4, None);
    let (mut clients, _) = start_table(&handle, 4).await;
    say(&handle, 0, ClientMessage::Concede).await;
    clients[0].drain_all();
    say(&handle, 0, look(Some(1))).await;
    // The game goes on: another player leaves it, and the one who looks reads the batch once.
    say(&handle, 3, ClientMessage::Concede).await;
    let heard = clients[0].drain_all();
    let batches = heard
        .iter()
        .filter(|message| matches!(message, ServerMessage::Events(_)))
        .count();
    assert!(batches >= 1);
    let (_, view) = seen(heard);
    assert_eq!(view.unwrap(), fresh(&handle, Some(1)).await);
    // A resync shows the same side again, not the seat.
    say(&handle, 0, ClientMessage::Resync).await;
    let (told, view) = seen(clients[0].drain_all());
    assert_eq!(told, [Some(seat(1))]);
    assert!(view.unwrap().table.spectator);
}

#[tokio::test]
async fn who_looks_around_talks_from_their_seat_and_comes_back_to_it() {
    let handle = table(3, None);
    let (mut clients, _) = start_table(&handle, 3).await;
    say(&handle, 0, ClientMessage::Concede).await;
    say(&handle, 0, look(Some(1))).await;
    clients[0].drain_all();
    let line = ClientMessage::Chat {
        text: "good luck".into(),
        calls: Vec::new(),
    };
    say(&handle, 0, line).await;
    let lines = |messages: Vec<ServerMessage>| {
        messages
            .into_iter()
            .filter_map(|message| match message {
                ServerMessage::Chat(line) => Some(line.from),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(clients[0].drain_all()), [seat(0)], "heard once");
    assert_eq!(lines(clients[1].drain_all()), [seat(0)]);

    let mut again = Client::join(&handle, 0).await;
    timed(handle.status()).await.unwrap();
    let (told, view) = seen(again.drain_all());
    assert_eq!(told, []);
    let view = view.unwrap();
    assert!(!view.table.spectator);
    assert_eq!(view.table.viewer, seat(0));
}

#[tokio::test]
async fn a_loss_is_never_taken_back() {
    let handle = table(3, None);
    let (mut clients, starting) = start_table(&handle, 3).await;
    let loser = (starting + 1) % 3;
    say(&handle, loser, ClientMessage::Concede).await;
    clients[starting].drain_all();
    say(&handle, starting, ClientMessage::TakeBack).await;
    assert!(clients[starting].drain_all().iter().any(|message| matches!(
        message,
        ServerMessage::TakeBackRefused {
            reason: TakeBackRefusal::Nothing | TakeBackRefusal::MovedOn
        }
    )));
}
