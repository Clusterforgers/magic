//! Goal: a seat asked ahead of its turn is asked alone and answers as if in turn: nobody hears of the question or the answer, a pass takes effect once the seat holds priority, and a play is made at that moment and never sooner, at a table of any size; the first play ends the round, so every other question is withdrawn from the seats that had not passed, with word of a play that was dropped; a stop, Full Control or a yield set meanwhile counts for the question at once; an answer that does not fit, or a second one, is refused and changes nothing; a seat that joins again finds its question; and its response clock starts when it holds priority. A pass given ahead is taken back until it takes effect, however often: the seat alone hears that it is held and that it is asked again, under a new number, and after it took effect there is nothing to take back.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::time::Duration;

use common::{Tape, game_id, ms, roomy, seat};
use mtg_core::house::HouseRules;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::choose::TargetChoice;
use mtg_engine::decision::{DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Answer, Event, GameSetup};
use mtg_protocol::{ClientMessage, DecisionId, FullControlMode, ServerMessage, YieldUntil};
use mtg_server::{Dwell, EventStore, GameConfig, GameHandle, MemoryStore, Pace, spawn_game_with};
use mtg_testkit::Scenario;
use mtg_testkit::cards::{giant, instant};
use rstest::rstest;
use tokio::time::Instant;

/// How long a seat that cannot act waits.
const DWELL: u64 = 600;
const PASS: Answer = Answer::Priority(PriorityAction::Pass);

/// Seat 0 holds a spell in its main phase; the seats of `able` hold an instant they can cast, the others a giant.
fn round(seats: usize, able: &[usize], teams: Option<Teams>) -> GameSetup {
    let mut scenario = Scenario::new(seats)
        .seed(3)
        .house_rules(HouseRules {
            teams,
            ..HouseRules::default()
        })
        .at(2, 0, Step::Main1)
        .hand(0, [instant("Opening", 0, &[])]);
    for n in 0..seats {
        scenario = scenario.library(n, vec![giant(); 30]);
        if n > 0 {
            let card = if able.contains(&n) {
                instant("Trick", 0, &[])
            } else {
                giant()
            };
            scenario = scenario.hand(n, [card]);
        }
    }
    scenario.setup().unwrap()
}

/// A game on paused time whose seats say what a test makes them say.
struct Table {
    handle: GameHandle,
    store: MemoryStore,
    tapes: Vec<Tape>,
    /// How much of each tape `heard` has told.
    read: Vec<std::cell::Cell<usize>>,
    since: Instant,
}

impl Table {
    /// Plays up to the round over seat 0's spell, which begins at 0: seat 0, the round's
    /// first, waited its own dwell before.
    async fn cast(seats: usize, able: &[usize], response: Option<Duration>) -> Table {
        let table = Table::open(round(seats, able, None), seats, response).await;
        table.run_to(0).await;
        table
    }

    /// Plays up to seat 0's spell, a dwell before 0.
    async fn open(setup: GameSetup, seats: usize, response: Option<Duration>) -> Table {
        let store = MemoryStore::new();
        let config = GameConfig {
            pace: Pace {
                dwell: Dwell::fixed(DWELL),
                response,
                blocks: None,
                think: None,
                active: None,
                extension: None,
                relaxed: None,
                ..Pace::default()
            },
            ..roomy()
        };
        let handle = spawn_game_with(game_id(1), setup, store.clone(), config).unwrap();
        let since = Instant::now() + Duration::from_millis(DWELL);
        let mut tapes = Vec::new();
        for n in 0..seats {
            tapes.push(Tape::listen(handle.join(seat(n)).await.unwrap(), since));
        }
        let read = vec![std::cell::Cell::new(0); seats];
        let table = Table {
            handle,
            store,
            tapes,
            read,
            since,
        };
        for n in 0..seats {
            table.send(n, ClientMessage::Ready).await;
        }
        let (_, decision) = table.tapes[0].last_decision().unwrap();
        for n in 1..seats {
            table.heard(n);
        }
        assert!(matches!(&decision.kind, DecisionKind::Priority(o) if o.can_act));
        table.play(0).await;
        table
    }

