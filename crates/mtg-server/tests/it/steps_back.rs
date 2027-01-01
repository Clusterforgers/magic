//! Goal: what a seat answers and takes back while it announces a spell is its own: in two games that differ only in the steps it took back, every other seat and a spectator are sent the same messages at the same moments, and nothing at all between the first question and the payment, whether the spell is cast or taken back; the log and the state end the same; the seat itself is told its steps, after a reconnect too; going back and answering again buys it no time, in an announcement and among the piles an effect has it make; and another seat's step back is refused to that seat alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::time::Duration;

use common::{Tape, Taped, game_id, passive, roomy, seat, without_turn_time};
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{CardsChoice, NumberChoice, Target, TargetChoice};
use mtg_engine::decision::{PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Answer, DecisionKind, Event, GameSetup, StepChoice};
use mtg_protocol::{ClientMessage, DecisionName, FullControlMode, ServerMessage};
use mtg_server::{Dwell, EventStore, GameConfig, GameHandle, MemoryStore, Pace, spawn_game_with};
use mtg_testkit::cards::{giant, island, mountain};
use mtg_testkit::corpus::card;
use mtg_testkit::x_cards::stroke;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;
use tokio::time::Instant;

/// The seat that casts the spell, in response to the active seat 0.
const CASTER: usize = 1;

/// The response clock of the table in milliseconds.
const RESPONSE: u64 = 10_000;

/// The clock of the active player at a table that sets one, in milliseconds.
const ACTIVE: u64 = 20_000;

/// The table paces of the server without a dwell.
const PACE: Pace = Pace {
    auto_pass: true,
    response: Some(Duration::from_millis(RESPONSE)),
    blocks: Some(Duration::from_secs(45)),
    think: Some(Duration::from_mins(1)),
    active: None,
    extension: None,
    relaxed: None,
    grace: Duration::ZERO,
    dwell: Dwell::OFF,
};

/// Seat 1 holds "{X}{U}{U}: target player draws X cards" in seat 0's main phase and can pay for X up to 3.
fn game(seats: usize) -> GameSetup {
    let table = Scenario::new(seats).seed(7).at(2, 0, Step::Main1);
    (0..seats)
        .fold(table, |table, n| table.library(n, vec![giant(); 30]))
        .hand(CASTER, [stroke().unwrap()])
        .battlefield(CASTER, vec![ready(island()); 5])
        .setup()
        .unwrap()
}

/// Seat 1 holds Whims of the Fates in its own main phase, can pay for it and has every permanent to separate.
fn piles() -> GameSetup {
    let table = Scenario::new(2).seed(7).at(2, CASTER, Step::Main1);
    (0..2)
        .fold(table, |table, n| table.library(n, vec![giant(); 30]))
        .hand(CASTER, [card("Whims of the Fates").unwrap()])
        .battlefield(CASTER, vec![ready(mountain()); 9])
        .setup()
        .unwrap()
}

/// What the caster does at one moment of a script.
#[derive(Clone, Copy, Debug)]
enum Act {
    X(u32),
    Target(usize),
    Back(u32),
    Undo,
    Pay,
}

impl Act {
    fn answer(self) -> Answer {
        match self {
            Act::X(x) => Answer::ChooseNumber(NumberChoice::Number(x)),
            Act::Target(n) => {
                Answer::ChooseTargets(TargetChoice::Targets(vec![Target::Player(seat(n))]))
            }
            Act::Back(n) => Answer::Back(n),
            Act::Undo => Answer::Undo,
            Act::Pay => Answer::PayMana(PayChoice::Auto),
        }
    }
}

/// A table whose caster has just begun to cast its spell: the clock of the tapes counts from there.
struct Table {
    handle: GameHandle,
    store: MemoryStore,
    since: Instant,
    /// What each seat hears, then what a spectator hears.
    tapes: Vec<Tape>,
}

impl Table {
    async fn announcing(seats: usize) -> Table {
        Table::casting(seats, game(seats), PACE).await
    }

