//! Goal: a player other than the controller looks at the top cards of a library and puts them back in the order that player
//! chooses (the second sentence of Tahngarth's Glare; CR 401.4): each library is ordered by the one who looked, only they
//! learn the cards, a short or empty library asks no needless question, and a target that left fizzles the spell.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Event;
use mtg_engine::choose::OrderChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{forest, island};
use mtg_testkit::{Driver, ScriptError};
use rstest::rstest;

use crate::common::cle_cards::{cle_answer, cle_card, cle_table};
use crate::common::pid;

/// The top three cards of the library of `seat`, top first.
fn top(driver: &Driver, seat: usize) -> Vec<ObjectId> {
    driver
        .state()
        .zone(Zone::Library(pid(seat)))
        .iter()
        .rev()
        .take(3)
        .copied()
        .collect()
}

/// Casts the Glare at `foe` and turns every order asked upside down; returns who was asked, in order.
fn glare(driver: &mut Driver, foe: usize) -> Result<Vec<PlayerId>, ScriptError> {
    let target = driver.target_player(foe);
    driver.cast_at("Tahngarth's Glare", &[target])?;
    let mut asked = Vec::new();
    for _ in 0..40 {
        let decision = driver.decision()?.clone();
        match decision.kind {
            DecisionKind::OrderCards(options) => {
                asked.push(decision.player);
                let turned = options.cards.iter().rev().copied().collect();
                driver.answer(Answer::OrderCards(OrderChoice(turned)))?;
            }
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => return Ok(asked),
            _ => {
                cle_answer(driver)?;
            }
        }
    }
    panic!("the Glare does not resolve");
}

#[rstest]
#[case::full(20, 20)]
#[case::two_left(2, 20)]
#[case::one_left(1, 20)]
#[case::none_left(0, 20)]
#[case::their_last_two(20, 2)]
fn cle_each_orders_the_library_they_looked_at(
    #[values(2, 4)] seats: usize,
    #[case] mine: usize,
    #[case] theirs: usize,
) -> Result<(), ScriptError> {
    let foe = seats - 1;
    let scenario = cle_table(seats, 1, vec![cle_card("tahngarths_glare")])
        .library(0, (0..mine).map(|_| forest()))
        .library(foe, (0..theirs).map(|_| island()));
    let mut driver = Driver::from_scenario(scenario)?;
    let (ours, foes) = (top(&driver, 0), top(&driver, foe));
    let asked = glare(&mut driver, foe)?;
    let mut expected = Vec::new();
    if theirs > 1 {
        expected.push(pid(0));
    }
    if mine > 1 {
        expected.push(pid(foe));
    }
    assert_eq!(asked, expected);
    let turned = |cards: Vec<ObjectId>| cards.into_iter().rev().collect::<Vec<_>>();
    assert_eq!(top(&driver, 0), turned(ours));
    assert_eq!(top(&driver, foe), turned(foes));
    let lookers: Vec<PlayerId> = driver
        .engine()
        .events()
        .iter()
        .filter_map(|event| match event {
            Event::LibraryLooked(looked) => Some(looked.player),
            _ => None,
        })
        .collect();
    let mut wanted = vec![pid(0)];
    if mine > 0 {
        wanted.push(pid(foe));
    }
    assert_eq!(lookers, wanted);
    Ok(())
}
