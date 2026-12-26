//! Goal: a form is chosen as a permanent enters and again as it is turned face up (Aquamorph Entity), and one a coin
//! gives as it enters (Molten Sentry) is part of its copiable values: at tables of two and three seats a copy made later
//! has the form its original has, and a face-down permanent has none.
#![allow(clippy::unwrap_used)]

use mtg_core::ids::ObjectId;
use mtg_engine::characteristics::characteristics;
use mtg_engine::choose::{CardsChoice, ChoiceOption, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, ScriptError};
use rstest::rstest;

use crate::common::casting::choose_way;
use crate::common::cle_cards::{cle_all, cle_answer, cle_card, cle_settle, cle_table};

fn size(driver: &Driver, id: ObjectId) -> (i32, i32) {
    let seen = characteristics(driver.state(), id).unwrap();
    (seen.power.unwrap(), seen.toughness.unwrap())
}

/// Answers on, taking the option called `label` when it is offered, until the stack is empty.
fn settle_as(driver: &mut Driver, label: &str) -> Result<bool, ScriptError> {
    let mut asked = false;
    for _ in 0..60 {
        match driver.decision()?.kind.clone() {
            DecisionKind::ChooseOption(options) => {
                let is =
                    |option: &ChoiceOption| matches!(option, ChoiceOption::Label(l) if l == label);
                let at = options.options.iter().position(is).unwrap();
                driver.answer(Answer::ChooseOption(OptionChoice(at)))?;
                asked = true;
            }
            DecisionKind::Priority(_)
                if driver.state().stack().is_empty() && driver.state().resolving().is_none() =>
            {
                return Ok(asked);
            }
            _ => cle_answer(driver)?,
        }
    }
    Err(ScriptError::Stuck("the form".into()))
}

/// The one creature of seat 0 that is no land.
fn entity(driver: &Driver) -> ObjectId {
    let state = driver.state();
    let mut field = state.zone(Zone::Battlefield).iter().copied();
    field
        .find(|id| characteristics(state, *id).unwrap().power.is_some())
        .unwrap()
}

#[rstest]
fn cle6_a_form_is_chosen_either_way(
    #[values(true, false)] face_down: bool,
    #[values(("5/1", (5, 1)), ("1/5", (1, 5)))] form: (&str, (i32, i32)),
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let table = cle_table(seats, 3, vec![cle_card("aquamorph_entity")]);
    let mut driver = Driver::from_scenario(table)?;
    driver.begin_cast("Aquamorph Entity")?;
    choose_way(
        &mut driver,
        if face_down { "Cast face down" } else { "Cast" },
    )?;
    if face_down {
        cle_answer(&mut driver)?;
        cle_settle(&mut driver)?;
        let id = entity(&driver);
        assert_eq!(size(&driver, id), (2, 2));
        driver.answer(Answer::Priority(PriorityAction::TurnFaceUp(id)))?;
    }
    assert!(settle_as(&mut driver, form.0)?);
    assert_eq!(size(&driver, entity(&driver)), form.1);
    Ok(())
}

/// Whatever the coin says, a creature that becomes a copy of the Sentry later has its size and keyword.
#[rstest]
fn cle6_a_form_of_a_coin_is_copied(
    #[values(1, 2, 3, 4, 5, 6)] seed: u64,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let hand = vec![cle_card("molten_sentry"), card("Cytoshape").unwrap()];
    let table = cle_table(seats, 5, hand).seed(seed).battlefield(
        1,
        [mtg_testkit::ready(mtg_testkit::cards::free_creature(
            "Bear", 2, 2,
        ))],
    );
    let mut driver = Driver::from_scenario(table)?;
    driver.begin_cast("Molten Sentry")?;
    cle_answer(&mut driver)?;
    cle_settle(&mut driver)?;
    let sentry = driver.id_of("Molten Sentry")?;
    let made = size(&driver, sentry);
    assert!([(5, 2), (2, 5)].contains(&made), "{made:?}");
    // Cytoshape: the Bear becomes a copy of the Sentry and flips no coin.
    driver.begin_cast("Cytoshape")?;
    for _ in 0..40 {
        match driver.decision()?.kind.clone() {
            DecisionKind::ChooseTargets(_) => {
                let bear = driver.target_named("Bear")?;
                driver.choose_targets(&[bear])?;
            }
            DecisionKind::ChooseCards(_) => {
                driver.answer(Answer::ChooseCards(CardsChoice(vec![sentry])))?;
            }
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => break,
            _ => cle_answer(&mut driver)?,
        }
    }
    let copies = cle_all(&driver, "Molten Sentry");
    let sizes: Vec<_> = copies.iter().map(|id| size(&driver, *id)).collect();
    assert_eq!(sizes, [made, made]);
    Ok(())
}
