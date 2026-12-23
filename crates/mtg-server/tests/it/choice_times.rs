//! Goal: only an answer that a person gave to a question they were shown on an unbroken connection is timed, in the
//! bucket of its wait and under its kind and device; an announced spell counts once as finished, cancelled or taken back
//! with its questions; and bots, clocks, auto-passes, yields, refused and unsaved answers and games that are not timed
//! count nothing.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::time::Duration;

use common::{Client, FlakyStore, game_id, roomy, windowed};
use mtg_db::choice_times::bucket_of;
use mtg_db::{Device, FlowOutcome};
use mtg_engine::decision::{DecisionKind, PayChoice, PriorityAction};
use mtg_engine::{Answer, Decision};
use mtg_protocol::{ClientMessage, DecisionId, ServerMessage, YieldUntil};
use mtg_server::choice_times::{ChoiceCounts, Tally};
use mtg_server::{GameConfig, GameHandle, Pace, spawn_game_with};
use mtg_testkit::cards::{bear, forest};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;
use tokio::time::advance;

const SECOND: Duration = Duration::from_secs(1);

/// A table where seat 0 holds Grizzly Bears over two ready Forests and seat 1 holds nothing.
struct Table {
    handle: GameHandle,
    store: FlakyStore,
    clients: Vec<Client>,
    asked: [Option<(DecisionId, Decision)>; 2],
    counts: ChoiceCounts,
}

impl Table {
    async fn new(config: GameConfig) -> Table {
        let setup = Scenario::new(2)
            .hand(0, [bear()])
            .battlefield(0, [ready(forest()), ready(forest())])
            .setup()
            .unwrap();
        let store = FlakyStore::new();
        let handle = spawn_game_with(game_id(1), setup, store.clone(), config).unwrap();
        let counts = ChoiceCounts::default();
        handle.time_choices(counts.clone()).await;
        let clients = vec![
            Client::join(&handle, 0).await,
            Client::join(&handle, 1).await,
        ];
        let mut table = Table {
            handle,
            store,
            clients,
            asked: [None, None],
            counts,
        };
        table.say(0, ClientMessage::Ready).await;
        table.say(1, ClientMessage::Ready).await;
        table
    }

    async fn say(&mut self, seat: usize, message: ClientMessage) {
        self.clients[seat].say(&self.handle, message).await;
        self.hear().await;
    }

    async fn hear(&mut self) {
        self.handle.status().await.unwrap();
        for (client, asked) in self.clients.iter_mut().zip(&mut self.asked) {
            for message in client.drain() {
                if let ServerMessage::Decision { id, decision, .. } = message {
                    *asked = Some((id, decision));
                }
            }
        }
    }

    async fn answer(&mut self, seat: usize, answer: Answer) {
        let (decision, _) = self.asked[seat].clone().expect("the seat is asked");
        self.say(seat, ClientMessage::Answer { decision, answer })
            .await;
    }

    async fn pass(&mut self, seat: usize) {
        self.answer(seat, Answer::Priority(PriorityAction::Pass))
            .await;
    }

    /// Seat 0 presses its bear, which asks for the payment.
    async fn press(&mut self) {
        let Some((_, decision)) = &self.asked[0] else {
            panic!("seat 0 is asked");
        };
        let DecisionKind::Priority(options) = &decision.kind else {
            panic!("seat 0 has priority: {decision:?}");
        };
        let bear = options.castable[0];
        self.answer(0, Answer::Priority(PriorityAction::CastSpell(bear)))
            .await;
        assert!(matches!(
            self.asked[0],
            Some((
                _,
                Decision {
                    kind: DecisionKind::PayMana(_),
                    ..
                }
            ))
        ));
    }

    async fn rejoin(&mut self, seat: usize, leave: bool) {
        if leave {
            let id = self.clients[seat].seat;
            self.handle.leave(id).await;
        }
        self.clients[seat] = Client::join(&self.handle, seat).await;
        self.hear().await;
    }
}

