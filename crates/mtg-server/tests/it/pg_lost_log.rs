//! Goal: a game whose stored log lost its last events (a database crash while the log commits without waiting for the disk) goes on from the log at its next save instead of failing every later one: the move that found it is refused as stale, every seat is shown the table as stored with its decision asked again, and the log stays the game's to its end; so too when two seats act at once and when the log ends in the middle of a turn, and a log that cannot be read leaves the game as it was until it can.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use common::{Bot, Client, drive, game_id, passive, passive_until_priority, roomy};
use common::{start_table, table_setup};
use mtg_engine::{Event, GameSetup, replay};
use mtg_protocol::{ClientMessage, DecisionId, ErrorCode, ServerMessage};
use mtg_server::{EventStore, GameHandle, GameId, PgEventStore, migrate, spawn_game_with};
use sqlx::PgPool;

/// What the seat whose move found the log elsewhere is told.
const WENT_BACK: &str = "the game went back to its last saved moment, so the move was not used";

/// Deletes the game's events from `seq` on, as a crash of the database loses the commits that did not wait for the disk.
async fn lose_from(pool: &PgPool, id: GameId, seq: u64) {
    sqlx::query("DELETE FROM game_events WHERE game_id = $1 AND seq >= $2")
        .bind(id.uuid())
        .bind(i64::try_from(seq).unwrap())
        .execute(pool)
        .await
        .unwrap();
}

/// The stored log, asserted to be the game's: as long as the actor's and replaying to its state.
async fn in_step(handle: &GameHandle, store: &PgEventStore, setup: &GameSetup) -> Vec<Event> {
    let status = handle.status().await.unwrap();
    let log = store.load(handle.id()).await.unwrap();
    assert_eq!(status.events, log.len() as u64, "the log holds every event");
    let replayed = replay(setup, &log).unwrap().state_hash();
    assert_eq!(
        status.state_hash,
        Some(replayed),
        "the log replays to the game"
    );
    log
}

/// A game on the Postgres store with a bot in every seat, readied.
async fn bot_table(
    pool: &PgPool,
    id: GameId,
    setup: &GameSetup,
    seed: u64,
) -> (GameHandle, PgEventStore, Vec<Bot>) {
    let store = PgEventStore::new(pool.clone());
    let handle = spawn_game_with(id, setup.clone(), store.clone(), roomy()).unwrap();
    let mut bots = Vec::new();
    for n in 0..setup.players.len() {
        bots.push(Bot::join(&handle, n, seed).await);
    }
    for bot in &bots {
        handle.send(bot.seat, ClientMessage::Ready).await.unwrap();
    }
    (handle, store, bots)
}

/// Asks the game for the seat it waits on again: its bot holds back the answer `drive` stopped at and sends it now.
async fn resend(handle: &GameHandle) -> usize {
    let waiting = handle.status().await.unwrap().waiting_on.unwrap();
    handle.send(waiting, ClientMessage::Resync).await.unwrap();
    waiting.index()
}

/// Plays answer by answer from `answers` on until `pick` takes the stored log, which is then a save of the game; its
/// length and the answers sent.
async fn play_until(
    bots: &mut [Bot],
    handle: &GameHandle,
    store: &PgEventStore,
    mut answers: usize,
    pick: impl Fn(&[Event]) -> bool,
) -> (u64, usize) {
    loop {
        assert_eq!(
            drive(bots, handle, answers).await,
            None,
            "the game ended first"
        );
        let log = store.load(handle.id()).await.unwrap();
        if pick(&log) {
            return (log.len() as u64, answers);
        }
        resend(handle).await;
        answers += 1;
    }
}

/// Loses the saves made after `saved`, lets the seat the game waits on answer again and plays the game out; checks that
/// the game went on from `saved` for every seat and returns the stored log.
async fn lose_and_play_out(
    pool: &PgPool,
    bots: &mut [Bot],
    handle: &GameHandle,
    store: &PgEventStore,
    setup: &GameSetup,
    saved: u64,
) -> Vec<Event> {
    let before = in_step(handle, store, setup).await;
    assert!(before.len() as u64 > saved, "there are saves to lose");
    lose_from(pool, handle.id(), saved).await;
    let snapshots: Vec<usize> = bots.iter().map(|bot| bot.snapshot_logs.len()).collect();

    let mover = resend(handle).await;
    let result = drive(bots, handle, usize::MAX).await;

    assert!(result.is_some(), "the game plays on to its end");
    let log = in_step(handle, store, setup).await;
    let kept = usize::try_from(saved).unwrap();
    assert_eq!(
        log[..kept],
        before[..kept],
        "the stored events stay as they were"
    );
    for (bot, earlier) in bots.iter().zip(snapshots) {
        // The mover's resync, then the table as stored; every other seat only the table as stored.
        let shown: Vec<u64> = bot.snapshot_logs[earlier..]
            .iter()
            .map(|(seq, _)| *seq)
            .collect();
        let expected = if bot.seat.index() == mover {
            vec![before.len() as u64, saved]
        } else {
            vec![saved]
        };
        assert_eq!(
            shown, expected,
            "{:?} is shown the table as stored",
            bot.seat
        );
        let errors: Vec<(ErrorCode, &str)> = bot
            .errors
            .iter()
            .map(|(code, text)| (*code, text.as_str()))
            .collect();
        let refused = if bot.seat.index() == mover {
            vec![(ErrorCode::StaleDecision, WENT_BACK)]
        } else {
            Vec::new()
        };
        assert_eq!(errors, refused, "{:?}", bot.seat);
    }
    log
}