    async fn send(&self, from: usize, message: ClientMessage) {
        self.handle.send(seat(from), message).await.unwrap();
        self.settle().await;
    }

    /// Lets the actor deal with everything sent so far and the listeners write it down.
    async fn settle(&self) {
        self.handle.status().await.unwrap();
        for _ in 0..8 {
            tokio::task::yield_now().await;
        }
    }

    async fn run_to(&self, millis: u64) {
        tokio::time::sleep_until(self.since + Duration::from_millis(millis)).await;
        self.settle().await;
    }

    async fn answer(&self, from: usize, answer: Answer) -> DecisionId {
        let (decision, _) = self.tapes[from].last_decision().unwrap();
        let message = ClientMessage::Answer { decision, answer };
        self.send(from, message).await;
        decision
    }

    /// Seat `from` answers its question with the first spell it can cast; the id it answered.
    async fn play(&self, from: usize) -> DecisionId {
        let (_, decision) = self.tapes[from].last_decision().unwrap();
        let DecisionKind::Priority(options) = &decision.kind else {
            panic!("expected priority, got {decision:?}");
        };
        let spell = PriorityAction::CastSpell(options.castable[0]);
        self.answer(from, Answer::Priority(spell)).await
    }

    /// What `from` heard since this was last called and when: batches by the passes they begin with, questions, and refusals.
    fn heard(&self, from: usize) -> Vec<(u64, String)> {
        let heard = self.tapes[from].heard();
        let before = self.read[from].replace(heard.len());
        heard[before..]
            .iter()
            .filter_map(|(at, message)| {
                let said = match message {
                    ServerMessage::Events(batch) => {
                        let told = serde_json::to_string(&batch.events).unwrap();
                        let leading = batch.events.iter().take_while(|event| {
                            let event = serde_json::to_string(event).unwrap();
                            event.contains("PriorityPassed")
                        });
                        let passes = leading.count();
                        let cast = told.contains("SpellCast");
                        format!("{passes} passed{}", if cast { ", a cast" } else { "" })
                    }
                    ServerMessage::Decision { deadline_ms, .. } => match deadline_ms {
                        Some(_) => "asked on a clock".into(),
                        None => "asked".into(),
                    },
                    ServerMessage::Withdrawn { played, .. } => {
                        format!("withdrawn, played {played}")
                    }
                    ServerMessage::Error { code, .. } => format!("{code:?}"),
                    _ => return None,
                };
                Some((ms(*at), said))
            })
            .collect()
    }

    /// What `from` was told of a pass the table holds for it, and when.
    fn held(&self, from: usize) -> Vec<(u64, bool)> {
        let heard = self.tapes[from].heard();
        let told = heard.iter().filter_map(|(at, message)| match message {
            ServerMessage::PassHeld { held } => Some((ms(*at), *held)),
            _ => None,
        });
        told.collect()
    }

    /// The seats that passed and the seats that cast, in order, since seat 0's spell.
    async fn log(&self) -> Vec<String> {
        let log = self.store.load(game_id(1)).await.unwrap();
        let mut said: Vec<String> = log
            .iter()
            .filter_map(|event| match event {
                Event::PriorityPassed { player } => Some(format!("{} passes", player.index())),
                Event::SpellCast { player, .. } => Some(format!("{} casts", player.index())),
                _ => None,
            })
            .collect();
        said.remove(0);
        said
    }
}

fn said(lines: &[(u64, &str)]) -> Vec<(u64, String)> {
    lines
        .iter()
        .map(|(at, s)| (*at, (*s).to_string()))
        .collect()
}

