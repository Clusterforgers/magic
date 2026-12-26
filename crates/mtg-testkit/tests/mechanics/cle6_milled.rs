//! Goal: a card "milled this way" is found in the graveyard or, when an effect sent it there instead, in exile (CR
//! 701.17c), at tables of two and three seats, from a spell and from a trigger; a card "put into a graveyard this way"
//! is not found in exile.
#![allow(clippy::unwrap_used)]

use mtg_engine::choose::{CardsChoice, NumberChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_answer, cle_card, cle_count, cle_lands};
use crate::common::pid;

/// An artifact creature: what each of the cards looks for.
const FOUND: &str = "Ornithopter of Paradise";

/// Seat 0 holds the card `slug` over libraries of artifact creatures; with `exiles`, seat 1 has Rest in Peace.
fn table(seats: usize, slug: &str, exiles: bool) -> Driver {
    let thopter = || card(FOUND).unwrap();
    let scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .hand(0, [cle_card(slug)])
        .battlefield(0, cle_lands(3));
    let scenario = (0..seats).fold(scenario, |scenario, seat| {
        scenario.library(seat, (0..12).map(|_| thopter()))
    });
    let scenario = if exiles {
        scenario.battlefield(1, [ready(card("Rest in Peace").unwrap())])
    } else {
        scenario
    };
    Driver::from_scenario(scenario).unwrap()
}

/// Casts `name` with X as `x` and takes every card it may until the stack is empty.
fn play(driver: &mut Driver, name: &str, x: u32) -> Result<(), ScriptError> {
    driver.begin_cast(name)?;
    for _ in 0..60 {
        match driver.decision()?.kind.clone() {
            DecisionKind::Priority(_)
                if driver.state().stack().is_empty() && driver.state().resolving().is_none() =>
            {
                return Ok(());
            }
            DecisionKind::ChooseNumber(_) => {
                driver.answer(Answer::ChooseNumber(NumberChoice::Number(x)))?;
            }
            DecisionKind::ChooseCards(options) => {
                let most = options.from.iter().take(options.max as usize).copied();
                driver.answer(Answer::ChooseCards(CardsChoice(most.collect())))?;
            }
            _ => cle_answer(driver)?,
        }
    }
    Err(ScriptError::Stuck("the spell".into()))
}

#[rstest]
#[case::a_spell("First Contact", "first_contact", 1)]
#[case::a_trigger("Transwarp Hub", "transwarp_hub", 2)]
fn cle6_a_milled_card_is_found_where_it_went(
    #[case] name: &str,
    #[case] slug: &str,
    #[case] kept: usize,
    #[values(false, true)] exiles: bool,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, slug, exiles);
    play(&mut driver, name, 0)?;
    assert_eq!(cle_count(&driver, Zone::Hand(pid(0)), FOUND), kept);
    Ok(())
}

#[rstest]
#[case::in_the_graveyard(false, 2)]
#[case::exiled_instead(true, 0)]
fn cle6_a_card_put_into_a_graveyard_this_way_is_there(
    #[case] exiles: bool,
    #[case] each: usize,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, "dread_summons", exiles);
    play(&mut driver, "Dread Summons", 2)?;
    assert_eq!(cle_all(&driver, "Zombie").len(), each * seats);
    Ok(())
}