#[sqlx::test(migrations = false)]
async fn a_game_whose_last_saves_were_lost_goes_on_from_the_stored_log(pool: PgPool) {
    migrate(&pool).await.unwrap();
    // (seats, seed, answers before the crash, answers whose saves it loses)
    for (n, (players, seed, answers, lost)) in [(2, 3, 30, 1), (2, 8, 40, 6), (4, 5, 50, 3)]
        .into_iter()
        .enumerate()
    {
        let id = game_id(n as u128 + 1);
        let setup = table_setup(players, seed);
        let (handle, store, mut bots) = bot_table(&pool, id, &setup, seed).await;
        let (saved, answers) = play_until(&mut bots, &handle, &store, answers, |_| true).await;
        resend(&handle).await;
        assert_eq!(drive(&mut bots, &handle, answers + lost).await, None);

        lose_and_play_out(&pool, &mut bots, &handle, &store, &setup, saved).await;
    }
}

#[sqlx::test(migrations = false)]
async fn a_stored_log_that_ends_mid_turn_goes_on_from_there(pool: PgPool) {
    migrate(&pool).await.unwrap();
    let (seed, id) = (11, game_id(1));
    let setup = table_setup(2, seed);
    let (handle, store, mut bots) = bot_table(&pool, id, &setup, seed).await;
    // A save while something waits on the stack, in a turn past the first.
    let (saved, answers) = play_until(&mut bots, &handle, &store, 20, |log| {
        let state = replay(&setup, log).unwrap();
        !state.stack().is_empty() && state.turn().number() > 1
    })
    .await;
    resend(&handle).await;
    assert_eq!(drive(&mut bots, &handle, answers + 4).await, None);
    let before = store.load(id).await.unwrap();
    lose_from(&pool, id, saved).await;

    // The move that finds the log short: the game is as stored, with the stack it held, and asks again.
    resend(&handle).await;
    assert_eq!(drive(&mut bots, &handle, answers + 5).await, None);
    let log = in_step(&handle, &store, &setup).await;
    assert_eq!(
        log.len() as u64,
        saved,
        "nothing was played since the crash"
    );
    assert_eq!(log[..], before[..log.len()]);
    assert_ne!(replay(&setup, &log).unwrap().stack(), []);
    assert!(handle.status().await.unwrap().waiting_on.is_some());

    resend(&handle).await;
    let result = drive(&mut bots, &handle, usize::MAX).await;
    assert!(result.is_some(), "the game plays on to its end");
    let log = in_step(&handle, &store, &setup).await;
    let kept = usize::try_from(saved).unwrap();
    assert_eq!(log[..kept], before[..kept]);
}

/// The errors in `messages`, as code and text.
fn errors(messages: &[ServerMessage]) -> Vec<(ErrorCode, &str)> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Error { code, message, .. } => Some((*code, message.as_str())),
            _ => None,
        })
        .collect()
}

/// The positions of the snapshots marked `rewound` in `messages`.
fn rewound(messages: &[ServerMessage]) -> Vec<u64> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Snapshot {
                seq, rewound: true, ..
            } => Some(*seq),
            _ => None,
        })
        .collect()
}

/// The decisions in `messages`, with their ids.
fn decisions(messages: &[ServerMessage]) -> Vec<(DecisionId, mtg_engine::Decision)> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Decision { id, decision, .. } => Some((*id, decision.clone())),
            _ => None,
        })
        .collect()
}

fn answer(asked: &(DecisionId, mtg_engine::Decision)) -> ClientMessage {
    ClientMessage::Answer {
        decision: asked.0,
        answer: passive(&asked.1),
    }
}

