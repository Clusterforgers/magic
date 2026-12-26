//! Goal: a spell copied for each creature sacrificed as it was cast (Plumb the Forbidden): one copy per creature, none
//! without a sacrifice, and the copies still come when the spell is countered with the trigger on the stack, at tables
//! of two and three seats.
#![allow(clippy::unwrap_used)]

use mtg_core::color::Color;
use mtg_engine::choose::NumberChoice;
use mtg_engine::choose::Target;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{creature, island};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_answer, cle_card, cle_life, cle_settle, cle_table};
use crate::common::pid;

#[rstest]
#[case::none(0, false, 1)]
#[case::one(1, false, 2)]
#[case::three(3, false, 4)]
#[case::countered(2, true, 2)]
fn cle6_a_copy_for_each_creature_sacrificed(
    #[case] sacrificed: u32,
    #[case] countered: bool,
    #[case] resolved: usize,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let bears = (0..3).map(|_| ready(creature("Bear", 1, &[Color::Green], 2, 2)));
    let table = cle_table(seats, 3, vec![cle_card("plumb_the_forbidden")])
        .battlefield(0, bears)
        .battlefield(1, (0..2).map(|_| ready(island())))
        .hand(1, [card("Counterspell").unwrap()]);
    let mut driver = Driver::from_scenario(table)?;
    driver.begin_cast("Plumb the Forbidden")?;
    while !matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
        match driver.decision()?.kind {
            DecisionKind::ChooseNumber(_) => {
                driver.answer(Answer::ChooseNumber(NumberChoice::Number(sacrificed)))?;
            }
            _ => cle_answer(&mut driver)?,
        }
    }
    let left = 3 - usize::try_from(sacrificed).unwrap();
    assert_eq!(cle_all(&driver, "Bear").len(), left);
    if countered {
        let spell = *driver.state().stack().first().unwrap();
        driver.pass()?;
        driver.begin_cast("Counterspell")?;
        while !matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
            match driver.decision()?.kind {
                DecisionKind::ChooseTargets(_) => {
                    let spell = driver.state().object(spell).unwrap().reference();
                    driver.choose_targets(&[Target::Object(spell)])?;
                }
                _ => cle_answer(&mut driver)?,
            }
        }
    }
    cle_settle(&mut driver)?;
    assert_eq!(driver.state().zone(Zone::Hand(pid(0))).len(), resolved);
    assert_eq!(cle_life(&driver, 0), 20 - i32::try_from(resolved).unwrap());
    Ok(())
}
