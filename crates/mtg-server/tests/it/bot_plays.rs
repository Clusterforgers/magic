//! Goal: a bot waits once for a play, however many questions the play asks it before anybody sees it: the table hears of
//! a spell without a target, with one and with several after the same wait, and never sooner than that wait. An Easy bot,
//! which taps its lands one by one, waits once for a spell too, whatever the spell costs.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use mtg_engine::turn::Step;
use mtg_engine::{Event, GameSetup};
use mtg_protocol::{ClientMessage, EventView, ServerMessage};
use mtg_server::bots::{BotLevel, BotPace, BotSeat, Thinkers, spawn_bot_seat};
use mtg_server::registry::Removal;
use mtg_server::{MemoryStore, spawn_game_with};
use mtg_testkit::cards::{forest, free_creature, mountain};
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

/// A table whose seats beside the first are Easy bots, with spells of every cost from one to five.
fn easy_table(seats: usize, seed: u64) -> GameSetup {
    const SPELLS: [&str; 6] = [
        "Llanowar Elves",
        "Grizzly Bears",
        "Goblin Chieftain",
        "Lightning Bolt",
        "Acidic Slime",
        "Giant Growth",
    ];
    let library = || {
        (0..60).map(|at| match at % 5 {
            0 | 2 => forest(),
            1 => mountain(),
            _ => card(SPELLS[(at * 7 / 5 + at) % SPELLS.len()]).unwrap(),
        })
    };
    let mut scenario = Scenario::new(seats).seed(seed);
    for seat in 0..seats {
        let lands = (0..6).map(|at| ready(if at % 2 == 0 { forest() } else { mountain() }));
        scenario = scenario.library(seat, library()).battlefield(seat, lands);
    }
    scenario.setup().unwrap()
}

/// What a person at a table of Easy bots waits for, on a paused clock.
#[derive(Debug, Default)]
struct Waited {
    /// The spells the bots paid for with mana made by hand.
    spells: u32,
    /// The waits of half a bot's delay or more between the first tap for a spell and the spell.
    within: u32,
    /// The turns played.
    turns: u32,
    /// How long the table took for them.
    time: Duration,
}

/// Plays `turns` turns of a table of `seats` with Easy bots across from a person who passes.
async fn waited(seats: usize, seed: u64, turns: u32) -> Waited {
    let store = MemoryStore::new();
    let handle = spawn_game_with(game_id(1), easy_table(seats, seed), store, windowed()).unwrap();
    let inbox = handle.join(seat(0)).await.unwrap();
    let person = Tape::play(
        inbox,
        Instant::now(),
        handle.clone(),
        seat(0),
        vec![Duration::ZERO],
        passive,
    );
    let (_alive, removed) = watch::channel(Removal::Dropped);
    for at in 1..seats {
        let pace = BotPace {
            delay: DELAY,
            thinkers: Thinkers::new(2),
        };
        let bot = BotSeat {
            seat: seat(at),
            level: BotLevel::Easy,
        };
        spawn_bot_seat(handle.clone(), bot, seed, pace, removed.clone());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    handle.send(seat(0), ClientMessage::Ready).await.unwrap();
    let begun = |heard: &[(Duration, ServerMessage)]| {
        let turns = heard.iter().flat_map(|(_, message)| public(message));
        turns
            .filter(|event| matches!(event, Event::TurnBegan { .. }))
            .count()
    };
    timed(async {
        while begun(&person.heard()) < turns as usize {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
    .await;
    let heard = person.heard();
    person.stop();
    let mut found = Waited {
        turns,
        ..Waited::default()
    };
    // When lands were tapped with nothing after them so far, and the waits since the first of them.
    let mut tapped = None;
    let mut waits = 0;
    for (at, message) in heard {
        let events: Vec<_> = public(&message).collect();
        let Some(first) = events.first() else {
            continue;
        };
        let goes_on = matches!(
            first,
            Event::PermanentTapped { .. } | Event::SpellCast { .. }
        );
        match tapped {
            Some(before) if goes_on => {
                waits += u32::from(at.saturating_sub(before) >= DELAY / 2);
                if matches!(first, Event::SpellCast { .. }) {
                    found.spells += 1;
                    found.within += waits;
                }
            }
            _ => waits = 0,
        }
        let for_mana = |event: &&Event| {
            matches!(
                event,
                Event::PermanentTapped { .. }
                    | Event::ManaAdded { .. }
                    | Event::ManaAbilityActivated { .. }
            )
        };
        tapped = events.iter().all(for_mana).then_some(at);
        found.time = at;
    }
    found
}

/// The public events `message` brings.
fn public(message: &ServerMessage) -> impl Iterator<Item = &Event> {
    let events = match message {
        ServerMessage::Events(batch) => batch.events.as_slice(),
        _ => &[],
    };
    events.iter().filter_map(|event| match event {
        EventView::Public(event) => Some(event),
        EventView::Hidden(_) => None,
    })
}

#[rstest]
#[case::a_duel(2, 24)]
#[case::four_seats(4, 24)]
#[tokio::test(start_paused = true)]
async fn an_easy_bot_waits_once_for_a_spell_however_many_lands_it_taps(
    #[case] seats: usize,
    #[case] turns: u32,
) {
    let mut all = Waited::default();
    for seed in 1..=4 {
        let one = waited(seats, seed, turns).await;
        all.spells += one.spells;
        all.within += one.within;
        all.turns += one.turns;
        all.time += one.time;
    }
    println!("{seats} seats: {all:?}");
    assert!(all.spells >= 10, "the bots cast spells: {all:?}");
    assert_eq!(all.within, 0, "nobody waits between two taps: {all:?}");
}
