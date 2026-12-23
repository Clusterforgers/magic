//! Goal: a draft that counts the cards discarded this way counts them wherever the discard put them: Into the Night draws one more than was discarded, for none, some and all of the hand, in graveyards and exiled by Rest in Peace.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{forest, island, mountain};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::fb27_reported::draft;

#[rstest]
fn into_the_night_draws_one_more_than_was_discarded(
    #[values(0, 2, 3)] discarded: usize,
    #[values(false, true)] exiled: bool,
) -> Result<(), ScriptError> {
    let me = PlayerId::from_index(0);
    let mut night = (*draft("into_the_night")).clone();
    // A resolution that fails then fails the test instead of falling back to the table.
    night.read = false;
    let mut mine: Vec<_> = (0..4).map(|_| ready(mountain())).collect();
    if exiled {
        mine.push(ready(card("Rest in Peace").unwrap()));
    }
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .hand(0, [night.into(), forest(), forest(), forest()])
            .battlefield(0, mine)
            .library(0, (0..9).map(|_| island()).collect::<Vec<_>>())
            .library(1, (0..9).map(|_| island()).collect::<Vec<_>>()),
    )?;
    driver.cast("Into the Night")?;
    for _ in 0..20 {
        let asked = driver.decision()?.clone();
        let answer = match &asked.kind {
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => break,
            DecisionKind::ChooseCards(options) => Answer::ChooseCards(CardsChoice(
                options.from.iter().copied().take(discarded).collect(),
            )),
            _ => Driver::passive_answer(&asked),
        };
        driver.answer(answer)?;
    }
    assert_eq!(
        driver.state().zone(Zone::Hand(me)).len(),
        4,
        "three cards, and one drawn beyond those that replace the discarded"
    );
    let zone = if exiled {
        Zone::Exile
    } else {
        Zone::Graveyard(me)
    };
    let gone = driver
        .state()
        .zone(zone)
        .iter()
        .filter(|id| driver.state().object(**id).unwrap().card().name == "Forest");
    assert_eq!(gone.count(), discarded);
    Ok(())
}
