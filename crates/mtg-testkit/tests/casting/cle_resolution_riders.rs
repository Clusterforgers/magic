//! Goal: the spell cast for its warp, dash or blitz cost sets up the end step trigger as it resolves (CR 702.185a,
//! 702.109a, 702.152a): nothing triggers as the permanent enters, a permanent without abilities goes all the same, one
//! that left and came back stays, a stolen one goes to its owner (or stays when the caster would have to sacrifice it),
//! two at once each go, one cast for its mana cost stays, and the trigger is gone with a player who left.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_engine::Event;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{island, mountain, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::casting::{choose_way, lands, pay};
use crate::common::removal::resolve_the_stack;
use crate::common::{names, on_battlefield, pid};

/// A way of casting, the card cast for it and the zone the permanent goes to at the end step.
#[derive(Debug, Clone, Copy)]
struct Way {
    label: &'static str,
    card: &'static str,
    goes_to: fn() -> Zone,
}

const WARP: Way = Way {
    label: "Warp",
    card: "Warp Beast",
    goes_to: || Zone::Exile,
};
const DASH: Way = Way {
    label: "Dash",
    card: "Mardu Scout",
    goes_to: || Zone::Hand(pid(0)),
};
const BLITZ: Way = Way {
    label: "Blitz",
    card: "Riveteers Requisitioner",
    goes_to: || Zone::Graveyard(pid(0)),
};

fn definition(name: &str) -> Arc<CardDefinition> {
    mtg_testkit::alt_cast_cards::row(name)
        .map_or_else(|| card(name).unwrap(), mtg_testkit::alt_cast_cards::card)
}

/// Four seats: seat 0 holds `count` cards of the way and `others`, with lands to cast them all, beside `played`.
fn table(way: Way, count: usize, others: &[&str], played: &[(usize, &str)]) -> Driver {
    let mut hand = vec![definition(way.card); count];
    hand.extend(others.iter().map(|name| card(name).unwrap()));
    let mut permanents = lands(8, mountain);
    permanents.extend(lands(3, plains));
    permanents.extend(lands(3, island));
    let mut scenario = Scenario::new(4)
        .at(1, 0, Step::Main1)
        .hand(0, hand)
        .battlefield(0, permanents);
    for (seat, name) in played {
        scenario = scenario.battlefield(*seat, [ready(card(name).unwrap())]);
    }
    for seat in 0..4 {
        scenario = scenario.library(seat, (0..8).map(|_| island()));
    }
    Driver::from_scenario(scenario).unwrap()
}

/// Casts the card for the way the label names; the spell is on the stack.
fn cast(driver: &mut Driver, way: Way, label: &str) -> Result<(), ScriptError> {
    driver.begin_cast(way.card)?;
    choose_way(driver, label)?;
    pay(driver)?;
    Ok(())
}

fn settle(driver: &mut Driver) -> Result<(), ScriptError> {
    resolve_the_stack(driver)
}

fn count(driver: &Driver, zone: Zone, name: &str) -> usize {
    names(driver.state(), zone)
        .iter()
        .filter(|found| *found == name)
        .count()
}

/// How many abilities were put on the stack so far.
fn triggered(driver: &Driver) -> usize {
    driver
        .engine()
        .events()
        .iter()
        .filter(|event| matches!(event, Event::AbilityTriggered(_)))
        .count()
}

#[rstest]
fn the_end_step_moves_each_permanent_cast_for_the_way(
    #[values(WARP, DASH, BLITZ)] way: Way,
    #[values(1, 2)] copies: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(way, copies, &[], &[]);
    for _ in 0..copies {
        cast(&mut driver, way, way.label)?;
        settle(&mut driver)?;
    }
    assert_eq!(count(&driver, Zone::Battlefield, way.card), copies);
    assert_eq!(triggered(&driver), 0, "nothing triggers on entering");
    assert_eq!(driver.state().delayed().len(), copies);
    driver.idle_until(2, Step::Upkeep)?;
    assert_eq!(count(&driver, Zone::Battlefield, way.card), 0);
    assert_eq!(count(&driver, (way.goes_to)(), way.card), copies);
    assert_eq!(driver.state().delayed().len(), 0);
    Ok(())
}

