//! Goal: one `AnswerSame` stands for every equal trigger that waits, at 2 to 4 seats: the seat is asked once and the log holds an answer for each; `Answer` stands for the one that asks and leaves the rest to be asked; a refused answer keeps nothing; and Full Control gets the answers it gave.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use common::{Client, game_id, roomy};
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, Targetable};
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{Choice, Target, TargetChoice};
use mtg_engine::decision::PriorityAction;
use mtg_engine::turn::Step;
use mtg_engine::{Answer, DecisionKind, Event};
use mtg_protocol::{ClientMessage, DecisionId, ErrorCode, FullControlMode, ServerMessage};
use mtg_server::{Dwell, EventStore, GameConfig, GameHandle, MemoryStore, Pace, spawn_game_with};
use mtg_testkit::cards::{forest, gain_life};
use mtg_testkit::trigger_cards::{aimed_at, artifact_with, trigger, when};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

/// No clock and no dwell: only the windows and the answers decide who is asked.
const OFF: Pace = Pace {
    auto_pass: true,
    response: None,
    blocks: None,
    think: None,
    active: None,
    extension: None,
    relaxed: None,
    grace: std::time::Duration::ZERO,
    dwell: Dwell::OFF,
};

/// What the equal triggers of seat 1's upkeep ask.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Asks {
    MayGain,
    Target,
}

/// A table of `seats` that comes to the upkeep of seat 1, who controls `count` equal shrines.
async fn table(
    seats: usize,
    count: usize,
    asks: Asks,
    mode: FullControlMode,
) -> (GameHandle, MemoryStore, Vec<Client>) {
    let rule = match asks {
        Asks::MayGain => trigger(
            when::your_upkeep(),
            vec![Effect::May {
                who: Ref::You,
                effects: vec![gain_life(3)],
                bind: None,
            }],
        ),
        Asks::Target => aimed_at(
            trigger(when::your_upkeep(), vec![gain_life(3)]),
            Targetable::Player,
        ),
    };
    let shrine = artifact_with("Shrine", vec![rule]);
    let mut scenario = Scenario::new(seats)
        .at(2, 0, Step::End)
        .battlefield(1, (0..count).map(|_| ready(shrine.clone())));
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..5).map(|_| forest()));
    }
    let store = MemoryStore::new();
    let config = GameConfig {
        pace: OFF,
        ..roomy()
    };
    let handle =
        spawn_game_with(game_id(1), scenario.setup().unwrap(), store.clone(), config).unwrap();
    let mut clients = Vec::new();
    for seat in 0..seats {
        clients.push(Client::join(&handle, seat).await);
    }
    send(&handle, &clients[1], ClientMessage::FullControl { mode }).await;
    for client in &clients {
        send(&handle, client, ClientMessage::Ready).await;
    }
    (handle, store, clients)
}

async fn send(handle: &GameHandle, from: &Client, message: ClientMessage) {
    from.say(handle, message).await;
    handle.status().await.unwrap();
}

/// The next question to seat 1 that is not priority, which it passes, until `count` triggers have resolved: the id, how
/// many ask it and its options.
async fn question(
    handle: &GameHandle,
    (store, count): (&MemoryStore, usize),
    client: &mut Client,
) -> Option<(DecisionId, Option<u32>, DecisionKind)> {
    loop {
        let log = store.load(game_id(1)).await.unwrap();
        let done = log
            .iter()
            .filter(|event| matches!(event, Event::ResolutionEnded { .. }))
            .count();
        if done == count {
            return None;
        }
        let (decision, asking, kind) =
            client
                .drain()
                .into_iter()
                .rev()
                .find_map(|message| match message {
                    ServerMessage::Decision {
                        id,
                        decision,
                        asking,
                        ..
                    } => Some((id, asking, decision.kind)),
                    _ => None,
                })?;
        if !matches!(kind, DecisionKind::Priority(_)) {
            return Some((decision, asking.and_then(|asking| asking.same), kind));
        }
        let answer = Answer::Priority(PriorityAction::Pass);
        send(handle, client, ClientMessage::Answer { decision, answer }).await;
    }
}

/// How many choices of seat 1 the log holds.
async fn chosen(store: &MemoryStore) -> usize {
    let log = store.load(game_id(1)).await.unwrap();
    log.iter()
        .filter(|event| {
            matches!(event, Event::ChoiceMade { player, choice: Choice::YesNo(_), .. } if *player == PlayerId(1))
        })
        .count()
}

fn yes_or_bo(kind: &DecisionKind) -> Answer {
    match kind {
        DecisionKind::YesNo(_) => Answer::YesNo(mtg_engine::choose::YesNoChoice(true)),
        DecisionKind::ChooseTargets(_) => {
            Answer::ChooseTargets(TargetChoice::Targets(vec![Target::Player(PlayerId(0))]))
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[rstest]
#[tokio::test]
async fn one_answer_stands_for_every_equal_trigger(
    #[values(2, 3, 4)] seats: usize,
    #[values(2, 7)] count: usize,
    #[values(Asks::MayGain, Asks::Target)] asks: Asks,
    #[values(FullControlMode::Off, FullControlMode::Held)] mode: FullControlMode,
    #[values(true, false)] same: bool,
) {
    let (handle, store, mut clients) = table(seats, count, asks, mode).await;
    let mut asked = Vec::new();
    while let Some((decision, times, kind)) =
        question(&handle, (&store, count), &mut clients[1]).await
    {
        asked.push(times);
        let answer = yes_or_bo(&kind);
        let message = if same {
            ClientMessage::AnswerSame { decision, answer }
        } else {
            ClientMessage::Answer { decision, answer }
        };
        send(&handle, &clients[1], message).await;
        assert!(
            asked.len() <= count,
            "asked more often than there are triggers"
        );
    }
    let all: Vec<Option<u32>> = (1..=count)
        .rev()
        .map(|left| (left > 1).then(|| u32::try_from(left).unwrap()))
        .collect();
    assert_eq!(asked, if same { all[..1].to_vec() } else { all });
    if asks == Asks::MayGain {
        assert_eq!(chosen(&store).await, count, "the log holds every answer");
    }
}

#[tokio::test]
async fn a_refused_answer_keeps_nothing() {
    let count = 4;
    let (handle, store, mut clients) = table(2, count, Asks::Target, FullControlMode::Off).await;
    let (decision, times, _) = question(&handle, (&store, count), &mut clients[1])
        .await
        .unwrap();
    assert_eq!(times, Some(4));
    let nobody = Answer::ChooseTargets(TargetChoice::Targets(vec![]));
    let message = ClientMessage::AnswerSame {
        decision,
        answer: nobody,
    };
    send(&handle, &clients[1], message).await;
    assert!(clients[1].drain().iter().any(|message| matches!(
        message,
        ServerMessage::Error {
            code: ErrorCode::IllegalAnswer,
            ..
        }
    )));
    let answer = Answer::ChooseTargets(TargetChoice::Targets(vec![Target::Player(PlayerId(1))]));
    send(
        &handle,
        &clients[1],
        ClientMessage::Answer { decision, answer },
    )
    .await;
    let (_, times, _) = question(&handle, (&store, count), &mut clients[1])
        .await
        .unwrap();
    assert_eq!(times, Some(3), "the answer to the first stood for it alone");
}