#[rstest]
#[case::three(3)]
#[case::four(4)]
#[case::six(6)]
#[tokio::test(start_paused = true)]
async fn the_last_seat_is_asked_as_the_others_begin_to_wait_and_its_pass_comes_in_turn(
    #[case] seats: usize,
) {
    let last = seats - 1;
    let table = Table::cast(seats, &[last], None).await;
    let all = format!("{last} passed");
    assert_eq!(table.heard(last).last().unwrap(), &(0, "asked".to_string()));
    for n in 1..last {
        assert!(table.heard(n).iter().all(|(_, said)| said != "asked"));
    }
    table.run_to(100).await;
    table.answer(last, PASS).await;
    table.run_to(DWELL - 1).await;
    for n in 1..seats {
        assert_eq!(table.heard(n), [], "nobody hears of the answer");
    }
    assert_eq!(table.log().await, ["0 passes"]);
    table.run_to(DWELL).await;
    assert_eq!(table.heard(1), said(&[(DWELL, all.as_str())]));
}

#[tokio::test(start_paused = true)]
async fn a_play_made_ahead_is_made_once_its_seat_holds_priority() {
    let table = Table::cast(4, &[2], None).await;
    table.run_to(100).await;
    table.heard(3);
    table.play(2).await;
    table.run_to(DWELL - 1).await;
    assert_eq!(table.heard(3), []);
    table.run_to(DWELL).await;
    let heard = table.heard(3);
    assert!(heard.iter().all(|(at, _)| *at == DWELL), "{heard:?}");
    assert_eq!(table.log().await[..3], ["0 passes", "1 passes", "2 casts"]);
}

