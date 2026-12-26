//! Goal: a bot that reads the table plays what it kept at the end step before its own turn, at every level above Easy and
//! for a creature with flash and a tap ability alike; where it has nothing to play there the table shows no pause, and
//! the other seats are sent the same messages at the same times whether the bot holds a card it could cast or one it
//! could not.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::time::Duration;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_core::color::Color;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{GameSetup, GameState, replay};
use mtg_protocol::{ClientMessage, ServerMessage};
use mtg_server::bots::{BotLevel, BotPace, BotSeat, Thinkers, spawn_bot_seat};
use mtg_server::registry::Removal;
use mtg_server::{EventStore, MemoryStore, spawn_game_with};
use mtg_testkit::cards::{instant, island, keyworded_creature, mountain};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::common::{Tape, Taped, game_id, passive, seat, timed, windowed, without_turn_time};

/// How long the bot waits before a play the table shows.
const DELAY: Duration = Duration::from_millis(800);

/// What the bot of a game holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// A creature with flash it can pay for.
    Flash,
    /// A creature on the table that draws a card, then discards one.
    Looter,
    /// An instant that does nothing and costs nothing.
    Useless,
    /// The same instant for more mana than it has.
    Unaffordable,
}

/// A person's second main phase of turn 5, the bot in seat 1 with three Islands and what it holds.
fn setup(held: Held) -> GameSetup {
    let drake: Arc<CardDefinition> =
        keyworded_creature("Drake", 2, &[Color::Blue], 3, 3, &[Keyword::Flash]);
    let mut table: Vec<_> = (0..3).map(|_| ready(island())).collect();
    let hand = match held {
        Held::Flash => vec![drake],
        Held::Looter => {
            table.push(ready(mtg_testkit::corpus::card("Cephalid Looter").unwrap()));
            vec![island(), island()]
        }
        Held::Useless => vec![instant("Trick", 0, &[])],
        Held::Unaffordable => vec![instant("Trick", 5, &[])],
    };
    Scenario::new(2)
        .seed(11)
        .at(5, 0, Step::Main2)
        .library(0, vec![mountain(); 20])
        .library(1, vec![island(); 20])
        .battlefield(0, (0..4).map(|_| ready(mountain())))
        .battlefield(1, table)
        .hand(1, hand)
        .setup()
        .unwrap()
}

/// What the person hears until the bot's turn has begun, and the game as it stands then.
async fn until_the_bots_turn(held: Held, level: BotLevel) -> (Vec<Taped>, GameState) {
    let since = Instant::now();
    let store = MemoryStore::new();
    let handle = spawn_game_with(game_id(1), setup(held), store.clone(), windowed()).unwrap();
    let inbox = handle.join(seat(0)).await.unwrap();
    let person = Tape::play(
        inbox,
        since,
        handle.clone(),
        seat(0),
        vec![Duration::ZERO],
        passive,
    );
    let (_alive, removed) = watch::channel(Removal::Dropped);
    let pace = BotPace {
        delay: DELAY,
        thinkers: Thinkers::new(2),
    };
    let bot = BotSeat {
        seat: seat(1),
        level,
    };
    spawn_bot_seat(handle.clone(), bot, 5, pace, removed);
    tokio::time::sleep(Duration::from_millis(50)).await;
    handle.send(seat(0), ClientMessage::Ready).await.unwrap();
    let begun = |heard: &[Taped]| {
        heard.iter().position(|(_, message)| {
            matches!(message, ServerMessage::Events(batch) if batch.table.turn.active == seat(1))
        })
    };
    let heard = timed(async {
        loop {
            let heard = person.heard();
            if let Some(at) = begun(&heard) {
                return heard[..=at].to_vec();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    let state = replay(&setup(held), &store.load(game_id(1)).await.unwrap()).unwrap();
    person.stop();
    (heard, state)
}

/// When the person heard each batch.
fn arrivals(heard: &[Taped]) -> Vec<Duration> {
    heard
        .iter()
        .filter(|(_, message)| matches!(message, ServerMessage::Events(_)))
        .map(|(at, _)| *at)
        .collect()
}

#[rstest]
#[tokio::test]
async fn a_bot_plays_what_it_kept_at_the_end_step_before_its_turn(
    #[values(BotLevel::Normal, BotLevel::Hard, BotLevel::VeryHard)] level: BotLevel,
    #[values(Held::Flash, Held::Looter)] held: Held,
) {
    let (heard, state) = until_the_bots_turn(held, level).await;
    match held {
        Held::Flash => assert_eq!(state.zone(Zone::Battlefield).len(), setup_size(held) + 1),
        _ => assert_eq!(state.zone(Zone::Graveyard(seat(1))).len(), 1),
    }
    let ends = heard.iter().any(|(_, message)| {
        matches!(message, ServerMessage::Events(batch) if batch.table.turn.step == Step::End)
    });
    assert!(ends, "the table stands at the end step while the bot plays");
}

#[rstest]
#[tokio::test]
async fn an_easy_bot_keeps_its_play(#[values(Held::Flash, Held::Looter)] held: Held) {
    let (_, state) = until_the_bots_turn(held, BotLevel::Easy).await;
    assert_eq!(state.zone(Zone::Graveyard(seat(1))).len(), 0);
    assert_eq!(state.zone(Zone::Battlefield).len(), setup_size(held));
}

/// Permanents on the table as the game begins.
fn setup_size(held: Held) -> usize {
    7 + usize::from(held == Held::Looter)
}

#[rstest]
#[tokio::test]
async fn a_bot_with_nothing_to_play_there_shows_no_pause_and_nothing_of_its_hand(
    #[values(BotLevel::Easy, BotLevel::Normal, BotLevel::Hard)] level: BotLevel,
) {
    let (could, _) = until_the_bots_turn(Held::Useless, level).await;
    let (could_not, _) = until_the_bots_turn(Held::Unaffordable, level).await;
    let told = |heard: &[Taped]| -> Vec<ServerMessage> {
        heard
            .iter()
            .map(|(_, message)| without_turn_time(message.clone()))
            .collect()
    };
    assert_eq!(told(&could), told(&could_not));
    for heard in [&could, &could_not] {
        let at = arrivals(heard);
        assert!(
            at.windows(2)
                .all(|pair| pair[1].saturating_sub(pair[0]) < DELAY / 2),
            "{at:?}"
        );
    }
}
