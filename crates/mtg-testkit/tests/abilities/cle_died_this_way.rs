//! Goal: "dies this way" and "died this way" count what the resolving effect destroyed and put into a graveyard (CR
//! 700.4), as it last existed on the battlefield: a creature exiled instead, one that can't be destroyed and one of
//! another color count nothing, tokens and stolen creatures count, and the player hurt or paid is the one who controlled
//! the creature.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_core::color::Color;
use mtg_engine::effects::Modification;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{creature, keyworded};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_card, cle_life, cle_settle, cle_table};
use crate::common::{on_battlefield, pid};

const VICTIM: &str = "Victim";

/// A 3/4 creature of `color`.
fn victim(color: Color) -> Arc<CardDefinition> {
    creature(VICTIM, 2, &[color], 3, 4)
}

/// Four seats: seat 0 holds the card `slug`, seat 1 controls `board`; with `exiles`, seat 3 has Rest in Peace.
fn table(slug: &str, board: Vec<Arc<CardDefinition>>, exiles: bool) -> Driver {
    let mut scenario = cle_table(4, 3, vec![cle_card(slug)])
        .battlefield(1, board.into_iter().map(ready).collect::<Vec<_>>());
    if exiles {
        scenario = scenario.battlefield(3, [ready(card("Rest in Peace").unwrap())]);
    }
    Driver::from_scenario(scenario).unwrap()
}

#[rstest]
#[case::white(Color::White, false, 17)]
#[case::not_white(Color::Green, false, 20)]
#[case::exiled_instead(Color::White, true, 20)]
fn cle_cinder_cloud_hurts_for_a_white_creature_that_died(
    #[case] color: Color,
    #[case] exiles: bool,
    #[case] life: i32,
    #[values(false, true)] stolen: bool,
) -> Result<(), ScriptError> {
    let mut driver = table("cinder_cloud", vec![victim(color)], exiles);
    let id = on_battlefield(driver.state(), VICTIM).unwrap();
    let holder = if stolen { 2 } else { 1 };
    if stolen {
        let on = driver.on(id);
        driver.add_effect(
            on,
            Modification::SetController(pid(2)),
            mtg_cards::modify::Duration::Forever,
        )?;
    }
    let at = driver.target_named(VICTIM)?;
    driver.cast_at("Cinder Cloud", &[at])?;
    cle_settle(&mut driver)?;
    assert!(on_battlefield(driver.state(), VICTIM).is_none());
    assert_eq!(cle_life(&driver, holder), life);
    assert_eq!(cle_life(&driver, 3 - holder), 20);
    Ok(())
}

#[rstest]
#[case::dies(victim(Color::Green), false, 17)]
#[case::exiled_instead(victim(Color::Green), true, 20)]
#[case::indestructible(keyworded(VICTIM, 3, 4, &[Keyword::Indestructible]), false, 20)]
fn cle_kaerveks_purge_hurts_for_the_creature_that_died(
    #[case] target: Arc<CardDefinition>,
    #[case] exiles: bool,
    #[case] life: i32,
) -> Result<(), ScriptError> {
    let value = target.mana_value();
    let mut driver = table("kaerveks_purge", vec![target], exiles);
    driver.begin_cast("Kaervek's Purge")?;
    crate::common::cle_cards::cle_announce(&mut driver, value, VICTIM)?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_life(&driver, 1), life);
    Ok(())
}

#[rstest]
#[case::two_of_three(false, 20 - 3 - 2)]
#[case::exiled_instead(true, 20 - 3)]
fn cle_hellfire_counts_the_creatures_that_died(
    #[case] exiles: bool,
    #[case] life: i32,
) -> Result<(), ScriptError> {
    let board = vec![
        victim(Color::Green),
        creature("Other", 1, &[Color::White], 1, 1),
        creature("Shade", 1, &[Color::Black], 1, 1),
        keyworded("Rock", 1, 1, &[Keyword::Indestructible]),
    ];
    let mut driver = table("hellfire", board, exiles);
    driver.cast("Hellfire")?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_life(&driver, 0), life);
    assert!(on_battlefield(driver.state(), "Shade").is_some());
    assert!(on_battlefield(driver.state(), "Rock").is_some());
    Ok(())
}

#[rstest]
#[case::none(0, false, 0)]
#[case::three(3, false, 6)]
#[case::exiled_instead(3, true, 0)]
fn cle_mogg_infestation_gives_two_goblins_for_each_that_died(
    #[case] creatures: usize,
    #[case] exiles: bool,
    #[case] goblins: usize,
) -> Result<(), ScriptError> {
    let board = (0..creatures).map(|_| victim(Color::Green)).collect();
    let mut driver = table("mogg_infestation", board, exiles);
    let at = driver.target_player(1);
    driver.cast_at("Mogg Infestation", &[at])?;
    cle_settle(&mut driver)?;
    let made = cle_all(&driver, "Goblin");
    assert_eq!(made.len(), goblins);
    for token in made {
        assert_eq!(driver.state().object(token).unwrap().controller(), pid(1));
    }
    assert_eq!(
        driver.state().zone(Zone::Graveyard(pid(1))).len(),
        if exiles { 0 } else { creatures }
    );
    Ok(())
}

/// A second infestation destroys the Goblins of the first: tokens die too, and an earlier spell's dead do not count.
#[test]
fn cle_tokens_die_this_way_and_each_resolution_counts_its_own() -> Result<(), ScriptError> {
    let spell = cle_card("mogg_infestation");
    let scenario = cle_table(4, 4, vec![Arc::clone(&spell), spell])
        .battlefield(1, [ready(victim(Color::Green))]);
    let mut driver = Driver::from_scenario(scenario)?;
    for expected in [2, 4] {
        let at = driver.target_player(1);
        driver.cast_at("Mogg Infestation", &[at])?;
        cle_settle(&mut driver)?;
        assert_eq!(cle_all(&driver, "Goblin").len(), expected);
    }
    Ok(())
}