    async fn casting(seats: usize, game: GameSetup, pace: Pace) -> Table {
        let store = MemoryStore::new();
        let config = GameConfig { pace, ..roomy() };
        let handle = spawn_game_with(game_id(1), game, store.clone(), config).unwrap();
        let start = Instant::now();
        let mut tapes = Vec::new();
        for n in 0..seats {
            tapes.push(Tape::listen(handle.join(seat(n)).await.unwrap(), start));
        }
        let mode = FullControlMode::Held;
        let full = ClientMessage::FullControl { mode };
        handle.send(seat(CASTER), full).await.unwrap();
        for n in 0..seats {
            handle.send(seat(n), ClientMessage::Ready).await.unwrap();
        }
        let mut table = Table {
            handle,
            store,
            since: start,
            tapes,
        };
        let cast = table.reach_the_cast().await;
        // Everybody listens anew from the moment the cast begins, a spectator among them.
        table.since = Instant::now();
        let watching = table.handle.watch().await.unwrap();
        table.tapes.push(Tape::listen(watching, table.since));
        table.settle().await;
        for tape in &table.tapes {
            tape.take();
        }
        table.handle.send(seat(CASTER), cast).await.unwrap();
        table.settle().await;
        table
    }

    /// Passes for everybody until the caster holds priority with its spell; the message that begins to cast it.
    async fn reach_the_cast(&self) -> ClientMessage {
        for _ in 0..40 {
            self.settle().await;
            let asked = self.handle.status().await.unwrap().waiting_on.unwrap();
            let (id, decision) = self.tapes[asked.index()].last_decision().unwrap();
            if let DecisionKind::Priority(options) = &decision.kind
                && asked == seat(CASTER)
                && let Some(spell) = options.castable.first()
            {
                return ClientMessage::Answer {
                    decision: id,
                    answer: Answer::Priority(PriorityAction::CastSpell(*spell)),
                };
            }
            let answer = passive(&decision);
            let reply = ClientMessage::Answer {
                decision: id,
                answer,
            };
            self.handle.send(asked, reply).await.unwrap();
        }
        panic!("the caster never held priority with its spell");
    }

    /// Lets the actor and the tapes catch up without time passing.
    async fn settle(&self) {
        for _ in 0..20 {
            tokio::task::yield_now().await;
            self.handle.status().await.unwrap();
        }
    }

    async fn until(&self, ms: u64) {
        tokio::time::sleep_until(self.since + Duration::from_millis(ms)).await;
        self.settle().await;
    }

    /// The caster answers its newest decision.
    async fn answer(&self, answer: Answer) {
        let (decision, _) = self.tapes[CASTER].last_decision().unwrap();
        let reply = ClientMessage::Answer { decision, answer };
        self.handle.send(seat(CASTER), reply).await.unwrap();
        self.settle().await;
    }

    /// The caster acts at each moment of `script`, in milliseconds since the cast began; every act is accepted.
    async fn perform(&self, script: &[(u64, Act)]) {
        for (at, act) in script {
            self.until(*at).await;
            self.answer(act.answer()).await;
            let refused = self.tapes[CASTER]
                .heard()
                .into_iter()
                .find(|(_, message)| matches!(message, ServerMessage::Error { .. }));
            assert!(refused.is_none(), "{act:?} at {at}: {refused:?}");
        }
    }

    /// What everybody but the caster heard: the other seats, then the spectator.
    fn others(&self) -> Vec<Vec<Taped>> {
        let heard = self.tapes.iter().enumerate();
        heard
            .filter(|(n, _)| *n != CASTER)
            .map(|(_, tape)| {
                let messages = tape.heard().into_iter();
                messages
                    .map(|(at, message)| (at, without_turn_time(message)))
                    .collect()
            })
            .collect()
    }

    /// The newest question of the caster: its kind, the time left on its clock and the number of its steps.
    fn question(&self) -> (&'static str, Option<u64>, usize) {
        let heard = self.tapes[CASTER].heard();
        let newest = heard.iter().rev().find_map(|(_, message)| match message {
            ServerMessage::Decision {
                decision,
                deadline_ms,
                asking,
                ..
            } => {
                let steps = asking.as_ref().map_or(0, |asking| asking.steps.len());
                Some((decision.kind.name(), *deadline_ms, steps))
            }
            _ => None,
        });
        newest.expect("the caster is asked")
    }
}

/// What a game showed by five seconds after the last act of its script.
#[derive(Debug, PartialEq)]
struct Run {
    others: Vec<Vec<Taped>>,
    log: Vec<Event>,
    hash: Option<u64>,
}