#[tokio::test(start_paused = true)]
async fn the_first_play_ends_the_round_and_drops_the_answers_given_ahead() {
    let table = Table::cast(5, &[1, 2, 3, 4], None).await;
    for n in 1..5 {
        assert_eq!(table.heard(n).last().unwrap().1, "asked", "seat {n}");
    }
    table.run_to(100).await;
    let dropped = table.play(2).await;
    table.answer(3, PASS).await;
    table.run_to(300).await;
    table.play(1).await;
    assert_eq!(
        table.log().await[..2],
        ["0 passes", "1 casts"],
        "the later play was never made"
    );
    // Whose play was dropped hears so, whose question was open sees it close, and who had passed hears nothing.
    let asides = |n: usize| {
        let mut heard = table.heard(n);
        heard.retain(|(_, said)| !said.contains(" passed"));
        heard
    };
    assert_eq!(asides(2), said(&[(300, "withdrawn, played true")]));
    assert_eq!(asides(3), []);
    assert_eq!(asides(4), said(&[(300, "withdrawn, played false")]));
    // Seat 1 waits first in the new round, and then the others are asked together about its spell.
    table.run_to(300 + DWELL).await;
    for n in 2..5 {
        assert_eq!(asides(n), said(&[(300 + DWELL, "asked")]), "seat {n}");
    }
    // An answer to the question of the round before is late.
    let stale = ClientMessage::Answer {
        decision: dropped,
        answer: PASS,
    };
    table.send(2, stale).await;
    assert_eq!(asides(2), said(&[(300 + DWELL, "StaleDecision")]));
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_does_not_fit_or_comes_twice_is_refused_and_changes_nothing() {
    let table = Table::cast(4, &[2, 3], None).await;
    let (of_three, _) = table.tapes[3].last_decision().unwrap();
    table.heard(2);
    table
        .answer(2, Answer::ChooseTargets(TargetChoice::Targets(Vec::new())))
        .await;
    assert_eq!(table.heard(2), said(&[(0, "IllegalAnswer")]));
    let theirs = ClientMessage::Answer {
        decision: of_three,
        answer: PASS,
    };
    table.send(1, theirs).await;
    let first = table.handle.status().await.unwrap();
    assert_eq!(first.waiting_on, Some(seat(1)));
    table.answer(3, PASS).await;
    assert_eq!(table.answer(3, PASS).await, of_three);
    assert_eq!(table.heard(3).last().unwrap().1, "StaleDecision");
    table.run_to(DWELL).await;
    assert_eq!(
        table.log().await,
        ["0 passes", "1 passes"],
        "seat 2 is asked"
    );
}

#[rstest]
#[case::full_control(ClientMessage::FullControl { mode: FullControlMode::Held })]
#[case::the_next_window(ClientMessage::FullControl { mode: FullControlMode::NextWindow })]
#[case::auto_pass_off(ClientMessage::AutoPass { enabled: false })]
#[tokio::test(start_paused = true)]
async fn a_seat_that_asks_for_the_window_while_it_waits_ahead_is_asked_at_once(
    #[case] message: ClientMessage,
) {
    let table = Table::cast(4, &[], None).await;
    table.run_to(200).await;
    table.heard(3);
    table.heard(2);
    table.send(3, message).await;
    assert_eq!(table.heard(3), said(&[(200, "asked")]));
    assert_eq!(table.heard(2), []);
    table.run_to(DWELL).await;
    assert_eq!(table.log().await, ["0 passes", "1 passes", "2 passes"]);
    table.answer(3, PASS).await;
    assert_eq!(table.log().await[3], "3 passes");
}

#[tokio::test(start_paused = true)]
async fn a_yield_set_while_asked_ahead_passes_in_turn() {
    let table = Table::cast(4, &[3], None).await;
    table.run_to(200).await;
    table.heard(2);
    let until = YieldUntil::Resolve;
    table.send(3, ClientMessage::Yield { until }).await;
    assert_eq!(table.heard(2), [], "nobody hears of it");
    table.run_to(DWELL).await;
    assert_eq!(table.log().await[3], "3 passes");
}

#[tokio::test(start_paused = true)]
async fn a_seat_that_joins_again_finds_its_question_until_it_has_answered() {
    let mut table = Table::cast(4, &[3], None).await;
    let (asked, _) = table.tapes[3].last_decision().unwrap();
    for answered in [false, true] {
        if answered {
            table.answer(3, PASS).await;
        }
        let inbox = table.handle.join(seat(3)).await.unwrap();
        table.tapes[3] = Tape::listen(inbox, table.since);
        table.settle().await;
        let found = table.tapes[3].last_decision().map(|(id, _)| id);
        assert_eq!(found, (!answered).then_some(asked));
    }
    table.run_to(DWELL).await;
    assert_eq!(table.log().await[3], "3 passes");
}

#[tokio::test(start_paused = true)]
async fn the_response_clock_starts_when_the_seat_holds_priority() {
    let table = Table::cast(4, &[2, 3], Some(Duration::from_secs(10))).await;
    let (id, _) = table.tapes[3].last_decision().unwrap();
    assert_eq!(table.heard(3).last().unwrap().1, "asked");
    // Seat 3 passes ahead, so no clock of its own ever runs; seat 2 lets its clock run out.
    table.answer(3, PASS).await;
    table.run_to(DWELL).await;
    assert_eq!(
        table.heard(2).last().unwrap(),
        &(DWELL, "asked on a clock".to_string())
    );
    assert_ne!(table.tapes[2].last_decision().map(|(id, _)| id), Some(id));
    table.run_to(DWELL + 9_900).await;
    assert_eq!(table.log().await.len(), 2);
    table.run_to(DWELL + 14_000).await;
    assert_eq!(table.log().await[2..4], ["2 passes", "3 passes"]);
    assert!(
        table
            .heard(3)
            .iter()
            .all(|(_, said)| !said.starts_with("asked"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_concession_before_its_turn_leaves_a_seat_asked_ahead_its_question() {
    let table = Table::cast(4, &[2, 3], None).await;
    table.run_to(100).await;
    table.send(1, ClientMessage::Concede).await;
    for n in [2, 3] {
        table.answer(n, PASS).await;
        let heard = table.heard(n);
        assert!(
            heard.iter().all(|(_, said)| said != "StaleDecision"),
            "{heard:?}"
        );
    }
    let log = table.log().await;
    assert_eq!(log[..3], ["0 passes", "2 passes", "3 passes"]);
}

#[tokio::test(start_paused = true)]
async fn a_teammate_beside_the_holder_plays_at_once_and_passes_in_turn() {
    for plays in [true, false] {
        // Seat 0 waits over its own spell; seat 1 shares its team's priority and is asked beside it.
        let teams = Teams::even(TeamMode::TwoHeadedGiant, 2, 2);
        let table = Table::open(round(4, &[1], Some(teams)), 4, None).await;
        assert_eq!(table.heard(1).last().unwrap().1, "asked");
        table.heard(2);
        if plays {
            table.play(1).await;
            assert_eq!(table.log().await, ["1 casts"]);
        } else {
            table.answer(1, PASS).await;
            assert_eq!(table.heard(2), [], "its pass waits for the holder's");
            table.run_to(0).await;
            assert_eq!(table.log().await, ["0 passes", "1 passes"]);
        }
    }
}

#[rstest]
#[tokio::test(start_paused = true)]
async fn a_pass_given_ahead_is_taken_back_until_it_takes_effect(
    #[values(3, 4, 6)] seats: usize,
    #[values(1, 2)] times: u64,
    #[values(true, false)] plays: bool,
) {
    let last = seats - 1;
    let table = Table::cast(seats, &[last], None).await;
    let mut held = Vec::new();
    for time in 0..times {
        table.run_to(100 + 100 * time).await;
        let passed = table.answer(last, PASS).await;
        table.heard(last);
        table.run_to(150 + 100 * time).await;
        table.send(last, ClientMessage::TakeBackPass).await;
        held.extend([(100 + 100 * time, true), (150 + 100 * time, false)]);
        assert_eq!(table.held(last), held);
        assert_eq!(
            table.heard(last),
            said(&[(150 + 100 * time, "asked")]),
            "it is asked again"
        );
        assert_ne!(table.tapes[last].last_decision().unwrap().0, passed);
        // A second press on the way to the question it had answered is no pass of the new one.
        let stale = ClientMessage::Answer {
            decision: passed,
            answer: PASS,
        };
        table.send(last, stale).await;
        assert_eq!(table.heard(last).last().unwrap().1, "StaleDecision");
    }
    if plays {
        table.play(last).await;
    } else {
        table.answer(last, PASS).await;
    }
    for n in 1..last {
        table.run_to(DWELL - 1).await;
        assert_eq!(table.held(n), [], "seat {n} is told nothing");
    }
    table.run_to(DWELL).await;
    let last_said = &table.log().await[last];
    let wanted = if plays { "casts" } else { "passes" };
    assert_eq!(*last_said, format!("{last} {wanted}"));
}

#[tokio::test(start_paused = true)]
async fn a_pass_that_took_effect_or_was_never_given_is_not_taken_back() {
    let table = Table::cast(4, &[3], None).await;
    table.heard(2);
    for n in [1, 2, 3] {
        table.send(n, ClientMessage::TakeBackPass).await;
        assert_eq!(table.held(n), []);
    }
    table.answer(3, PASS).await;
    table.run_to(DWELL).await;
    let log = table.log().await;
    table.heard(3);
    table.send(3, ClientMessage::TakeBackPass).await;
    assert_eq!(table.log().await, log);
    assert!(
        table
            .heard(3)
            .iter()
            .all(|(_, said)| !said.starts_with("asked"))
    );
    assert_eq!(table.held(3).last().map(|(_, held)| *held), Some(false));
}

#[tokio::test(start_paused = true)]
async fn a_seat_that_joins_again_is_told_of_the_pass_it_can_take_back() {
    let mut table = Table::cast(4, &[3], None).await;
    table.answer(3, PASS).await;
    let inbox = table.handle.join(seat(3)).await.unwrap();
    table.tapes[3] = Tape::listen(inbox, table.since);
    table.settle().await;
    assert_eq!(table.held(3), [(0, true)]);
    table.send(3, ClientMessage::TakeBackPass).await;
    assert!(table.tapes[3].last_decision().is_some());
}
