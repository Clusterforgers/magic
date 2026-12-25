//! Goal: a seat that is not the active player has a response clock on every priority decision (even with nothing to do), a defender has a longer one for blocking, the active player is never hurried and the opening decisions run on the think clock when it is on; at the deadline the server answers for the seat (a pass, or no blocks) through the normal path so a late answer is stale, a reconnect is told the time that is left, the clock runs while the seat is away, a table that was busy at the deadline takes the clock and the answers in the order they came, a failing store neither loses the move nor makes the server spin, and the table's Timers house rule sets the lengths (relaxed unless set, quick, or off with no deadline at all).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::{Client, FlakyStore, game_id, roomy, seat, silent, table_setup};
use mtg_core::house::Timers;
use mtg_core::ids::PlayerId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Answer, Decision, Event, GameSetup};
use mtg_protocol::{ClientMessage, DecisionId, ErrorCode, FullControlMode, ServerMessage};
use mtg_server::{
    Dwell, EventStore, GameConfig, GameHandle, GamePool, GameStatus, Pace, Probe, WorkLimits,
    resume_game_with, spawn_game_on, spawn_game_with,
};
use mtg_testkit::cards::{forest, free_creature, instant};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

const RESPONSE: Duration = Duration::from_secs(10);
const BLOCKS: Duration = Duration::from_secs(45);
const THINK: Duration = Duration::from_mins(1);

/// The server defaults: auto-pass on, 10 s to respond, 45 s to block, 60 s to think.
const DEFAULT: Pace = Pace {
    auto_pass: true,
    response: Some(RESPONSE),
    blocks: Some(BLOCKS),
    think: Some(THINK),
    active: None,
    extension: None,
    relaxed: None,
    grace: std::time::Duration::ZERO,
    dwell: Dwell::OFF,
};

fn config(pace: Pace) -> GameConfig {
    GameConfig { pace, ..roomy() }
}

/// Seat 1 holds a free instant, so it can act in every priority window; seat 0 holds nothing and is passed for.
/// Seat 1 is in Full Control (`join_and_ready` puts it there), so it is asked at every window of seat 0's turn.
fn instant_table() -> GameSetup {
    Scenario::new(2)
        .hand(1, [instant("Zap", 0, &[])])
        .setup()
        .unwrap()
}

/// Seat 0 is about to attack with a creature that seat 1 can block; `timer` is the table's blocker timer house rule.
fn combat_table(timer: bool) -> GameSetup {
    let mut setup = Scenario::new(2)
        .at(2, 0, Step::DeclareAttackers)
        .battlefield(0, [ready(free_creature("Raider", 2, 2))])
        .battlefield(1, [ready(free_creature("Guard", 1, 3))])
        .setup()
        .unwrap();
    setup.house_rules.blocker_timer = timer.then_some(true);
    setup
}

fn spawn(setup: GameSetup, pace: Pace) -> (GameHandle, FlakyStore) {
    let store = FlakyStore::new();
    let handle = spawn_game_with(game_id(1), setup, store.clone(), config(pace)).unwrap();
    (handle, store)
}

/// Both seats join and say they are ready; seat 1 first asks for Full Control, so the windows of the other seat's
/// turn all reach it (and run its clock).
async fn join_and_ready(handle: &GameHandle) -> Vec<Client> {
    let mut clients = Vec::new();
    for n in 0..2 {
        clients.push(Client::join(handle, n).await);
    }
    let held = ClientMessage::FullControl {
        mode: FullControlMode::Held,
    };
    clients[1].say(handle, held).await;
    for client in &clients {
        client.say(handle, ClientMessage::Ready).await;
    }
    handle.status().await.unwrap();
    clients
}

/// What a decision message said: its id, content and clock.
type Clocked = (DecisionId, Decision, Option<u64>);

async fn clocked(client: &mut Client) -> Clocked {
    client
        .until(|m| match m {
            ServerMessage::Decision {
                id,
                decision,
                deadline_ms,
                ..
            } => Some((*id, decision.clone(), *deadline_ms)),
            _ => None,
        })
        .await
}

/// Lets the actor run until the game has more than `events` events; fails if it never does.
async fn moved_past(handle: &GameHandle, events: u64) -> GameStatus {
    for _ in 0..100 {
        let status = handle.status().await.unwrap();
        if status.events > events {
            return status;
        }
        tokio::task::yield_now().await;
    }
    panic!("the game never got past {events} events");
}