/// Plays `script`; nobody but the caster hears anything before `end`, the moment its announcement ends.
async fn play(seats: usize, script: &[(u64, Act)]) -> Run {
    let table = Table::announcing(seats).await;
    let (last, before) = script.split_last().unwrap();
    table.perform(before).await;
    table.until(last.0 - 1).await;
    let quiet = table.others();
    assert!(quiet.iter().all(Vec::is_empty), "{script:?}: {quiet:?}");
    table.perform(&[*last]).await;
    table.until(last.0 + 5_000).await;
    Run {
        others: table.others(),
        log: table.store.load(game_id(1)).await.unwrap(),
        hash: table.handle.status().await.unwrap().state_hash,
    }
}

/// The steps taken back and given again on the way to X = 1 and seat 0 as the target.
const WANDERING: [(u64, Act); 11] = [
    (1_000, Act::X(2)),
    (1_500, Act::Back(0)),
    (2_000, Act::X(1)),
    (3_000, Act::Target(1)),
    (4_000, Act::Back(1)),
    (4_500, Act::Target(0)),
    (5_000, Act::Back(2)),
    (6_000, Act::Back(0)),
    (6_100, Act::X(3)),
    (6_200, Act::Back(0)),
    (6_300, Act::X(1)),
];

#[rstest]
#[tokio::test(start_paused = true)]
async fn nobody_else_is_told_of_a_step_or_a_step_back(#[values(2, 3)] seats: usize) {
    let straight = [(1_000, Act::X(1)), (3_000, Act::Target(0))];
    let wandering = [&WANDERING[..], &[(7_000, Act::Target(0))]].concat();
    for end in [Act::Pay, Act::Undo] {
        let plain = play(seats, &[&straight[..], &[(8_000, end)]].concat()).await;
        let stepped = play(seats, &[&wandering[..], &[(8_000, end)]].concat()).await;
        assert_eq!(plain, stepped, "{end:?}");
        if matches!(end, Act::Pay) {
            assert!(plain.others.iter().all(|heard| !heard.is_empty()));
            // The comparison sees a difference when there is one: the same cast a moment later.
            let later = play(seats, &[&straight[..], &[(8_050, end)]].concat()).await;
            assert_ne!(plain.others, later.others);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_step_back_runs_on_the_clock_it_was_taken_on() {
    let table = Table::announcing(2).await;
    assert_eq!(table.question(), ("choose-number", Some(RESPONSE), 0));
    // Each question further on than any before starts its own clock.
    table.perform(&[(4_000, Act::X(1))]).await;
    assert_eq!(table.question(), ("choose-targets", Some(RESPONSE), 1));
    for (at, act, question) in [
        (6_000, Act::Back(0), ("choose-number", Some(8_000), 0)),
        (7_000, Act::X(2), ("choose-targets", Some(7_000), 1)),
        (8_000, Act::Back(1), ("choose-targets", Some(6_000), 1)),
        (9_000, Act::Back(0), ("choose-number", Some(5_000), 0)),
        (9_500, Act::X(1), ("choose-targets", Some(4_500), 1)),
    ] {
        table.perform(&[(at, act)]).await;
        assert_eq!(table.question(), question, "{act:?} at {at}");
    }
    table.perform(&[(10_000, Act::Target(0))]).await;
    let (kind, left, steps) = table.question();
    assert_eq!((kind, steps), ("pay-mana", 2));
    assert_eq!(left, Some(60_000));
}

#[tokio::test(start_paused = true)]
async fn going_back_and_forth_ends_with_the_first_clock() {
    let table = Table::announcing(2).await;
    table.perform(&[(1_000, Act::X(1))]).await;
    // The clock of the targets runs out 10 s after they were first asked.
    let back_and_forth: Vec<(u64, Act)> = (0..18)
        .map(|n: u32| {
            let act = if n.is_multiple_of(2) {
                Act::Back(0)
            } else {
                Act::X(1)
            };
            (1_500 + 500 * u64::from(n), act)
        })
        .collect();
    table.perform(&back_and_forth).await;
    table.until(1_000 + RESPONSE - 1).await;
    assert_ne!(table.question().0, "priority");
    table.until(1_000 + RESPONSE).await;
    assert_eq!(
        table.question().0,
        "priority",
        "the table took the cast back"
    );
}

#[tokio::test(start_paused = true)]
async fn going_back_to_an_earlier_pile_runs_on_its_clock() {
    // The caster is the active player, whose questions have a clock only at a table that sets one.
    let active = Some(Duration::from_millis(ACTIVE));
    let pace = Pace { active, ..PACE };
    let table = Table::casting(2, piles(), pace).await;
    table.perform(&[(1_000, Act::Pay)]).await;
    let (_, priority) = table.tapes[CASTER].last_decision().unwrap();
    table.answer(passive(&priority)).await;
    let pile = |count: usize| {
        let (_, decision) = table.tapes[CASTER].last_decision().unwrap();
        let DecisionKind::ChooseCards(options) = decision.kind else {
            panic!("no pile is asked: {}", decision.kind.name());
        };
        Answer::ChooseCards(CardsChoice(options.from[..count].to_vec()))
    };
    table.until(2_000).await;
    let (kind, first, steps) = table.question();
    assert_eq!((kind, steps), ("choose-cards", 0));
    assert_eq!(first, Some(ACTIVE));
    table.answer(pile(2)).await;
    let (_, whole, steps) = table.question();
    assert_eq!(steps, 1);
    let whole = whole.unwrap();
    for (at, answer, steps) in [(1, None, 0), (2, Some(3), 1), (3, None, 0), (4, Some(1), 1)] {
        table.until(2_000 + at * 1_000).await;
        table.answer(answer.map_or(Answer::Back(0), &pile)).await;
        let left = Some(whole - at * 1_000);
        assert_eq!(
            table.question(),
            ("choose-cards", left, steps),
            "second {at}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_reconnect_tells_the_steps_to_their_seat_alone() {
    let mut table = Table::announcing(3).await;
    table
        .perform(&[
            (1_000, Act::X(2)),
            (2_000, Act::Target(2)),
            (3_000, Act::Back(1)),
        ])
        .await;
    for n in 0..3 {
        let inbox = table.handle.join(seat(n)).await.unwrap();
        table.tapes[n] = Tape::listen(inbox, table.since);
    }
    let watching = table.handle.watch().await.unwrap();
    table.tapes.push(Tape::listen(watching, table.since));
    table.settle().await;
    let mut lists = Vec::new();
    for (n, tape) in table.tapes.iter().enumerate() {
        let heard = tape.heard();
        lists.extend(heard.iter().filter_map(|(_, message)| match message {
            ServerMessage::Deciding { seats } => Some(seats.clone()),
            _ => None,
        }));
        let steps: Vec<_> = heard
            .iter()
            .filter_map(|(_, message)| match message {
                ServerMessage::Decision { asking, .. } => asking.as_ref(),
                _ => None,
            })
            .flat_map(|asking| asking.steps.clone())
            .collect();
        if n == CASTER {
            assert_eq!(steps.len(), 1, "{steps:?}");
            assert_eq!(
                (steps[0].back, &steps[0].chose),
                (Some(0), &StepChoice::X(2))
            );
        } else {
            let sent = serde_json::to_string(&heard.iter().map(|(_, m)| m).collect::<Vec<_>>());
            assert!(!sent.unwrap().contains("\"steps\""), "seat {n}");
        }
    }
    // The table is told that the caster acts or passes, never which question it is at.
    assert!(lists.len() >= 4, "{lists:?}");
    for list in lists {
        let told: Vec<(PlayerId, DecisionName)> =
            list.iter().map(|entry| (entry.seat, entry.kind)).collect();
        assert_eq!(told, [(seat(CASTER), DecisionName::Priority)]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_step_back_of_another_seat_is_refused_to_that_seat_alone() {
    let table = Table::announcing(3).await;
    table.perform(&[(1_000, Act::X(1))]).await;
    let (decision, _) = table.tapes[CASTER].last_decision().unwrap();
    let own = table.tapes[CASTER].heard();
    let answer = Answer::Back(0);
    let reply = ClientMessage::Answer { decision, answer };
    table.handle.send(seat(0), reply).await.unwrap();
    table.settle().await;
    let others = table.others();
    assert!(
        matches!(&others[0][..], [(_, ServerMessage::Error { .. })]),
        "{others:?}"
    );
    assert!(others[1..].iter().all(Vec::is_empty), "{others:?}");
    assert_eq!(table.tapes[CASTER].heard(), own);
}
