//! Goal: a seat whose player went away shows the others the same whether it could act or not. In two games with the same seed that differ by one card in the hidden hand of the seat that is away, an instant it can cast against one it cannot, every other seat of a table of two to four is sent the same messages at the same moments: the time it has before the table answers for it, the wait, the passes. Once a clock ran out on it the table waits for it no longer than for a seat that cannot act, however many windows come; when it comes back it is asked again wherever it can act, and with the dwell switched off the same comparison finds the difference.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::time::Duration;

use common::{Tape, game_id, kind, ms, passive, roomy, seat};
use mtg_engine::decision::{DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Answer, Decision, GameSetup};
use mtg_protocol::{ClientMessage, ServerMessage};
use mtg_server::{Dwell, GameConfig, MemoryStore, Pace, spawn_game_with};
use mtg_testkit::Scenario;
use mtg_testkit::cards::{free_creature, giant, instant};
use rstest::rstest;
use tokio::time::Instant;

const DWELL: u64 = 600;
const CLOCK: u64 = 10_000;
/// The creatures seat 0 casts, one after the other: each is a window for every other seat.
const SPELLS: usize = 3;
/// Up to here the turn is seat 0's; in its own turn a player has no clock and is waited for, which shows that they can act.
const OWN_TURN: u64 = 13_800;

/// Seat 0 casts its spells in its main phase; the last seat holds an instant it can cast (`able`) or cannot pay for.
fn setup(seats: usize, able: bool) -> GameSetup {
    let mut scenario = Scenario::new(seats).seed(5).at(2, 0, Step::Main1);
    for n in 0..seats {
        scenario = scenario.library(n, vec![giant(); 30]);
    }
    let trick = instant("Trick", if able { 0 } else { 5 }, &[]);
    scenario
        .hand(0, (0..SPELLS).map(|_| free_creature("Opening", 1, 1)))
        .hand(seats - 1, [trick])
        .setup()
        .unwrap()
}

/// Casts what it can and passes otherwise.
fn casts(decision: &Decision) -> Answer {
    match &decision.kind {
        DecisionKind::Priority(options) => Answer::Priority(match options.castable.first() {
            Some(spell) => PriorityAction::CastSpell(*spell),
            None => PriorityAction::Pass,
        }),
        _ => passive(decision),
    }
}

/// When the last seat goes, in ms after the start: before its first window, inside it, or not at all.
#[derive(Debug, Clone, Copy)]
enum Goes {
    AtOnce,
    After(u64),
}

/// A message as a neighbour sees it: its time, its kind and all it says of who is waited for.
fn seen(tape: &Tape) -> Vec<(u64, String)> {
    let heard = tape.heard();
    let told = heard
        .iter()
        .filter(|(at, _)| ms(*at) < OWN_TURN)
        .map(|(at, message)| {
            let said = match message {
                ServerMessage::Presence { .. } | ServerMessage::Deciding { .. } => {
                    serde_json::to_string(message).unwrap()
                }
                ServerMessage::Events(batch) => serde_json::to_string(&batch.events).unwrap(),
                other => kind(other).clone(),
            };
            (ms(*at), said)
        });
    told.collect()
}

