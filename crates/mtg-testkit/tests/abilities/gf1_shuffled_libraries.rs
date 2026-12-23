//! Goal: a rule that shuffles cards into a library shuffles that library when no card goes into it (CR 701.24): a player whose graveyard gives up none of "up to three target cards", a player whose graveyard is empty, and nobody else; a player who may shuffle cards in and declines keeps their library as it is.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_engine::Event;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::turn::Step;
use mtg_testkit::cards::{forest, island, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Seat 0 casts the spell on seat 1 and chooses `chosen` cards of its graveyard.
#[rstest]
#[case::memorys_journey_none("Memory's Journey", 0)]
#[case::memorys_journey_two("Memory's Journey", 2)]
#[case::krosan_reclamation_none("Krosan Reclamation", 0)]
fn a_player_who_shuffles_in_no_card_still_shuffles(#[case] name: &str, #[case] chosen: usize) {
    let lands = || (0..2).flat_map(|_| [ready(forest()), ready(island()), ready(swamp())]);
    let mut driver = Driver::from_scenario(
        Scenario::new(3)
            .at(1, 0, Step::Main1)
            .battlefield(0, lands())
            .hand(0, [card(name).unwrap()])
            .library(1, vec![forest(); 6])
            .graveyard(1, [island(), island(), island()]),
    )
    .unwrap();
    driver.begin_cast(name).unwrap();
    driver.choose_targets(&[driver.target_player(1)]).unwrap();
    let cards = match &driver.decision().unwrap().kind {
        DecisionKind::ChooseTargets(options) => options.legal[..chosen].to_vec(),
        other => panic!("{other:?}"),
    };
    driver.choose_targets(&cards).unwrap();
    driver.answer(Answer::PayMana(PayChoice::Auto)).unwrap();
    let shuffled = resolve(&mut driver, true);
    assert_eq!(shuffled, [(pid(1), 6 + chosen)]);
}

/// Resolves the stack with `yes` to each question: the libraries shuffled, with how many cards each has then.
fn resolve(driver: &mut Driver, yes: bool) -> Vec<(PlayerId, usize)> {
    let mut events = Vec::new();
    while !driver.state().stack().is_empty() || driver.state().resolving().is_some() {
        events.extend(match driver.decision().unwrap().kind {
            DecisionKind::YesNo(_) => driver.answer(Answer::YesNo(YesNoChoice(yes))).unwrap(),
            _ => driver.answer_passively().unwrap(),
        });
    }
    let shuffles = events.iter().filter_map(|event| match event {
        Event::LibraryShuffled { player, order } => Some((*player, order.len())),
        _ => None,
    });
    shuffles.collect()
}
