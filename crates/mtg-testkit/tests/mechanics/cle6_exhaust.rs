//! Goal: a trigger on one kind of activated ability tells the kinds apart: every exhaust ability, a mana ability too,
//! sets off "whenever you activate an exhaust ability", one that is no mana ability is what Pit Automaton copies, and
//! Herald of Anafenza answers its own outlast ability alone.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_core::color::Color;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::creature;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_answer, cle_card, cle_settle, cle_table};
use crate::common::pid;

/// The cards in the hand of seat 0.
fn hand(driver: &Driver) -> usize {
    driver.state().zone(Zone::Hand(pid(0))).len()
}

/// Loot's exhaust abilities: 3 adds mana, 4 draws three cards, 5 deals damage.
#[rstest]
#[case::a_mana_ability(3, 1)]
#[case::another(4, 4)]
fn cle6_every_exhaust_ability_counts(
    #[case] ability: usize,
    #[case] drawn: usize,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let board = [
        ready(cle_card("loot_the_pathfinder")),
        ready(cle_card("rangers_refueler")),
    ];
    let mut driver = Driver::from_scenario(cle_table(seats, 2, vec![]).battlefield(0, board))?;
    if ability == 3 {
        driver.tap_for_mana("Loot, the Pathfinder")?;
    } else {
        driver.begin_ability("Loot, the Pathfinder", ability)?;
    }
    cle_answer(&mut driver)?;
    cle_settle(&mut driver)?;
    assert_eq!(hand(&driver), drawn);
    Ok(())
}

/// Pit Automaton waits past an exhaust mana ability and copies the next exhaust ability once.
#[rstest]
#[case::at_once(false, 6)]
#[case::after_a_mana_ability(true, 6)]
fn cle6_only_an_ability_that_is_no_mana_ability_is_copied(
    #[case] mana_first: bool,
    #[case] drawn: usize,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let loot = || {
        let mut card = Arc::unwrap_or_clone(cle_card("loot_the_pathfinder"));
        card.supertypes.clear();
        ready(Arc::new(card))
    };
    let board = [loot(), loot(), ready(cle_card("pit_automaton"))];
    let mut driver = Driver::from_scenario(cle_table(seats, 3, vec![]).battlefield(0, board))?;
    driver.begin_ability("Pit Automaton", 2)?;
    cle_settle(&mut driver)?;
    if mana_first {
        driver.tap_for_mana("Loot, the Pathfinder")?;
        cle_settle(&mut driver)?;
    }
    driver.begin_ability("Loot, the Pathfinder", 4)?;
    cle_settle(&mut driver)?;
    assert_eq!(hand(&driver), drawn);
    Ok(())
}

/// A second outlast creature and another ability of the Herald make no Warrior.
#[rstest]
#[case::its_outlast("Herald of Anafenza", 0, 1)]
#[case::another_ability("Herald of Anafenza", 2, 0)]
#[case::outlast_of_another("Runner", 0, 0)]
fn cle6_an_outlast_ability_of_its_own(
    #[case] who: &str,
    #[case] ability: usize,
    #[case] warriors: usize,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let rules = |text: &str| -> Ability { serde_json::from_str(text).unwrap() };
    let healing = r#"{"Activated":{"cost":"{0}","effects":[{"GainLife":{"amount":1}}]}}"#;
    let herald = Arc::unwrap_or_clone(cle_card("herald_of_anafenza")).with_rules(rules(healing));
    let runner = Arc::unwrap_or_clone(creature("Runner", 1, &[Color::White], 1, 1))
        .with_rules(rules(r#"{"Keyword":{"Outlast":"{W}"}}"#));
    let board = [ready(Arc::new(herald)), ready(Arc::new(runner))];
    let mut driver = Driver::from_scenario(cle_table(seats, 3, vec![]).battlefield(0, board))?;
    driver.begin_ability(who, ability)?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_all(&driver, "Warrior").len(), warriors);
    Ok(())
}
