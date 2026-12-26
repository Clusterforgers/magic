//! Goal: an ability that can't be copied (Gogo, Master of Mimicry) copies others and is itself copied by nothing: at
//! tables of two and three seats another ability is copied X times and its own ability targeted by a second Gogo resolves
//! once.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::NumberChoice;
use mtg_engine::choose::Target;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_testkit::cards::creature;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_answer, cle_card, cle_life, cle_settle, cle_table};

const GOGO: &str = "Gogo, Master of Mimicry";

/// A creature with "{0}: You gain 1 life."
fn healer() -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(
        r#"{"Activated":{"cost":"{0}","effects":[{"GainLife":{"amount":1}}]}}"#,
    )
    .unwrap();
    Arc::new(Arc::unwrap_or_clone(creature("Healer", 0, &[Color::White], 1, 1)).with_rules(rules))
}

/// Activates a Gogo for X as `x` at the ability `at` on the stack and leaves its ability there.
fn mimic(driver: &mut Driver, x: u32, at: ObjectId) -> Result<ObjectId, ScriptError> {
    let before = driver.state().stack().len();
    driver.begin_activation(GOGO)?;
    for _ in 0..20 {
        match driver.decision()?.kind.clone() {
            DecisionKind::ChooseNumber(_) => {
                driver.answer(Answer::ChooseNumber(NumberChoice::Number(x)))?;
            }
            DecisionKind::ChooseTargets(_) => {
                let at = driver.state().object(at).unwrap().reference();
                driver.choose_targets(&[Target::Object(at)])?;
            }
            DecisionKind::Priority(_) if driver.state().stack().len() > before => {
                return Ok(*driver.state().stack().last().unwrap());
            }
            _ => cle_answer(driver)?,
        }
    }
    Err(ScriptError::Stuck("the ability".into()))
}

#[rstest]
#[case::once(1, 2)]
#[case::three_times(3, 4)]
fn cle6_another_ability_is_copied(
    #[case] x: u32,
    #[case] gained: i32,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let board = [ready(cle_card("gogo_master_of_mimicry")), ready(healer())];
    let mut driver = Driver::from_scenario(cle_table(seats, 3, vec![]).battlefield(0, board))?;
    driver.begin_activation("Healer")?;
    while !matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
        cle_answer(&mut driver)?;
    }
    let heal = *driver.state().stack().last().unwrap();
    mimic(&mut driver, x, heal)?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_life(&driver, 0), 20 + gained);
    Ok(())
}

/// The second Gogo's ability finds the first's on the stack and copies nothing: the first still copies once for its X.
#[rstest]
fn cle6_its_own_ability_is_not_copied(#[values(2, 3)] seats: usize) -> Result<(), ScriptError> {
    let gogo = || {
        let mut card = Arc::unwrap_or_clone(cle_card("gogo_master_of_mimicry"));
        card.supertypes.clear();
        ready(Arc::new(card))
    };
    let board = [gogo(), gogo(), ready(healer())];
    let mut driver = Driver::from_scenario(cle_table(seats, 3, vec![]).battlefield(0, board))?;
    driver.begin_activation("Healer")?;
    while !matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
        cle_answer(&mut driver)?;
    }
    let heal = *driver.state().stack().last().unwrap();
    let first = mimic(&mut driver, 2, heal)?;
    mimic(&mut driver, 3, first)?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_life(&driver, 0), 23);
    Ok(())
}