/// Lets the actor run for a while and returns where the game stands.
async fn quiet(handle: &GameHandle) -> GameStatus {
    for _ in 0..20 {
        tokio::task::yield_now().await;
        handle.status().await.unwrap();
    }
    handle.status().await.unwrap()
}

async fn pass(handle: &GameHandle, from: &Client, id: DecisionId) {
    from.say(
        handle,
        ClientMessage::Answer {
            decision: id,
            answer: Answer::Priority(PriorityAction::Pass),
        },
    )
    .await;
}

fn passes_by(log: &[Event], player: PlayerId) -> usize {
    log.iter()
        .filter(|e| matches!(e, Event::PriorityPassed { player: p } if *p == player))
        .count()
}

fn is_stale(messages: &[ServerMessage]) -> bool {
    matches!(
        messages,
        [ServerMessage::Error {
            code: ErrorCode::StaleDecision,
            ..
        }]
    )
}

#[tokio::test(start_paused = true)]
async fn a_seat_that_can_respond_on_someone_elses_turn_has_ten_seconds() {
    let (handle, _) = spawn(instant_table(), DEFAULT);
    let mut clients = join_and_ready(&handle).await;

    let (_, decision, left) = clocked(&mut clients[1]).await;
    assert_eq!(left, Some(10_000));
    let DecisionKind::Priority(options) = &decision.kind else {
        panic!("expected priority, got {decision:?}");
    };
    assert!(options.can_act && options.castable.len() == 1);
    assert_eq!(
        clients[0]
            .drain()
            .iter()
            .filter(|m| matches!(m, ServerMessage::Decision { .. }))
            .count(),
        0
    );
}

#[tokio::test(start_paused = true)]
async fn at_the_deadline_the_server_passes_and_a_late_answer_is_stale() {
    let (handle, store) = spawn(instant_table(), DEFAULT);
    let mut clients = join_and_ready(&handle).await;
    let (id, _, _) = clocked(&mut clients[1]).await;
    let before = handle.status().await.unwrap();
    let passed = passes_by(&store.inner().load(game_id(1)).await.unwrap(), PlayerId(1));
    clients[1].drain();

    tokio::time::advance(Duration::from_secs(9)).await;
    assert_eq!(
        quiet(&handle).await,
        before,
        "a second early, nothing happens"
    );
    silent(&clients[1].drain());

    tokio::time::advance(Duration::from_secs(1)).await;
    let (next, _, left) = clocked(&mut clients[1]).await;
    assert!(next > id, "the next window is a new decision");
    assert_eq!(left, Some(10_000), "with a clock of its own");
    let logged = store.inner().load(game_id(1)).await.unwrap();
    assert_eq!(passes_by(&logged, PlayerId(1)), passed + 1);
    let after = handle.status().await.unwrap();
    assert!(after.events > before.events);

    // The seat's own, late answer meets the existing stale-decision treatment and changes nothing.
    clients[1].drain();
    pass(&handle, &clients[1], id).await;
    assert_eq!(handle.status().await.unwrap(), after);
    assert!(is_stale(&clients[1].drain()));
}