/// Kind, device, bucket and count of each sum of answers.
fn choices(tally: &Tally) -> Vec<(&'static str, Device, usize, u64)> {
    tally
        .choices
        .iter()
        .map(|(key, count)| (key.kind, key.device, key.bucket, *count))
        .collect()
}

/// Questions, bucket, outcome and count of each sum of flows.
fn flows(tally: &Tally) -> Vec<(u8, usize, FlowOutcome, u64)> {
    tally
        .flows
        .iter()
        .map(|(key, count)| (key.questions, key.bucket, key.outcome, *count))
        .collect()
}

#[rstest]
#[case::at_once(0)]
#[case::four_seconds(4)]
#[case::three_minutes(180)]
#[tokio::test(start_paused = true)]
async fn an_answer_counts_in_the_bucket_of_its_wait(
    #[case] seconds: u64,
    #[values(Device::Phone, Device::Larger, Device::Unknown)] device: Device,
) {
    let mut table = Table::new(roomy()).await;
    if device != Device::Unknown {
        let seat = table.clients[0].seat;
        table.handle.device(seat, device).await;
    }
    let wait = SECOND * u32::try_from(seconds).unwrap();
    advance(wait).await;
    table.pass(0).await;
    let tally = table.counts.take();
    assert_eq!(choices(&tally), [("priority", device, bucket_of(wait), 1)]);
    assert_eq!(flows(&tally), []);
    assert!(table.counts.take().is_empty(), "a sum is taken once");
}

/// What seat 0 or the table does before seat 0 passes at last.
#[derive(Debug, Clone, Copy)]
enum Before {
    ABotPlaysIt,
    TheSocketDrops,
    AnotherTabTakesOver,
}

#[rstest]
#[tokio::test(start_paused = true)]
async fn an_answer_of_a_bot_or_after_a_broken_connection_does_not_count(
    #[values(
        Before::ABotPlaysIt,
        Before::TheSocketDrops,
        Before::AnotherTabTakesOver
    )]
    before: Before,
) {
    let mut table = Table::new(roomy()).await;
    advance(SECOND).await;
    match before {
        Before::ABotPlaysIt => {
            let seat = table.clients[0].seat;
            table.handle.mark_bot(seat).await;
        }
        Before::TheSocketDrops => table.rejoin(0, true).await,
        Before::AnotherTabTakesOver => table.rejoin(0, false).await,
    }
    advance(SECOND).await;
    table.pass(0).await;
    assert!(table.counts.take().is_empty(), "{before:?}");
    // The next question reached the new connection, so its answer counts again; a bot's never does.
    advance(SECOND).await;
    table.pass(1).await;
    table.counts.take();
    table.pass(0).await;
    let counted = !table.counts.take().is_empty();
    assert_eq!(counted, !matches!(before, Before::ABotPlaysIt));
}

#[tokio::test(start_paused = true)]
async fn a_refused_and_an_unsaved_answer_count_nothing_until_the_question_is_answered() {
    let mut table = Table::new(roomy()).await;
    advance(SECOND).await;
    table.answer(0, Answer::DeclareAttackers(Vec::new())).await;
    let stale = ClientMessage::Answer {
        decision: DecisionId(9_999),
        answer: Answer::Priority(PriorityAction::Pass),
    };
    table.say(0, stale).await;
    table.store.fail(true);
    table.pass(0).await;
    assert!(table.counts.take().is_empty());
    table.store.fail(false);
    advance(SECOND * 2).await;
    table.pass(0).await;
    assert_eq!(
        choices(&table.counts.take()),
        [("priority", Device::Unknown, bucket_of(SECOND * 3), 1)],
        "the wait runs from the first time it was asked"
    );
}

