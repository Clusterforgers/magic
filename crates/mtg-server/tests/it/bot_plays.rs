//! Goal: a bot waits once for a play, however many questions the play asks it before anybody sees it: the table hears of
//! a spell without a target, with one and with several after the same wait, and never sooner than that wait.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use mtg_engine::turn::Step;
use mtg_engine::{Event, GameSetup};
use mtg_protocol::{ClientMessage, EventView, ServerMessage};
use mtg_server::bots::{BotLevel, BotPace, BotSeat, Thinkers, spawn_bot_seat};
use mtg_server::registry::Removal;
use mtg_server::{MemoryStore, spawn_game_with};
use mtg_testkit::cards::{free_creature, mountain};
use mtg_testkit::corpus::card;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::common::{Tape, game_id, passive, seat, timed, windowed};

/// How long the bot waits before a play the table shows.
const DELAY: Duration = Duration::from_millis(800);

/// The bot's own main phase, with `spell` in its hand, the lands for it and two creatures to aim it at.
fn setup(spell: &str) -> GameSetup {
    Scenario::new(2)
        .seed(11)
        .at(6, 1, Step::Main1)
        .library(0, vec![mountain(); 20])
        .library(1, vec![mountain(); 20])
        .battlefield(0, (0..2).map(|_| ready(free_creature("Bear", 2, 2))))
        .battlefield(1, (0..3).map(|_| ready(mountain())))
        .hand(1, [card(spell).unwrap()])
        .setup()
        .unwrap()
}

/// Whether `message` tells of a spell that was cast.
fn tells_a_cast(message: &ServerMessage) -> bool {
    let cast = |event: &EventView| matches!(event, EventView::Public(Event::SpellCast { .. }));
    matches!(message, ServerMessage::Events(batch) if batch.events.iter().any(cast))
}

#[rstest]
#[case::no_target("Dragon Fodder")]
#[case::one_target("Lightning Bolt")]
#[case::two_targets("Arc Trail")]
#[tokio::test(start_paused = true)]
async fn the_table_hears_of_a_play_after_one_wait_however_much_it_asks(#[case] spell: &str) {
    let store = MemoryStore::new();
    let handle = spawn_game_with(game_id(1), setup(spell), store, windowed()).unwrap();
    let inbox = handle.join(seat(0)).await.unwrap();
    let since = Instant::now();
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
        level: BotLevel::Normal,
    };
    spawn_bot_seat(handle.clone(), bot, 5, pace, removed);
    tokio::time::sleep(Duration::from_millis(50)).await;
    handle.send(seat(0), ClientMessage::Ready).await.unwrap();
    let begun = Instant::now().duration_since(since);
    let at = timed(async {
        loop {
            let heard = person.heard();
            if let Some((at, _)) = heard.iter().find(|(_, message)| tells_a_cast(message)) {
                return *at;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    person.stop();
    let wait = at.saturating_sub(begun);
    assert!(
        wait >= DELAY.mul_f64(0.9),
        "the play is announced: {wait:?}"
    );
    assert!(wait < DELAY.mul_f64(1.75), "and waited for once: {wait:?}");
}