/// The table's thread works on something else from before the deadline until ten seconds after it.
#[rstest]
#[case::a_second_early(9, false)]
#[case::at_the_deadline(10, true)]
#[case::a_second_late(11, true)]
#[tokio::test(start_paused = true)]
async fn a_table_busy_at_the_deadline_takes_what_came_first(
    #[case] answered_at: u64,
    #[case] too_late: bool,
) {
    let (busy, caught) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let probe = Probe::new({
        let (busy, caught) = (Arc::clone(&busy), Arc::clone(&caught));
        move |_| {
            while busy.load(Ordering::SeqCst) {
                caught.store(true, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    });
    let pool = GamePool::new(WorkLimits {
        probe: Some(probe),
        ..WorkLimits::default()
    });
    let store = FlakyStore::new();
    let setup = instant_table();
    let handle = spawn_game_on(game_id(1), setup, store, config(DEFAULT), &pool).unwrap();
    let mut clients = join_and_ready(&handle).await;
    let (id, _, _) = clocked(&mut clients[1]).await;
    clients[1].drain();

    busy.store(true, Ordering::SeqCst);
    let asked = tokio::spawn({
        let handle = handle.clone();
        async move { handle.status().await.unwrap() }
    });
    while !caught.load(Ordering::SeqCst) {
        tokio::task::yield_now().await;
    }
    tokio::time::advance(Duration::from_secs(answered_at)).await;
    pass(&handle, &clients[1], id).await;
    tokio::time::advance(Duration::from_secs(20 - answered_at)).await;
    busy.store(false, Ordering::SeqCst);
    let before = asked.await.unwrap();

    let after = handle.status().await.unwrap();
    assert!(
        after.events > before.events,
        "the seat passed or was passed for"
    );
    let stale = |message: &ServerMessage| matches!(message, ServerMessage::Error { code, .. } if *code == ErrorCode::StaleDecision);
    assert_eq!(clients[1].drain().iter().any(stale), too_late);
}

#[tokio::test(start_paused = true)]
async fn an_answer_in_time_stops_the_clock_and_the_next_decision_starts_its_own() {
    let (handle, _) = spawn(instant_table(), DEFAULT);
    let mut clients = join_and_ready(&handle).await;
    let (first, _, _) = clocked(&mut clients[1]).await;

    tokio::time::advance(Duration::from_secs(9)).await;
    pass(&handle, &clients[1], first).await;
    let (second, _, left) = clocked(&mut clients[1]).await;
    assert!(second > first);
    assert_eq!(left, Some(10_000));
    let status = handle.status().await.unwrap();

    // The first clock would have run out now; it was stopped by the answer.
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(quiet(&handle).await, status);
    silent(&clients[1].drain());

    tokio::time::advance(Duration::from_secs(9)).await;
    let (third, _, _) = clocked(&mut clients[1]).await;
    assert!(third > second, "the second clock ran out on its own time");
}

#[tokio::test(start_paused = true)]
async fn a_pass_made_for_the_seat_is_the_normal_pass_in_the_log() {
    let (handle, store) = spawn(instant_table(), DEFAULT);
    let mut clients = join_and_ready(&handle).await;
    clocked(&mut clients[1]).await;
    let events = handle.status().await.unwrap().events;
    clients[1].drain();

    tokio::time::advance(RESPONSE).await;
    let status = moved_past(&handle, events).await;
    let logged = store.inner().load(game_id(1)).await.unwrap();
    assert_eq!(logged.len() as u64, status.events);
    assert!(matches!(
        logged[usize::try_from(events).unwrap()],
        Event::PriorityPassed { player } if player == PlayerId(1)
    ));
    // Seat 0 saw it like any other pass.
    let seen = clients[0].drain();
    assert!(seen.iter().any(|m| matches!(m, ServerMessage::Events(_))));
}

#[tokio::test(start_paused = true)]
async fn the_active_player_is_never_on_a_clock() {
    let setup = Scenario::new(2).hand(0, [forest()]).setup().unwrap();
    let (handle, _) = spawn(setup, DEFAULT);
    let mut clients = join_and_ready(&handle).await;
    let (_, decision, left) = clocked(&mut clients[0]).await;
    assert_eq!(left, None);
    let DecisionKind::Priority(options) = &decision.kind else {
        panic!("expected priority");
    };
    assert!(options.can_act);

    let status = handle.status().await.unwrap();
    tokio::time::advance(Duration::from_hours(1)).await;
    assert_eq!(
        quiet(&handle).await,
        status,
        "an hour later the game still waits for seat 0"
    );
    silent(&clients[0].drain());
}

#[tokio::test(start_paused = true)]
async fn a_seat_that_is_not_the_active_player_is_hurried_even_with_nothing_to_do() {
    // Auto-pass off: seat 0's idle window is delivered and, once passed, so is seat 1's.
    let setup = Scenario::new(2).setup().unwrap();
    let (handle, store) = spawn(
        setup,
        Pace {
            auto_pass: false,
            ..DEFAULT
        },
    );
    let mut clients = join_and_ready(&handle).await;
    let (id, _, left) = clocked(&mut clients[0]).await;
    assert_eq!(left, None, "the active player holds its own turn");
    pass(&handle, &clients[0], id).await;
    let (window, decision, left) = clocked(&mut clients[1]).await;
    assert_eq!(
        left,
        Some(10_000),
        "an idle window holds the table for nothing, so it has the usual clock"
    );
    let DecisionKind::Priority(options) = &decision.kind else {
        panic!("expected priority");
    };
    assert!(!options.can_act);

    // At the deadline the server passes for it, as for any seat, and a late answer is stale.
    let events = handle.status().await.unwrap().events;
    let passed = passes_by(&store.inner().load(game_id(1)).await.unwrap(), PlayerId(1));
    clients[1].drain();
    tokio::time::advance(RESPONSE).await;
    let status = moved_past(&handle, events).await;
    assert_eq!(status.waiting_on, Some(seat(0)));
    let logged = store.inner().load(game_id(1)).await.unwrap();
    assert_eq!(passes_by(&logged, PlayerId(1)), passed + 1);
    clients[1].drain();
    pass(&handle, &clients[1], window).await;
    handle.status().await.unwrap();
    assert!(is_stale(&clients[1].drain()));
}

/// Passes for whoever is asked about priority until seat 1 is asked to block; returns that decision.
async fn until_blockers(handle: &GameHandle, clients: &mut [Client]) -> Clocked {
    for _ in 0..50 {
        handle.status().await.unwrap();
        let mut asked = Vec::new();
        for (n, client) in clients.iter_mut().enumerate() {
            asked.extend(client.drain().into_iter().map(|message| (n, message)));
        }
        for (n, message) in asked {
            let ServerMessage::Decision {
                id,
                decision,
                deadline_ms,
                ..
            } = message
            else {
                continue;
            };
            match decision.kind {
                DecisionKind::DeclareBlockers(_) => return (id, decision, deadline_ms),
                DecisionKind::Priority(_) => pass(handle, &clients[n], id).await,
                _ => {}
            }
        }
    }
    panic!("seat 1 was never asked to block");
}

#[rstest]
#[case::with_auto_pass(DEFAULT)]
#[case::without_it(Pace { auto_pass: false, ..DEFAULT })]
#[tokio::test(start_paused = true)]
async fn a_defender_has_forty_five_seconds_and_the_expiry_declares_no_blocks(#[case] pace: Pace) {
    let (handle, store) = spawn(combat_table(true), pace);
    let mut clients = join_and_ready(&handle).await;

    // The attacker is the active player: no clock for its declaration.
    let (attack_id, decision, left) = clocked(&mut clients[0]).await;
    assert_eq!(left, None);
    let DecisionKind::DeclareAttackers(options) = &decision.kind else {
        panic!("expected the attack, got {decision:?}");
    };
    let raider = options.attackers[0].object;
    let attack = Answer::DeclareAttackers(vec![(raider, AttackTarget::Player(PlayerId(1)))]);
    clients[0]
        .say(
            &handle,
            ClientMessage::Answer {
                decision: attack_id,
                answer: attack,
            },
        )
        .await;

    let (blockers_id, decision, left) = until_blockers(&handle, &mut clients).await;
    assert!(matches!(decision.kind, DecisionKind::DeclareBlockers(_)));
    assert_eq!(left, Some(45_000));
    let events = handle.status().await.unwrap().events;

    tokio::time::advance(Duration::from_secs(44)).await;
    assert_eq!(quiet(&handle).await.events, events, "a second early");
    tokio::time::advance(Duration::from_secs(1)).await;
    moved_past(&handle, events).await;

    let logged = store.inner().load(game_id(1)).await.unwrap();
    assert!(logged.iter().any(|e| matches!(
        e,
        Event::BlockersDeclared { player, blocks } if *player == PlayerId(1) && blocks.is_empty()
    )));
    clients[1].drain();
    clients[1]
        .say(
            &handle,
            ClientMessage::Answer {
                decision: blockers_id,
                answer: Answer::DeclareBlockers(Vec::new()),
            },
        )
        .await;
    handle.status().await.unwrap();
    assert!(is_stale(&clients[1].drain()));
}

#[rstest]
#[case::with_auto_pass(DEFAULT)]
#[case::without_it(Pace { auto_pass: false, ..DEFAULT })]
#[tokio::test(start_paused = true)]
async fn a_defender_has_no_deadline_to_block_unless_the_table_turns_the_blocker_timer_on(
    #[case] pace: Pace,
) {
    // The house rule left out is the default; it may also be set to false.
    for rule in [None, Some(false)] {
        let mut setup = combat_table(false);
        setup.house_rules.blocker_timer = rule;
        let (handle, _) = spawn(setup, pace);
        let mut clients = join_and_ready(&handle).await;
        let (attack_id, decision, _) = clocked(&mut clients[0]).await;
        let DecisionKind::DeclareAttackers(options) = &decision.kind else {
            panic!("expected the attack, got {decision:?}");
        };
        let raider = options.attackers[0].object;
        let attack = Answer::DeclareAttackers(vec![(raider, AttackTarget::Player(PlayerId(1)))]);
        clients[0]
            .say(
                &handle,
                ClientMessage::Answer {
                    decision: attack_id,
                    answer: attack,
                },
            )
            .await;

        let (blockers_id, decision, left) = until_blockers(&handle, &mut clients).await;
        assert!(matches!(decision.kind, DecisionKind::DeclareBlockers(_)));
        assert_eq!(left, None, "no deadline with the rule {rule:?}");
        let events = handle.status().await.unwrap().events;

        // Nothing answers for the defender, however long it takes.
        tokio::time::advance(Duration::from_hours(2)).await;
        assert_eq!(quiet(&handle).await.events, events, "the table waits");
        clients[1].drain();
        clients[1]
            .say(
                &handle,
                ClientMessage::Answer {
                    decision: blockers_id,
                    answer: Answer::DeclareBlockers(Vec::new()),
                },
            )
            .await;
        handle.status().await.unwrap();
        assert!(!is_stale(&clients[1].drain()), "the answer is still taken");
    }
}

#[tokio::test(start_paused = true)]
async fn a_reconnect_is_sent_the_time_that_is_left() {
    let (handle, _) = spawn(instant_table(), DEFAULT);
    let mut clients = join_and_ready(&handle).await;
    let (id, decision, left) = clocked(&mut clients[1]).await;
    assert_eq!(left, Some(10_000));

    tokio::time::advance(Duration::from_secs(4)).await;
    let mut back = Client::join(&handle, 1).await;
    assert!(matches!(back.next().await, ServerMessage::Welcome { .. }));
    assert!(matches!(back.next().await, ServerMessage::Snapshot { .. }));
    assert_eq!(
        back.next().await,
        ServerMessage::Decision {
            id,
            decision: decision.clone(),
            deadline_ms: Some(6_000),
            show_after_ms: None,
            asking: None,
        }
    );

    tokio::time::advance(Duration::from_secs(3)).await;
    handle.send(seat(1), ClientMessage::Resync).await.unwrap();
    let (again, _, left) = clocked(&mut back).await;
    assert_eq!(
        (again, left),
        (id, Some(3_000)),
        "the same decision with less time"
    );
}

#[tokio::test(start_paused = true)]
async fn the_clock_runs_while_the_seat_is_away() {
    let (handle, _) = spawn(instant_table(), DEFAULT);
    let mut clients = join_and_ready(&handle).await;
    let (id, _, _) = clocked(&mut clients[1]).await;
    let events = handle.status().await.unwrap().events;

    handle.leave(seat(1)).await;
    tokio::time::advance(RESPONSE).await;
    moved_past(&handle, events).await;

    let mut back = Client::join(&handle, 1).await;
    assert!(matches!(back.next().await, ServerMessage::Welcome { .. }));
    assert!(matches!(back.next().await, ServerMessage::Snapshot { .. }));
    let (next, _, left) = clocked(&mut back).await;
    assert!(next > id, "the window it missed was passed for it");
    assert_eq!(left, Some(10_000));
}

#[tokio::test(start_paused = true)]
async fn clocks_can_be_switched_off() {
    let pace = Pace {
        response: None,
        blocks: None,
        think: None,
        active: None,
        extension: None,
        relaxed: None,
        grace: std::time::Duration::ZERO,
        ..DEFAULT
    };
    let (handle, _) = spawn(instant_table(), pace);
    let mut clients = join_and_ready(&handle).await;
    let (_, _, left) = clocked(&mut clients[1]).await;
    assert_eq!(left, None);
    let status = handle.status().await.unwrap();
    tokio::time::advance(Duration::from_hours(1)).await;
    assert_eq!(quiet(&handle).await, status);
}

#[tokio::test(start_paused = true)]
async fn the_opening_decisions_have_no_clock_even_with_every_clock_on() {
    let every = Pace {
        active: Some(Duration::from_secs(30)),
        ..DEFAULT
    };
    let (handle, _) = spawn(table_setup(3, 5), every);
    let mut clients = Vec::new();
    for n in 0..3 {
        clients.push(Client::join(&handle, n).await);
    }
    for client in &clients {
        client.say(&handle, ClientMessage::Ready).await;
    }
    let status = handle.status().await.unwrap();
    let waiting = status.waiting_on.unwrap().index();
    let (_, decision, left) = clocked(&mut clients[waiting]).await;
    assert!(matches!(decision.kind, DecisionKind::Mulligan(_)));
    assert_eq!(left, None);

    tokio::time::advance(Duration::from_hours(1)).await;
    assert_eq!(quiet(&handle).await, status);
}

#[tokio::test(start_paused = true)]
async fn a_failed_save_at_the_deadline_keeps_the_decision_and_retries_a_second_later() {
    let (handle, store) = spawn(instant_table(), DEFAULT);
    let mut clients = join_and_ready(&handle).await;
    let (id, _, _) = clocked(&mut clients[1]).await;
    let before = handle.status().await.unwrap();
    clients[1].drain();

    store.fail(true);
    tokio::time::advance(RESPONSE).await;
    let error = clients[1]
        .until(|m| match m {
            ServerMessage::Error { code, .. } => Some(*code),
            _ => None,
        })
        .await;
    assert_eq!(error, ErrorCode::Internal);
    assert_eq!(handle.status().await.unwrap(), before, "nothing changed");
    // No tight loop: one error, then nothing until the retry.
    quiet(&handle).await;
    assert_eq!(clients[1].drain().len(), 0);

    tokio::time::advance(Duration::from_secs(1)).await;
    clients[1]
        .until(|m| matches!(m, ServerMessage::Error { .. }).then_some(()))
        .await;

    store.fail(false);
    tokio::time::advance(Duration::from_secs(1)).await;
    let (next, _, left) = clocked(&mut clients[1]).await;
    assert!(next > id);
    assert_eq!(left, Some(10_000));
    assert!(handle.status().await.unwrap().events > before.events);
}

#[tokio::test(start_paused = true)]
async fn a_resumed_game_starts_the_clock_of_its_pending_decision_afresh() {
    let setup = instant_table();
    let store = FlakyStore::new();
    let first = spawn_game_with(game_id(1), setup.clone(), store.clone(), config(DEFAULT)).unwrap();
    let mut clients = join_and_ready(&first).await;
    let (_, _, left) = clocked(&mut clients[1]).await;
    assert_eq!(left, Some(10_000));
    let stopped = first.status().await.unwrap();
    drop(clients);
    drop(first);
    tokio::time::advance(Duration::from_secs(5)).await;

    // A resumed game starts every seat in the server's default mode: Full Control for all, so the window is delivered.
    let held = Pace {
        auto_pass: false,
        ..DEFAULT
    };
    let second = Box::pin(resume_game_with(
        store.clone(),
        game_id(1),
        setup,
        config(held),
    ))
    .await
    .unwrap();
    assert_eq!(second.status().await.unwrap().events, stopped.events);
    let mut back = Client::join(&second, 1).await;
    assert!(matches!(back.next().await, ServerMessage::Welcome { .. }));
    assert!(matches!(back.next().await, ServerMessage::Snapshot { .. }));
    let (_, _, left) = clocked(&mut back).await;
    assert_eq!(
        left,
        Some(10_000),
        "the process was away; the clock starts over"
    );

    let passed = passes_by(&store.inner().load(game_id(1)).await.unwrap(), PlayerId(1));
    tokio::time::advance(RESPONSE).await;
    moved_past(&second, stopped.events).await;
    let logged = store.inner().load(game_id(1)).await.unwrap();
    assert_eq!(
        passes_by(&logged, PlayerId(1)),
        passed + 1,
        "and it runs out like any other"
    );
}

/// The server's own settings: the Quick lengths of [`DEFAULT`] with the Relaxed ones beside them, as the server
/// starts, and no countdown delay.
fn server_pace() -> Pace {
    Pace {
        grace: Duration::ZERO,
        dwell: Dwell::OFF,
        ..Pace::default()
    }
}

fn with_timers(mut setup: GameSetup, timers: Option<Timers>) -> GameSetup {
    setup.house_rules.timers = timers;
    setup
}

#[rstest]
#[case::left_out_is_relaxed(None, 30_000)]
#[case::relaxed(Some(Timers::Relaxed), 30_000)]
#[case::quick(Some(Timers::Quick), 10_000)]
#[tokio::test(start_paused = true)]
async fn a_response_has_the_clock_of_the_tables_timers(
    #[case] timers: Option<Timers>,
    #[case] millis: u64,
) {
    let (handle, _) = spawn(with_timers(instant_table(), timers), server_pace());
    let mut clients = join_and_ready(&handle).await;
    let (_, _, left) = clocked(&mut clients[1]).await;
    assert_eq!(left, Some(millis));
}

#[tokio::test(start_paused = true)]
async fn relaxed_timers_pass_for_a_seat_at_thirty_seconds_and_not_before() {
    let (handle, store) = spawn(instant_table(), server_pace());
    let mut clients = join_and_ready(&handle).await;
    let (_, _, left) = clocked(&mut clients[1]).await;
    assert_eq!(left, Some(30_000));
    let events = handle.status().await.unwrap().events;
    let passed = passes_by(&store.inner().load(game_id(1)).await.unwrap(), PlayerId(1));
    clients[1].drain();

    tokio::time::advance(Duration::from_secs(29)).await;
    assert_eq!(quiet(&handle).await.events, events, "a second early");
    tokio::time::advance(Duration::from_secs(1)).await;
    moved_past(&handle, events).await;
    let logged = store.inner().load(game_id(1)).await.unwrap();
    assert_eq!(passes_by(&logged, PlayerId(1)), passed + 1);
}

#[tokio::test(start_paused = true)]
async fn with_the_timers_off_nothing_has_a_deadline_and_nothing_is_passed_by_time() {
    let setup = with_timers(instant_table(), Some(Timers::Off));
    let (handle, store) = spawn(setup, server_pace());
    let mut clients = join_and_ready(&handle).await;
    let (id, _, left) = clocked(&mut clients[1]).await;
    assert_eq!(left, None, "no deadline_ms on the decision");
    let events = handle.status().await.unwrap().events;
    let passed = passes_by(&store.inner().load(game_id(1)).await.unwrap(), PlayerId(1));
    clients[1].drain();

    tokio::time::advance(Duration::from_hours(48)).await;
    assert_eq!(quiet(&handle).await.events, events, "the table waits");
    silent(&clients[1].drain());
    let logged = store.inner().load(game_id(1)).await.unwrap();
    assert_eq!(passes_by(&logged, PlayerId(1)), passed);

    // The seat's answer is still the answer, however late.
    pass(&handle, &clients[1], id).await;
    moved_past(&handle, events).await;
    let logged = store.inner().load(game_id(1)).await.unwrap();
    assert_eq!(passes_by(&logged, PlayerId(1)), passed + 1);
}

/// Plays seat 0's attack in `setup` and returns the deadline of seat 1's decision to block.
async fn block_deadline(setup: GameSetup) -> Option<u64> {
    let (handle, _) = spawn(setup, server_pace());
    let mut clients = join_and_ready(&handle).await;
    let (attack_id, decision, _) = clocked(&mut clients[0]).await;
    let DecisionKind::DeclareAttackers(options) = &decision.kind else {
        panic!("expected the attack, got {decision:?}");
    };
    let raider = options.attackers[0].object;
    let attack = Answer::DeclareAttackers(vec![(raider, AttackTarget::Player(PlayerId(1)))]);
    clients[0]
        .say(
            &handle,
            ClientMessage::Answer {
                decision: attack_id,
                answer: attack,
            },
        )
        .await;
    let (_, decision, left) = until_blockers(&handle, &mut clients).await;
    assert!(matches!(decision.kind, DecisionKind::DeclareBlockers(_)));
    left
}

#[rstest]
#[case::relaxed_with_the_blocker_timer(None, true, Some(90_000))]
#[case::quick_with_the_blocker_timer(Some(Timers::Quick), true, Some(45_000))]
#[case::off_with_the_blocker_timer(Some(Timers::Off), true, None)]
#[case::relaxed_without_the_blocker_timer(None, false, None)]
#[case::quick_without_the_blocker_timer(Some(Timers::Quick), false, None)]
#[tokio::test(start_paused = true)]
async fn a_defender_blocks_on_the_timers_block_clock_where_the_blocker_timer_is_on(
    #[case] timers: Option<Timers>,
    #[case] timer: bool,
    #[case] millis: Option<u64>,
) {
    let setup = with_timers(combat_table(timer), timers);
    assert_eq!(block_deadline(setup).await, millis);
}