#[sqlx::test(migrations = false)]
async fn two_seats_acting_at_once_meet_one_reload(pool: PgPool) {
    migrate(&pool).await.unwrap();
    let id = game_id(1);
    let setup = table_setup(3, 4);
    let store = PgEventStore::new(pool.clone());
    let handle = spawn_game_with(id, setup.clone(), store.clone(), roomy()).unwrap();
    let (mut clients, _) = start_table(&handle, 3).await;
    // The opening asks every seat at once.
    let mut asked = Vec::new();
    for client in &mut clients {
        asked.push(client.decision().await);
    }
    let opening = store.load(id).await.unwrap().len() as u64;
    // Seat 0 keeps; the crash loses that save.
    clients[0].say(&handle, answer(&asked[0])).await;
    assert!(in_step(&handle, &store, &setup).await.len() as u64 > opening);
    lose_from(&pool, id, opening).await;
    for client in &mut clients {
        client.drain();
    }

    // Seats 1 and 2 answer the same table before the game has dealt with either.
    clients[1].say(&handle, answer(&asked[1])).await;
    clients[2].say(&handle, answer(&asked[2])).await;
    handle.status().await.unwrap();
    let received: Vec<Vec<ServerMessage>> = clients.iter_mut().map(Client::drain).collect();

    let log = in_step(&handle, &store, &setup).await;
    assert_eq!(log.len() as u64, opening, "the game is the stored opening");
    assert_eq!(errors(&received[0]), []);
    assert_eq!(
        errors(&received[1]),
        [(ErrorCode::StaleDecision, WENT_BACK)]
    );
    let late = errors(&received[2]);
    assert!(
        matches!(late[..], [(ErrorCode::StaleDecision, text)] if text != WENT_BACK),
        "the second answer was to a decision of the game before: {late:?}"
    );
    let old: Vec<DecisionId> = asked.iter().map(|(id, _)| *id).collect();
    let mut again = Vec::new();
    for (n, messages) in received.iter().enumerate() {
        assert_eq!(
            rewound(messages),
            [opening],
            "seat {n} is shown the stored table once"
        );
        let asked_again = decisions(messages);
        let [fresh] = &asked_again[..] else {
            panic!("seat {n} is asked its opening decision again: {messages:?}");
        };
        assert!(
            !old.contains(&fresh.0),
            "a new id, so no answer to the game before fits it"
        );
        assert_eq!(fresh.1, asked[n].1, "seat {n} faces the same choice");
        again.push(fresh.clone());
    }

    // Every seat keeps again and the game goes on past the opening, saved as it goes.
    for (client, asked) in clients.iter().zip(&again) {
        client.say(&handle, answer(asked)).await;
    }
    passive_until_priority(&handle, &mut clients).await;
    assert!(in_step(&handle, &store, &setup).await.len() as u64 > opening);
}

async fn insert_raw(pool: &PgPool, id: GameId, seq: usize, event: &Event) {
    sqlx::query("INSERT INTO game_events (game_id, seq, event) VALUES ($1, $2, $3)")
        .bind(id.uuid())
        .bind(i64::try_from(seq).unwrap())
        .bind(serde_json::to_value(event).unwrap())
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_log_that_cannot_be_read_leaves_the_game_as_it_was_until_it_can(pool: PgPool) {
    migrate(&pool).await.unwrap();
    let id = game_id(1);
    let setup = table_setup(2, 6);
    let store = PgEventStore::new(pool.clone());
    let handle = spawn_game_with(id, setup.clone(), store.clone(), roomy()).unwrap();
    let (mut clients, _) = start_table(&handle, 2).await;
    let (holder, decision, asked) = passive_until_priority(&handle, &mut clients).await;
    let saved = in_step(&handle, &store, &setup).await.len();
    // The holder passes: one save, which the crash loses; the log has a gap besides, so it does not load.
    let first = ClientMessage::Answer {
        decision,
        answer: passive(&asked),
    };
    let received = common::poke(&handle, &mut clients, holder, first).await;
    let next = handle.status().await.unwrap().waiting_on.unwrap().index();
    let next_asked = decisions(&received[next]);
    let [asked_next] = &next_asked[..] else {
        panic!("the pass asks the next seat: {:?}", received[next]);
    };
    let log = in_step(&handle, &store, &setup).await;
    assert!(log.len() > saved);
    let before = handle.status().await.unwrap();
    lose_from(&pool, id, saved as u64).await;
    sqlx::query("DELETE FROM game_events WHERE game_id = $1 AND seq = 1")
        .bind(id.uuid())
        .execute(&pool)
        .await
        .unwrap();

    let received = common::poke(&handle, &mut clients, next, answer(asked_next)).await;

    assert!(
        matches!(errors(&received[next])[..], [(ErrorCode::Internal, _)]),
        "{:?}",
        received[next]
    );
    for (n, messages) in received.iter().enumerate() {
        if n != next {
            common::silent(messages);
        }
    }
    assert_eq!(
        handle.status().await.unwrap(),
        before,
        "the game is as it was"
    );

    // Once the log reads again, the same move finds it short and the game goes on from it.
    insert_raw(&pool, id, 1, &log[1]).await;
    let received = common::poke(&handle, &mut clients, next, answer(asked_next)).await;

    assert_eq!(
        errors(&received[next]),
        [(ErrorCode::StaleDecision, WENT_BACK)]
    );
    for (n, messages) in received.iter().enumerate() {
        assert_eq!(
            rewound(messages),
            [saved as u64],
            "seat {n} is shown the stored table"
        );
    }
    assert_eq!(in_step(&handle, &store, &setup).await.len(), saved);
    // The holder is asked at its pass again, under a new id, and the game goes on.
    let holder_asked = decisions(&received[holder]);
    let [again] = &holder_asked[..] else {
        panic!("the holder is asked again: {:?}", received[holder]);
    };
    assert_ne!(again.0, decision);
    assert_eq!(again.1, asked);
    clients[holder].say(&handle, answer(again)).await;
    assert!(in_step(&handle, &store, &setup).await.len() > saved);
}
