//! Goal: what follows a prevention ("you gain that much life", "~ deals that much damage") happens once with the whole
//! damage of one time (CR 615.5): a source that hurts every creature and player at once at tables of two and three seats
//! gives one gain of life or one hit back, a shield that is used up gives nothing and a second one waits for the next
//! time.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::color::Color;
use mtg_engine::choose::NumberChoice;
use mtg_engine::combat::DamageTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::events::Event;
use mtg_testkit::cards::creature;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_answer, cle_card, cle_life, cle_settle, cle_table};
use crate::common::pid;

const BLASTER: &str = "Blaster";

/// A 5/5 that deals 1 damage to each creature and each player for {0}.
fn blaster(color: Color) -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(
        r#"{"Activated":{"cost":"{0}","effects":[
            {"DealDamage":{"to":{"Union":[{"Each":[{"Type":"Creature"}]},"EachPlayer"]},"amount":1}}]}}"#,
    )
    .unwrap();
    let card = creature(BLASTER, 0, &[color], 5, 5);
    Arc::new(Arc::unwrap_or_clone(card).with_rules(rules))
}

/// Seat 0 holds `hand` and controls the Blaster and two Bears, every other seat controls one Bear.
fn table(seats: usize, color: Color, hand: &[&str]) -> Driver {
    let bear = || creature("Bear", 2, &[Color::Green], 2, 2);
    let hand = hand.iter().map(|slug| cle_card(slug)).collect();
    let scenario = (1..seats).fold(
        cle_table(seats, 3, hand)
            .battlefield(0, [ready(blaster(color)), ready(bear()), ready(bear())]),
        |scenario, seat| scenario.battlefield(seat, [ready(bear())]),
    );
    Driver::from_scenario(scenario).unwrap()
}

/// Casts `name`, taking the Blaster as its target or chosen source, seat 1 as its other target and `x` as X.
fn cast(driver: &mut Driver, name: &str, x: u32) -> Result<(), ScriptError> {
    driver.begin_cast(name)?;
    for _ in 0..40 {
        let foe = driver.target_player(1);
        let source = driver.target_named(BLASTER)?;
        match driver.decision()?.kind.clone() {
            DecisionKind::Priority(_)
                if driver.state().stack().is_empty() && driver.state().resolving().is_none() =>
            {
                return Ok(());
            }
            DecisionKind::ChooseNumber(_) => {
                driver.answer(Answer::ChooseNumber(NumberChoice::Number(x)))?;
            }
            DecisionKind::ChooseTargets(options) => {
                let wanted = if options.legal.contains(&foe) {
                    foe
                } else {
                    source
                };
                driver.choose_targets(&[wanted])?;
            }
            DecisionKind::ChooseCards(options) => {
                let id = driver.id_of(BLASTER)?;
                assert!(options.from.contains(&id));
                driver.answer(Answer::ChooseCards(mtg_engine::choose::CardsChoice(vec![
                    id,
                ])))?;
            }
            _ => cle_answer(driver)?,
        }
    }
    Err(ScriptError::Stuck("the spell".into()))
}

/// Fires the Blaster and returns every event until its ability is done.
fn fire(driver: &mut Driver) -> Result<Vec<Event>, ScriptError> {
    let from = driver.engine().events().len();
    driver.begin_activation(BLASTER)?;
    cle_settle(driver)?;
    Ok(driver.engine().events()[from..].to_vec())
}

/// The life seat 0 gained, event by event.
fn gains(events: &[Event]) -> Vec<u32> {
    let own = |event: &Event| match event {
        Event::LifeGained { player, amount } if *player == pid(0) => Some(*amount),
        _ => None,
    };
    events.iter().filter_map(own).collect()
}

/// The hits seat 1 took from another source than the Blaster.
fn hits_back(driver: &Driver, events: &[Event]) -> Vec<u32> {
    let blaster = driver.id_of(BLASTER).unwrap();
    let hit = |event: &Event| match event {
        Event::DamageDealt {
            source,
            target: DamageTarget::Player(player),
            amount,
            ..
        } if *player == pid(1) && *source != blaster => Some(*amount),
        _ => None,
    };
    events.iter().filter_map(hit).collect()
}

#[rstest]
#[case::the_whole_of_it("Awe Strike", "awe_strike", Color::White, |seats| Some(2 * seats + 2))]
#[case::a_black_source("Shadowbane", "shadowbane", Color::Black, |_| Some(4))]
#[case::no_black_source("Shadowbane", "shadowbane", Color::White, |_| None)]
fn cle6_a_prevention_gives_its_life_once(
    #[case] name: &str,
    #[case] slug: &str,
    #[case] color: Color,
    #[case] gain: fn(u32) -> Option<u32>,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, color, &[slug]);
    cast(&mut driver, name, 0)?;
    let events = fire(&mut driver)?;
    let gain: Vec<u32> = gain(u32::try_from(seats).unwrap()).into_iter().collect();
    assert_eq!(gains(&events), gain);
    let gained: u32 = gain.iter().sum();
    assert_eq!(cle_life(&driver, 0), 20 + i32::try_from(gained).unwrap());
    let foe = if name == "Awe Strike" { 20 } else { 19 };
    assert_eq!(cle_life(&driver, 1), foe);
    // The shield is used up.
    assert_eq!(gains(&fire(&mut driver)?), Vec::<u32>::new());
    Ok(())
}

#[rstest]
#[case::two_of_the_four("Divine Deflection", "divine_deflection", 2, 2)]
#[case::more_than_was_dealt("Divine Deflection", "divine_deflection", 7, 4)]
#[case::three_of_a_source("Refraction Trap", "refraction_trap", 0, 3)]
fn cle6_a_counted_shield_hits_back_once(
    #[case] name: &str,
    #[case] slug: &str,
    #[case] x: u32,
    #[case] hit: u32,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, Color::Red, &[slug]);
    cast(&mut driver, name, x)?;
    let events = fire(&mut driver)?;
    assert_eq!(hits_back(&driver, &events), vec![hit]);
    assert_eq!(cle_life(&driver, 1), 19 - i32::try_from(hit).unwrap());
    Ok(())
}

/// Two shields of the same card: the first takes the whole of one time, the second waits for the next.
#[rstest]
fn cle6_a_second_shield_waits_for_the_next_time(
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, Color::White, &["awe_strike", "awe_strike"]);
    cast(&mut driver, "Awe Strike", 0)?;
    cast(&mut driver, "Awe Strike", 0)?;
    let whole = u32::try_from(2 * seats + 2).unwrap();
    for want in [vec![whole], vec![whole], vec![]] {
        assert_eq!(gains(&fire(&mut driver)?), want);
    }
    Ok(())
}