#[rstest]
fn a_permanent_cast_for_its_mana_cost_stays(
    #[values(WARP, DASH, BLITZ)] way: Way,
) -> Result<(), ScriptError> {
    let mut driver = table(way, 1, &[], &[]);
    cast(&mut driver, way, "Cast for")?;
    settle(&mut driver)?;
    assert_eq!(driver.state().delayed().len(), 0);
    driver.idle_until(2, Step::Upkeep)?;
    assert_eq!(count(&driver, Zone::Battlefield, way.card), 1);
    Ok(())
}

#[rstest]
fn a_permanent_without_abilities_goes_all_the_same(
    #[values(WARP, DASH, BLITZ)] way: Way,
    #[values("Humility", "Dress Down")] silencer: &str,
) -> Result<(), ScriptError> {
    let mut driver = table(way, 1, &[], &[(3, silencer)]);
    cast(&mut driver, way, way.label)?;
    settle(&mut driver)?;
    driver.idle_until(2, Step::Upkeep)?;
    assert_eq!(count(&driver, Zone::Battlefield, way.card), 0);
    assert_eq!(count(&driver, (way.goes_to)(), way.card), 1);
    Ok(())
}

#[rstest]
fn a_permanent_that_left_and_came_back_stays(
    #[values(WARP, DASH, BLITZ)] way: Way,
) -> Result<(), ScriptError> {
    let mut driver = table(way, 1, &["Cloudshift"], &[]);
    cast(&mut driver, way, way.label)?;
    settle(&mut driver)?;
    let at = driver.target_named(way.card)?;
    driver.cast_at("Cloudshift", &[at])?;
    settle(&mut driver)?;
    driver.idle_until(2, Step::Upkeep)?;
    assert_eq!(count(&driver, Zone::Battlefield, way.card), 1);
    Ok(())
}

#[rstest]
#[case::exiled(WARP, true)]
#[case::returned(DASH, true)]
#[case::not_the_casters_to_sacrifice(BLITZ, false)]
fn a_stolen_permanent_is_still_the_one_the_spell_became(
    #[case] way: Way,
    #[case] goes: bool,
) -> Result<(), ScriptError> {
    let mut driver = table(way, 1, &[], &[]);
    cast(&mut driver, way, way.label)?;
    settle(&mut driver)?;
    let id = on_battlefield(driver.state(), way.card).unwrap();
    let on = driver.on(id);
    driver.add_effect(
        on,
        mtg_engine::effects::Modification::SetController(pid(2)),
        mtg_cards::modify::Duration::Forever,
    )?;
    driver.idle_until(2, Step::Upkeep)?;
    assert_eq!(count(&driver, (way.goes_to)(), way.card), usize::from(goes));
    assert_eq!(
        count(&driver, Zone::Battlefield, way.card),
        usize::from(!goes)
    );
    Ok(())
}

#[rstest]
fn the_owner_may_cast_the_exiled_card_on_a_later_turn_only() -> Result<(), ScriptError> {
    let mut driver = table(WARP, 1, &[], &[]);
    cast(&mut driver, WARP, WARP.label)?;
    settle(&mut driver)?;
    let castable = |driver: &Driver| -> bool {
        let Ok(DecisionKind::Priority(options)) = driver.decision().map(|asked| &asked.kind) else {
            return false;
        };
        driver
            .state()
            .zone(Zone::Exile)
            .iter()
            .any(|id| options.castable.contains(id))
    };
    driver.idle_until(1, Step::End)?;
    settle(&mut driver)?;
    assert_eq!(count(&driver, Zone::Exile, WARP.card), 1);
    assert!(!castable(&driver));
    driver.idle_until(5, Step::Main1)?;
    assert!(castable(&driver));
    Ok(())
}

#[rstest]
fn the_trigger_goes_with_a_caster_who_leaves(
    #[values(WARP, DASH, BLITZ)] way: Way,
) -> Result<(), ScriptError> {
    let mut driver = table(way, 1, &[], &[]);
    cast(&mut driver, way, way.label)?;
    settle(&mut driver)?;
    driver.concede(pid(0))?;
    driver.idle_until(2, Step::Main1)?;
    assert_eq!(count(&driver, Zone::Battlefield, way.card), 0);
    assert_eq!(driver.state().stack(), []);
    Ok(())
}