/// What each other seat was sent until the last seat was back, `back` ms after the start, and whether that seat finds a question.
async fn run(
    seats: usize,
    able: bool,
    goes: Goes,
    dwell: Dwell,
    back: u64,
) -> (Vec<Vec<(u64, String)>>, bool) {
    let config = GameConfig {
        pace: Pace {
            dwell,
            response: Some(Duration::from_millis(CLOCK)),
            blocks: None,
            think: None,
            active: None,
            extension: Some(Duration::from_secs(20)),
            relaxed: None,
            ..Pace::default()
        },
        ..roomy()
    };
    let handle =
        spawn_game_with(game_id(1), setup(seats, able), MemoryStore::new(), config).unwrap();
    let since = Instant::now();
    let last = seats - 1;
    let mut tapes = Vec::new();
    for n in 0..last {
        let inbox = handle.join(seat(n)).await.unwrap();
        let think = vec![Duration::from_millis(300)];
        tapes.push(Tape::play(
            inbox,
            since,
            handle.clone(),
            seat(n),
            think,
            casts,
        ));
    }
    let away = Tape::listen(handle.join(seat(last)).await.unwrap(), since);
    for n in 0..seats {
        handle.send(seat(n), ClientMessage::Ready).await.unwrap();
    }
    if let Goes::After(wait) = goes {
        tokio::time::sleep_until(since + Duration::from_millis(wait)).await;
    }
    handle.leave(seat(last)).await;
    drop(away);
    tokio::time::sleep_until(since + Duration::from_millis(back)).await;
    let returned = Tape::listen(handle.join(seat(last)).await.unwrap(), since);
    handle.status().await.unwrap();
    tokio::task::yield_now().await;
    let asked = returned.last_decision().is_some();
    (tapes.iter().map(seen).collect(), asked)
}

#[rstest]
#[tokio::test(start_paused = true)]
async fn nobody_can_tell_whether_a_seat_that_is_away_could_act(
    #[values(2, 3, 4)] seats: usize,
    #[values(Goes::AtOnce, Goes::After(1_300), Goes::After(5_000))] goes: Goes,
) {
    let dwell = Dwell::fixed(DWELL);
    // A seat that is there shows what it does, so it goes before it is asked or while all wait for it.
    let (able, _) = run(seats, true, goes, dwell, 40_000).await;
    let (unable, _) = run(seats, false, goes, dwell, 40_000).await;
    if matches!(goes, Goes::After(5_000)) {
        // Until it went, the seat that could act was waited for and the other was passed for: the table saw that it can.
        assert_ne!(able, unable);
        return;
    }
    assert_eq!(able, unable);
}

#[tokio::test(start_paused = true)]
async fn without_a_dwell_the_same_comparison_finds_the_difference() {
    let dwell = Dwell::OFF;
    let (able, asked) = run(3, true, Goes::AtOnce, dwell, 40_000).await;
    let (unable, _) = run(3, false, Goes::AtOnce, dwell, 40_000).await;
    assert!(asked);
    assert_ne!(able, unable);
}

/// The table waits the clock once, not once a window: the spells after the first resolve at the pace of idle seats.
#[rstest]
#[tokio::test(start_paused = true)]
async fn a_seat_that_let_a_clock_run_out_is_waited_for_no_more(
    #[values(2, 3, 4)] seats: usize,
    #[values(true, false)] able: bool,
) {
    let (others, _) = run(seats, able, Goes::AtOnce, Dwell::fixed(DWELL), 40_000).await;
    let cast_at: Vec<u64> = others[0]
        .iter()
        .filter(|(_, said)| said.contains("SpellCast"))
        .map(|(at, _)| *at)
        .collect();
    assert_eq!(cast_at.len(), SPELLS, "{:?}", others[0]);
    assert!(cast_at[1] - cast_at[0] >= CLOCK, "{cast_at:?}");
    assert!(cast_at[2] - cast_at[1] < CLOCK / 2, "{cast_at:?}");
}

#[rstest]
#[case::while_the_table_waits(4_000, 4_000)]
#[case::after_its_clock_ran_out(12_000, 12_600)]
#[tokio::test(start_paused = true)]
async fn a_seat_that_comes_back_is_asked_where_it_can_act(
    #[values(2, 3, 4)] seats: usize,
    #[case] of_two: u64,
    #[case] of_more: u64,
) {
    // Each other seat that is passed for makes the round a dwell longer.
    let back = if seats == 2 { of_two } else { of_more };
    for able in [true, false] {
        let (_, asked) = run(seats, able, Goes::AtOnce, Dwell::fixed(DWELL), back).await;
        assert_eq!(asked, able);
    }
}