#[tokio::test(start_paused = true)]
async fn passes_the_table_gives_count_nothing() {
    // The clock passes for a seat that says nothing.
    let clocked = GameConfig {
        pace: Pace {
            active: Some(SECOND * 5),
            response: Some(SECOND * 5),
            ..windowed().pace
        },
        ..roomy()
    };
    let mut table = Table::new(clocked).await;
    let before = table.handle.status().await.unwrap().events;
    tokio::time::sleep(SECOND * 30).await;
    table.hear().await;
    assert!(table.handle.status().await.unwrap().events > before);
    assert!(table.counts.take().is_empty(), "the clock answered");

    // Auto-pass and a yield pass for both seats after one pass by hand.
    let mut table = Table::new(windowed()).await;
    let until = YieldUntil::EndOfTurn;
    table.say(0, ClientMessage::Yield { until }).await;
    assert!(table.handle.status().await.unwrap().events > before);
    assert!(table.counts.take().is_empty(), "the yield answered");
}

#[tokio::test(start_paused = true)]
async fn a_game_that_is_not_timed_plays_on() {
    let setup = Scenario::new(2).setup().unwrap();
    let store = FlakyStore::new();
    let handle = spawn_game_with(game_id(2), setup, store, roomy()).unwrap();
    let (mut clients, first) = common::start_table(&handle, 2).await;
    let (decision, asked) = clients[first].decision().await;
    let answer = common::passive(&asked);
    let message = ClientMessage::Answer { decision, answer };
    common::poke(&handle, &mut clients, first, message).await;
}

/// How seat 0's announced bear ends.
#[derive(Debug, Clone, Copy)]
enum End {
    Resolves,
    PaymentCancelled,
    BackedOut,
    TakenBack,
    TakeBackDeclined,
}

#[rstest]
#[case(End::Resolves, FlowOutcome::Finished)]
#[case(End::PaymentCancelled, FlowOutcome::Cancelled)]
#[case(End::BackedOut, FlowOutcome::Cancelled)]
#[case(End::TakenBack, FlowOutcome::TakenBack)]
#[case(End::TakeBackDeclined, FlowOutcome::Finished)]
#[tokio::test(start_paused = true)]
async fn an_announced_spell_counts_once_by_how_it_ended(
    #[case] end: End,
    #[case] outcome: FlowOutcome,
) {
    let mut table = Table::new(roomy()).await;
    advance(SECOND * 20).await;
    table.press().await;
    advance(SECOND * 4).await;
    let last = match end {
        End::PaymentCancelled => Answer::PayMana(PayChoice::Cancel),
        End::BackedOut => Answer::Undo,
        _ => Answer::PayMana(PayChoice::Auto),
    };
    table.answer(0, last).await;
    advance(SECOND * 40).await;
    if let End::TakenBack | End::TakeBackDeclined = end {
        table.say(0, ClientMessage::TakeBack).await;
        let approve = matches!(end, End::TakenBack);
        table.say(1, ClientMessage::TakeBackVote { approve }).await;
    }
    // Both seats pass on: the spell resolves or the step ends, so nothing is left to take back.
    for _ in 0..2 {
        table.pass(0).await;
        table.pass(1).await;
    }
    let tally = table.counts.take();
    assert_eq!(
        flows(&tally),
        [(1, bucket_of(SECOND * 4), outcome, 1)],
        "{end:?}"
    );
    let paid = ("pay-mana", Device::Unknown, bucket_of(SECOND * 4), 1);
    assert!(choices(&tally).contains(&paid), "{end:?}: {tally:?}");
}

#[tokio::test(start_paused = true)]
async fn an_announcement_the_clock_or_a_lost_connection_ended_counts_nothing() {
    let clocked = GameConfig {
        pace: Pace {
            active: Some(SECOND * 30),
            ..Pace::MANUAL
        },
        ..roomy()
    };
    let mut table = Table::new(clocked).await;
    table.press().await;
    tokio::time::sleep(SECOND * 31).await;
    table.hear().await;
    table.pass(0).await;
    table.pass(1).await;
    assert_eq!(flows(&table.counts.take()), [], "the clock backed out");

    let mut table = Table::new(roomy()).await;
    table.press().await;
    advance(SECOND).await;
    table.rejoin(0, true).await;
    table.answer(0, Answer::PayMana(PayChoice::Auto)).await;
    for seat in [0, 1, 0, 1] {
        table.pass(seat).await;
    }
    assert_eq!(flows(&table.counts.take()), [], "the connection was lost");
}
