//! Goal: a bot answers by what its seat knows alone: at tables that differ only in what the seat cannot see (which hidden cards lie where, the coming coins and dice) it gives the same answer through whole games, it wins about half of the coin flips it calls, and the detectors of senseless plays blame it for nothing it could not foresee.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::turn::Step;
use mtg_engine::{Engine, Event};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::cards::island;
use mtg_testkit::corpus::card;
use mtg_testkit::sense::Watch;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// A bot with no answers behind it: what it says depends on the table alone.
fn says(engine: &Engine, level: Level, seat: PlayerId) -> mtg_engine::decision::Answer {
    let decision = engine.decision().unwrap().clone();
    brain(level, 3, seat, false).choose(&decision, Some(engine))
}

/// A deck for each of `seats`, others for each `seed`.
fn decks(seats: usize, seed: u64) -> Vec<Duel> {
    let first = usize::try_from(seed).unwrap() * 3;
    (0..seats)
        .map(|seat| Duel::ALL[(first + seat) % Duel::ALL.len()])
        .collect()
}

#[rstest]
fn an_answer_depends_on_nothing_the_seat_cannot_see(
    #[values(Level::Easy, Level::Normal)] level: Level,
    #[values(2, 4)] seats: usize,
    #[values(1, 2, 3, 4)] seed: u64,
) {
    let setup = duel_setup(&decks(seats, seed), seed, HouseRules::default()).unwrap();
    let mut table = Engine::new(setup).unwrap();
    for asked in 0..400u64 {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        let answer = says(&table, level, decision.player);
        for world in 0..3 {
            let mut other = table.clone();
            other.redeal(decision.player, asked * 3 + world);
            let there = says(&other, level, decision.player);
            assert_eq!(answer, there, "{level:?} at answer {asked} to {decision:?}");
        }
        apply_answer(&mut table, &decision, answer).unwrap();
    }
}

/// The slips of a game read beside it at tables that differ from it in what the seats cannot see.
#[rstest]
fn a_play_is_judged_by_nothing_its_seat_cannot_see(
    #[values(2, 4)] seats: usize,
    #[values(1, 2, 3, 4)] seed: u64,
) {
    let mut table =
        Engine::new(duel_setup(&decks(seats, seed), seed, HouseRules::default()).unwrap()).unwrap();
    let mut bots: Vec<_> = (0..seats)
        .map(|seat| brain(Level::Easy, seed, pid(seat), false))
        .collect();
    let (mut here, mut there) = (Watch::default(), Watch::default());
    for asked in 0..1200 {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose(&decision, Some(&table));
        let mut other = table.clone();
        other.redeal(decision.player, asked);
        here.answered(&table, &decision, &answer);
        there.answered(&other, &decision, &answer);
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    let told = |watch: &Watch| format!("{:#?}", watch.findings());
    assert!(
        !here.findings().is_empty(),
        "nothing was noted in this game"
    );
    assert_eq!(told(&here), told(&there));
}

/// Okaun flips "until you lose a flip" at each combat: a caller who knows nothing of the coin wins one of two.
#[rstest]
fn a_bot_wins_half_of_the_flips_it_calls(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
) {
    let (mut won, mut flips) = (0, 0);
    for seed in 0..60 {
        let mut table = Scenario::new(2)
            .seed(seed)
            .at(5, 0, Step::Main1)
            .battlefield(0, [ready(card("Okaun, Eye of Chaos").unwrap())])
            .library(0, (0..20).map(|_| island()))
            .library(1, (0..20).map(|_| island()))
            .build()
            .unwrap();
        let mut bots = [0, 1].map(|seat| brain(level, seed, pid(seat), false));
        for _ in 0..200 {
            let Some(decision) = table.decision().cloned() else {
                break;
            };
            if table.state().turn().number() != 5 {
                break;
            }
            let answer = bots[decision.player.index()].choose(&decision, Some(&table));
            apply_answer(&mut table, &decision, answer).unwrap();
        }
        for event in table.events() {
            if let Event::CoinFlipped { won: this, .. } = event {
                flips += 1;
                won += u32::from(*this);
            }
        }
    }
    // Sixty losses end the sixty runs; three deviations of the wins before them are 33.
    assert!(flips >= 60, "{flips} flips");
    assert!(
        (27..=93).contains(&won),
        "{level:?} won {won} of {flips} flips"
    );
}
