//! Goal: mana spent as though it were of any color for the abilities a permanent has from others alone (Drana and
//! Linvala, Scheming Fence): the lent ability is paid with lands of the wrong color, one of its own is not, and it ends
//! when the creature that lends it leaves, at tables of two and three seats.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::color::Color;
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_testkit::cards::{creature, island};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_answer, cle_card, cle_life, cle_settle};

const HEAL: &str = r#"{"Activated":{"cost":"{G}","effects":[{"GainLife":{"amount":1}}]}}"#;

fn healing(card: Arc<CardDefinition>) -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(HEAL).unwrap();
    Arc::new(Arc::unwrap_or_clone(card).with_rules(rules))
}

fn healer() -> Arc<CardDefinition> {
    healing(creature("Healer", 0, &[Color::Green], 1, 1))
}

/// Seat 0 with four Islands and Drana and Linvala, which has the healing ability itself when `own`; seat 1 has a Healer
/// when `lent`.
fn table(seats: usize, own: bool, lent: bool) -> Result<Driver, ScriptError> {
    let drana = cle_card("drana_and_linvala");
    let drana = if own { healing(drana) } else { drana };
    let mut scenario = Scenario::new(seats)
        .battlefield(0, (0..4).map(|_| ready(island())))
        .battlefield(0, [ready(drana)]);
    if lent {
        scenario = scenario.battlefield(1, [ready(healer())]);
    }
    Driver::from_scenario(scenario)
}

#[rstest]
#[case::lent(false, true, 1)]
#[case::own(true, false, 0)]
#[case::both(true, true, 1)]
fn cle6_only_a_lent_ability_takes_any_color(
    #[case] own: bool,
    #[case] lent: bool,
    #[case] offered: usize,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, own, lent)?;
    let name = "Drana and Linvala";
    assert_eq!(driver.offered_abilities(name)?.len(), offered);
    if lent {
        driver.begin_activation(name)?;
        cle_answer(&mut driver)?;
        cle_settle(&mut driver)?;
        assert_eq!(cle_life(&driver, 0), 21);
        let healer = driver.id_of("Healer")?;
        driver.manual(ManualAction::Move {
            object: healer,
            to: ManualZone::Graveyard,
        })?;
        assert_eq!(driver.offered_abilities(name)?.len(), 0);
    }
    Ok(())
}
