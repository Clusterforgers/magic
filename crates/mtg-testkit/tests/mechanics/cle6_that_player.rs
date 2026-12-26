//! Goal: "that player" of a trigger that watches its creature leave is the player the other ability chose, also while
//! that ability is still on the stack (rulings of Laquatus's Champion), at tables of two and three seats and with two of
//! the creatures at once.
#![allow(clippy::unwrap_used)]

use mtg_engine::choose::TargetChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_testkit::{Driver, ScriptError};
use rstest::rstest;

use crate::common::cle_cards::{
    cle_all, cle_announce, cle_answer, cle_card, cle_life, cle_settle, cle_table,
};

/// Plays until the enters trigger of a creature just cast is on the stack, aimed at `seat`.
fn aim(driver: &mut Driver, seat: usize) -> Result<(), ScriptError> {
    for _ in 0..60 {
        if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
            let target = driver.target_player(seat);
            driver.answer(Answer::ChooseTargets(TargetChoice::Targets(vec![target])))?;
            return Ok(());
        }
        cle_answer(driver)?;
    }
    Err(ScriptError::Stuck("the trigger".into()))
}

/// Plays until the stack holds `left` objects and a player has priority.
fn resolve_to(driver: &mut Driver, left: usize) -> Result<(), ScriptError> {
    for _ in 0..80 {
        if matches!(driver.decision()?.kind, DecisionKind::Priority(_))
            && driver.state().stack().len() == left
            && driver.state().resolving().is_none()
        {
            return Ok(());
        }
        cle_answer(driver)?;
    }
    Err(ScriptError::Stuck("the stack".into()))
}

#[rstest]
#[case::a_scourge("Soul Scourge", "soul_scourge", 3)]
#[case::a_champion("Laquatus's Champion", "laquatuss_champion", 6)]
fn cle6_that_player_is_the_target_of_the_ability_that_waits(
    #[case] name: &str,
    #[case] slug: &str,
    #[case] amount: i32,
    #[values(true, false)] in_response: bool,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let hand = vec![cle_card(slug), cle_card("murder")];
    let mut driver = Driver::from_scenario(cle_table(seats, 4, hand))?;
    let hit = seats - 1;
    driver.begin_cast(name)?;
    aim(&mut driver, hit)?;
    if !in_response {
        resolve_to(&mut driver, 0)?;
        assert_eq!(cle_life(&driver, hit), 20 - amount);
    }
    driver.begin_cast("Murder")?;
    cle_announce(&mut driver, 0, name)?;
    if in_response {
        resolve_to(&mut driver, 1)?;
        assert_eq!(cle_life(&driver, hit), 20 + amount);
    }
    cle_settle(&mut driver)?;
    assert_eq!(cle_life(&driver, hit), 20);
    assert_eq!(cle_life(&driver, 0), 20);
    assert_eq!(cle_all(&driver, name), []);
    Ok(())
}
