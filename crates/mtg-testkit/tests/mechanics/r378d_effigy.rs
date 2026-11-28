//! Goal: Blazing Effigy deals 3 damage plus the damage other sources named Blazing Effigy dealt to it this turn when it dies: two Effigies chain (the second one's damage includes the first one's), a source of another name adds nothing, a source counts under the name it had when it dealt the damage and not under one it had before or took later, and damage of an earlier turn counts no more, at tables of two to four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::sync::Arc;

use common::pid;
use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::Target;
use mtg_engine::decision::DecisionKind;
use mtg_engine::effects::{Duration, Modification};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::free_creature;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

const EFFIGY: &str = "Blazing Effigy";

/// A creature with "{0}: ~ deals 1 damage to target creature." and "{0}: ~ deals 3 damage to target creature."
fn pyro() -> Arc<CardDefinition> {
    let mut card = CardDefinition::new("Pyro")
        .with_type(CardType::Creature)
        .with_power_toughness(1, 1);
    for amount in [1, 3] {
        let rule = format!(
            r#"{{"Activated":{{"cost":[],"effects":[{{"DealDamage":{{"to":{{"Target":0}},"amount":{amount}}}}}],"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}}]}}}}"#
        );
        card = card.with_rules(serde_json::from_str::<Ability>(&rule).unwrap());
    }
    Arc::new(card)
}

fn wall() -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new("Wall")
            .with_type(CardType::Creature)
            .with_power_toughness(0, 20),
    )
}

/// Seat 0 controls the first Effigy, Pyro and the Wall; seat 1 controls the second Effigy.
fn table(seats: usize) -> Result<Driver, ScriptError> {
    let effigy = card(EFFIGY).unwrap();
    let mut scenario = Scenario::new(seats)
        .battlefield(0, [ready(effigy.clone()), ready(pyro()), ready(wall())])
        .battlefield(1, [ready(effigy)]);
    for seat in 0..seats {
        scenario = scenario.library(
            seat,
            (0..12)
                .map(|_| free_creature("Filler", 1, 1))
                .collect::<Vec<_>>(),
        );
    }
    Driver::from_scenario(scenario)
}

/// The Effigy `seat` controls.
fn effigy_of(driver: &Driver, seat: usize) -> ObjectId {
    driver
        .state()
        .objects()
        .find(|o| o.card().name == EFFIGY && o.controller() == pid(seat))
        .map(mtg_engine::object::GameObject::id)
        .unwrap()
}

fn target(driver: &Driver, id: ObjectId) -> Target {
    Target::Object(driver.state().object(id).unwrap().reference())
}

/// Answers decisions until nothing waits on the stack; a trigger takes the first of `aims` still on the battlefield.
fn settle(driver: &mut Driver, aims: &[ObjectId]) -> Result<(), ScriptError> {
    for _ in 0..80 {
        let state = driver.state();
        if state.stack().is_empty()
            && state.resolving().is_none()
            && state.pending_triggers().is_empty()
        {
            return Ok(());
        }
        if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
            let aim = aims
                .iter()
                .copied()
                .find(|id| {
                    driver
                        .state()
                        .object(*id)
                        .is_some_and(|o| o.zone() == Zone::Battlefield)
                })
                .unwrap();
            let chosen = target(driver, aim);
            driver.choose_targets(&[chosen])?;
        } else {
            driver.answer_passively()?;
        }
    }
    Err(ScriptError::Stuck("the stack never emptied".to_owned()))
}

/// Pyro's ability `ability` aimed at `at`, settled with the triggers aimed by `aims`.
fn ping(
    driver: &mut Driver,
    ability: usize,
    at: ObjectId,
    aims: &[ObjectId],
) -> Result<(), ScriptError> {
    driver.begin_ability("Pyro", ability)?;
    let chosen = target(driver, at);
    driver.choose_targets(&[chosen])?;
    settle(driver, aims)
}

fn damage(driver: &Driver, id: ObjectId) -> u32 {
    driver
        .state()
        .object(id)
        .unwrap()
        .permanent()
        .unwrap()
        .damage()
}

fn in_graveyard(driver: &Driver, id: ObjectId) -> bool {
    matches!(
        driver.state().object(id).unwrap().zone(),
        Zone::Graveyard(_)
    )
}

/// Pyro takes the name for the rest of the turn.
fn rename(driver: &mut Driver, name: &str) -> Result<(), ScriptError> {
    let pyro = driver.id_of("Pyro")?;
    driver.add_effect(
        driver.on(pyro),
        Modification::SetName(name.to_owned()),
        Duration::UntilEndOfTurn,
    )?;
    Ok(())
}

#[rstest]
fn two_effigies_chain_their_damage(#[values(2, 3, 4)] seats: usize) -> Result<(), ScriptError> {
    let mut driver = table(seats)?;
    let (first, second) = (effigy_of(&driver, 0), effigy_of(&driver, 1));
    let wall = driver.id_of("Wall")?;
    // Pyro, named Pyro, kills the first Effigy: 3 damage to the second, which then deals 3 plus the 3 it was dealt.
    ping(&mut driver, 1, first, &[second, wall])?;
    assert!(in_graveyard(&driver, first), "the first Effigy died");
    assert!(in_graveyard(&driver, second), "3 damage kills the second");
    assert_eq!(damage(&driver, wall), 6, "3 plus the 3 the first dealt");
    Ok(())
}

#[rstest]
#[case::another_name_adds_nothing(&["ping", "ping", "ping"], 3)]
#[case::named_throughout(&["name", "ping", "ping", "ping"], 6)]
#[case::named_after_the_first(&["ping", "name", "ping", "ping"], 5)]
#[case::named_only_for_the_first(&["name", "ping", "back", "ping", "ping"], 4)]
#[case::named_only_between(&["ping", "name", "ping", "back", "ping"], 4)]
#[case::named_until_the_last(&["name", "ping", "ping", "back", "ping"], 5)]
fn damage_counts_under_the_name_the_source_had_when_it_dealt_it(
    #[case] script: &[&str],
    #[case] expected: u32,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats)?;
    let (first, second) = (effigy_of(&driver, 0), effigy_of(&driver, 1));
    let wall = driver.id_of("Wall")?;
    for step in script {
        match *step {
            "name" => rename(&mut driver, EFFIGY)?,
            "back" => rename(&mut driver, "Pyro")?,
            _ => ping(&mut driver, 0, first, &[wall, second])?,
        }
    }
    assert!(in_graveyard(&driver, first), "three pings kill the Effigy");
    assert_eq!(damage(&driver, wall), expected);
    Ok(())
}

#[rstest]
fn damage_of_an_earlier_turn_counts_no_more(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats)?;
    let (first, second) = (effigy_of(&driver, 0), effigy_of(&driver, 1));
    let wall = driver.id_of("Wall")?;
    rename(&mut driver, EFFIGY)?;
    ping(&mut driver, 0, first, &[wall, second])?;
    ping(&mut driver, 0, first, &[wall, second])?;
    assert_eq!(
        damage(&driver, first),
        2,
        "the Effigy survives the two pings"
    );
    // The next turn of the same seat: the damage wore off and the history of the turn is new.
    driver.idle_until(1 + u32::try_from(seats).unwrap(), Step::Main1)?;
    assert_eq!(damage(&driver, first), 0);
    ping(&mut driver, 1, first, &[wall, second])?;
    assert!(in_graveyard(&driver, first));
    assert_eq!(
        damage(&driver, wall),
        3,
        "the two pings of the earlier turn add nothing"
    );
    Ok(())
}
