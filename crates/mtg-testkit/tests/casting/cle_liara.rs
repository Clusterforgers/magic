//! Goal: a cost reduction for the turn by a number fixed as the ability resolves (Commander Liara Portyr; CR 608.2h):
//! spells cast from exile cost as many less as players were being attacked, a player who leaves afterwards changes
//! nothing, spells cast from the hand cost what they do, and that many cards are exiled.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::color::Color;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::creature;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_answer, cle_card, cle_lands, cle_no_blocks, cle_settle};
use crate::common::{names, pid};

/// Four seats; seat 0 attacks with Liara and two Hounds, holds a Giant and has Giants on top of its library.
fn attacked(attacks: &[(&str, usize)]) -> Result<Driver, ScriptError> {
    let giant = |name: &str| creature(name, 5, &[Color::Red], 4, 4);
    let hound = |name: &str| creature(name, 1, &[], 1, 1);
    let library = (0..8).map(|_| giant("Exile Giant")).collect::<Vec<_>>();
    let scenario = Scenario::new(4)
        .at(1, 0, Step::Main1)
        .hand(0, [giant("Hand Giant")])
        .library(0, library)
        .battlefield(0, cle_lands(2))
        .battlefield(
            0,
            [
                ready(cle_card("commander_liara_portyr")),
                ready(hound("Hound One")),
                ready(hound("Hound Two")),
            ],
        );
    let mut driver = Driver::from_scenario(scenario)?;
    driver.idle_until(1, Step::DeclareAttackers)?;
    driver.attack(attacks)?;
    cle_settle(&mut driver)?;
    Ok(driver)
}

/// What the card `name` costs seat 0 in its second main phase.
fn cost(driver: &mut Driver, name: &str) -> Result<String, ScriptError> {
    while driver.state().turn().step() != Step::Main2 {
        cle_no_blocks(driver)?;
        if driver.state().turn().step() != Step::Main2 {
            cle_answer(driver)?;
        }
    }
    driver.begin_cast(name)?;
    Ok(driver.pay_options()?.cost.to_string())
}

#[rstest]
#[case::one_player(&[("Hound One", 1), ("Hound Two", 1)], 1, "{4}{R}")]
#[case::two_players(&[("Hound One", 1), ("Hound Two", 2)], 2, "{3}{R}")]
#[case::three_players(&[("Commander Liara Portyr", 3), ("Hound One", 1), ("Hound Two", 2)], 3, "{2}{R}")]
fn cle_spells_from_exile_cost_less_for_each_player_attacked(
    #[case] attacks: &[(&str, usize)],
    #[case] exiled: usize,
    #[case] expected: &str,
    #[values(false, true)] one_leaves: bool,
) -> Result<(), ScriptError> {
    let mut driver = attacked(attacks)?;
    assert_eq!(names(driver.state(), Zone::Exile).len(), exiled);
    if one_leaves {
        driver.concede(pid(1))?;
    }
    assert_eq!(cost(&mut driver, "Exile Giant")?, expected);
    Ok(())
}

#[rstest]
fn cle_spells_from_the_hand_cost_what_they_do() -> Result<(), ScriptError> {
    let mut driver = attacked(&[("Hound One", 1), ("Hound Two", 2)])?;
    assert_eq!(cost(&mut driver, "Hand Giant")?, "{5}{R}");
    Ok(())
}
