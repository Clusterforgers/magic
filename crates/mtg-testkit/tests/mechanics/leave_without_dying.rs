//! Goal: "whenever one or more other creatures you control leave the battlefield without dying" (Dour Port-Mage) triggers once for creatures that leave together, also when they go to different zones (a commander to the command zone, CR 903.9b), and not for creatures that die.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::format::Commander;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{free_creature, instant};
use mtg_testkit::commander_cards::legend;
use mtg_testkit::corpus::card;
use mtg_testkit::trigger_cards::with_rules;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::pid;

fn spell(name: &str, effect: &str) -> Arc<CardDefinition> {
    let rules = format!(r#"{{"Spell":{{"effects":[{effect}]}}}}"#);
    with_rules(
        &instant(name, 0, &[]),
        vec![serde_json::from_str::<Ability>(&rules).unwrap()],
    )
}

/// Casts the spell and answers until the stack is empty; a commander goes to the command zone.
fn resolve(driver: &mut Driver, name: &str) -> Result<(), ScriptError> {
    driver.cast(name)?;
    for _ in 0..40 {
        match &driver.decision()?.kind {
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => return Ok(()),
            DecisionKind::Priority(_) => {
                driver.pass()?;
            }
            DecisionKind::YesNo(_) => {
                driver.answer(Answer::YesNo(YesNoChoice(true)))?;
            }
            _ => {
                driver.answer_passively()?;
            }
        }
    }
    panic!("the stack never emptied");
}

#[rstest]
#[case::returned_to_hand(r#"{"Move":{"what":{"Each":[{"Named":"Ox"}]},"to":"Hand"}}"#, false, 1)]
#[case::to_two_zones(r#"{"Move":{"what":{"Each":[{"Type":"Creature"},{"Not":{"Named":"Dour Port-Mage"}}]},"to":"Hand"}}"#, true, 1)]
#[case::they_die(r#"{"Destroy":{"what":{"Each":[{"Named":"Ox"}]}}}"#, false, 0)]
fn creatures_that_leave_together_without_dying_trigger_once(
    #[case] effect: &str,
    #[case] commanded: bool,
    #[case] draws: usize,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let scenario = Scenario::new(seats)
        .format(Arc::new(Commander))
        .commanders(0, [legend("Cmd", 0, &[], 2, 2)])
        .library(0, (0..4).map(|_| free_creature("Page", 1, 1)))
        .hand(0, [spell("Tide", effect)])
        .battlefield(
            0,
            [
                ready(card("Dour Port-Mage").unwrap()),
                ready(free_creature("Ox", 2, 2)),
                ready(free_creature("Ox", 2, 2)),
            ],
        );
    let mut driver = Driver::from_scenario(scenario)?;
    let command = Zone::Command(pid(0));
    if commanded {
        resolve(&mut driver, "Cmd")?;
        assert_eq!(driver.state().zone(command).len(), 0);
    }
    resolve(&mut driver, "Tide")?;
    assert_eq!(driver.state().zone(command).len(), 1);
    assert_eq!(4 - driver.state().zone(Zone::Library(pid(0))).len(), draws);
    Ok(())
}
