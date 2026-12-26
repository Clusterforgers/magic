//! Goal: a search made for each of several permanents never offers a card found for an earlier one (Clarion Ultimatum),
//! with all five of one name, some of one name and fewer than five of them, at tables of two and three seats.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_testkit::cards::bear;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_answer, cle_card};
use mtg_engine::turn::Step;
use mtg_testkit::Scenario;
use mtg_testkit::cards::{forest, island, mountain, plains};

#[rstest]
#[case::five_bears(5, 3)]
#[case::two_bears(2, 4)]
#[case::three_bears(3, 3)]
fn cle6_a_card_found_is_not_offered_again(
    #[case] bears: usize,
    #[case] in_library: usize,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let lands = [
        plains(),
        plains(),
        forest(),
        island(),
        island(),
        forest(),
        plains(),
    ];
    let scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .hand(0, [cle_card("clarion_ultimatum")])
        .battlefield(0, lands.into_iter().map(ready))
        .battlefield(0, (0..bears).map(|_| ready(bear())))
        .library(
            0,
            (0..in_library)
                .map(|_| bear())
                .chain((0..6).map(|_| mountain())),
        );
    let scenario = (1..seats).fold(scenario, |scenario, seat| {
        scenario.library(seat, (0..6).map(|_| mountain()))
    });
    let mut driver = Driver::from_scenario(scenario)?;
    let name = "Grizzly Bears";
    let mine = cle_all(&driver, name);
    driver.begin_cast("Clarion Ultimatum")?;
    let mut found = BTreeSet::new();
    for _ in 0..80 {
        match driver.decision()?.kind.clone() {
            DecisionKind::Priority(_)
                if driver.state().stack().is_empty() && driver.state().resolving().is_none() =>
            {
                break;
            }
            DecisionKind::ChooseCards(options) if options.min == options.max && options.max > 1 => {
                let rest = options.from.iter().copied().filter(|id| !mine.contains(id));
                let chosen = mine.iter().copied().chain(rest).take(options.max as usize);
                driver.answer(Answer::ChooseCards(CardsChoice(chosen.collect())))?;
            }
            DecisionKind::ChooseCards(options) => {
                assert!(
                    options.from.iter().all(|id| !found.contains(id)),
                    "offered again"
                );
                let bear = options.from.iter().copied().find(|id| {
                    driver
                        .state()
                        .object(*id)
                        .is_some_and(|object| object.card().name == name)
                });
                found.extend(bear);
                driver.answer(Answer::ChooseCards(CardsChoice(bear.into_iter().collect())))?;
            }
            _ => cle_answer(&mut driver)?,
        }
    }
    let expected = bears.min(in_library);
    assert_eq!(found.len(), expected);
    assert_eq!(cle_all(&driver, name).len(), bears + expected);
    Ok(())
}
