//! Goal: a token whose power and toughness follow the counters on the permanent that made it (Saproling Burst, Gutter
//! Grime; CR 201.5a, 604.3): it grows and shrinks with that permanent alone, two makers and their tokens stay apart, a
//! copy and a stolen token go on naming the same maker, a maker that left or phased out counts for nothing, one that
//! came back is another, and the Burst destroys on leaving exactly the tokens created with it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::characteristics::characteristics;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::turn::Step;
use mtg_testkit::cards::{free_creature, island};
use mtg_testkit::scenario::with_counters;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_card, cle_controller, cle_settle, cle_until};

const BURST: &str = "Saproling Burst";
const GRIME: &str = "Gutter Grime";

fn fade() -> CounterKind {
    CounterKind::Other("fade".to_owned())
}

/// A free artifact whose activated ability has `effects` at one target creature.
fn device(name: &str, effects: &str) -> Arc<CardDefinition> {
    let ability: Ability = serde_json::from_str(&format!(
        r#"{{"Activated":{{"cost":[],"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}}],"effects":{effects}}}}}"#
    ))
    .unwrap();
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Artifact)
            .with_rules(ability),
    )
}

/// Four seats: seat 0 has a Burst for each number of fade counters and the devices that copy and steal.
fn table(bursts: &[u32]) -> Driver {
    let mut ours: Vec<_> = bursts
        .iter()
        .map(|n| with_counters(ready(cle_card("saproling_burst")), fade(), *n))
        .collect();
    ours.push(ready(device(
        "Copier",
        r#"[{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0}}}}}]"#,
    )));
    let mut scenario = Scenario::new(4)
        .at(5, 0, Step::Main1)
        .battlefield(0, ours)
        .battlefield(
            1,
            [ready(device(
                "Thief",
                r#"[{"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":"Forever"}}]"#,
            ))],
        );
    for seat in 0..4 {
        scenario = scenario.library(seat, (0..20).map(|_| island()));
    }
    Driver::from_scenario(scenario).unwrap()
}

/// The ability of the permanent `source` is activated and resolves.
fn make(driver: &mut Driver, source: ObjectId) -> Result<ObjectId, ScriptError> {
    let before = cle_all(driver, "Saproling");
    let DecisionKind::Priority(options) = driver.decision()?.kind.clone() else {
        panic!("seat 0 has priority");
    };
    let action = *options
        .abilities
        .iter()
        .find(|ability| ability.object == source)
        .expect("the Burst has a counter to remove");
    driver.answer(Answer::Priority(PriorityAction::Activate(action)))?;
    cle_settle(driver)?;
    Ok(*cle_all(driver, "Saproling")
        .iter()
        .find(|id| !before.contains(id))
        .expect("a token"))
}

fn size(driver: &Driver, id: ObjectId) -> Option<(i32, i32)> {
    let found = characteristics(driver.state(), id)?;
    Some((found.power?, found.toughness?))
}

fn count(
    driver: &mut Driver,
    object: ObjectId,
    counter: &str,
    delta: i32,
) -> Result<(), ScriptError> {
    driver.manual(ManualAction::Counters {
        object,
        counter: CounterKind::Other(counter.to_owned()),
        delta,
    })?;
    cle_settle(driver)
}

#[test]
fn cle_each_saproling_follows_its_own_burst() -> Result<(), ScriptError> {
    let mut driver = table(&[5, 3]);
    let bursts = cle_all(&driver, BURST);
    let first = make(&mut driver, bursts[0])?;
    let second = make(&mut driver, bursts[1])?;
    let third = make(&mut driver, bursts[0])?;
    let sizes = |driver: &Driver| [first, second, third].map(|id| size(driver, id));
    assert_eq!(sizes(&driver), [Some((3, 3)), Some((2, 2)), Some((3, 3))]);
    count(&mut driver, bursts[1], "fade", 4)?;
    assert_eq!(sizes(&driver), [Some((3, 3)), Some((6, 6)), Some((3, 3))]);
    // The first Burst leaves: its tokens go with it, the other's stays.
    driver.manual(ManualAction::Move {
        object: bursts[0],
        to: ManualZone::Hand,
    })?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_all(&driver, "Saproling"), [second]);
    assert_eq!(size(&driver, second), Some((6, 6)));
    Ok(())
}

/// A copy and a stolen token name the same Burst; the last counter gone, all of them die.
#[test]
fn cle_copies_and_stolen_tokens_name_the_same_burst() -> Result<(), ScriptError> {
    let mut driver = table(&[4]);
    let burst = cle_all(&driver, BURST)[0];
    let token = make(&mut driver, burst)?;
    driver.begin_ability("Copier", 0)?;
    let target = driver.target_named("Saproling")?;
    if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        driver.choose_targets(&[target])?;
    }
    cle_settle(&mut driver)?;
    let copy = *cle_all(&driver, "Saproling")
        .iter()
        .find(|id| **id != token)
        .unwrap();
    assert_eq!(size(&driver, copy), Some((3, 3)));
    // Seat 1 takes one of them.
    driver.pass()?;
    driver.begin_ability("Thief", 0)?;
    if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        driver.choose_targets(&[target])?;
    }
    cle_settle(&mut driver)?;
    let stolen = cle_all(&driver, "Saproling")
        .into_iter()
        .filter(|id| cle_controller(&driver, *id) == 1)
        .count();
    assert_eq!(stolen, 1);
    count(&mut driver, burst, "fade", 2)?;
    assert_eq!([token, copy].map(|id| size(&driver, id)), [Some((5, 5)); 2]);
    count(&mut driver, burst, "fade", -5)?;
    assert_eq!(cle_all(&driver, "Saproling").len(), 0);
    Ok(())
}

/// Removing the last counter makes a 0/0 token, and the ability is not offered without a counter.
#[rstest]
#[case::one(1, 0)]
#[case::two(2, 1)]
fn cle_the_last_counter_makes_a_token_that_dies(
    #[case] counters: u32,
    #[case] left: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(&[counters]);
    driver.begin_ability(BURST, 1)?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_all(&driver, "Saproling").len(), left);
    assert_eq!(driver.offered_abilities(BURST)?.is_empty(), left == 0);
    Ok(())
}

/// The Oozes of two Gutter Grimes: each made by the one that resolved, 0/0 once that one has left.
#[rstest]
fn cle_oozes_outlive_no_grime(#[values(false, true)] back: bool) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(4).at(5, 0, Step::Main1).battlefield(
        0,
        [
            ready(cle_card("gutter_grime")),
            ready(free_creature("Snack", 1, 1)),
            ready(free_creature("Lunch", 1, 1)),
        ],
    );
    for seat in 0..4 {
        scenario = scenario.library(seat, (0..20).map(|_| island()));
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let grime = driver.id_of(GRIME)?;
    for (name, expected) in [("Snack", 1), ("Lunch", 2)] {
        let object = driver.id_of(name)?;
        driver.manual(ManualAction::Move {
            object,
            to: ManualZone::Graveyard,
        })?;
        cle_settle(&mut driver)?;
        let oozes = cle_all(&driver, "Ooze");
        assert_eq!(oozes.len(), usize::try_from(expected).unwrap());
        assert!(
            oozes
                .iter()
                .all(|id| size(&driver, *id) == Some((expected, expected)))
        );
    }
    driver.manual(ManualAction::Move {
        object: grime,
        to: ManualZone::Exile,
    })?;
    if back {
        driver.manual(ManualAction::Move {
            object: grime,
            to: ManualZone::Battlefield,
        })?;
        count(&mut driver, grime, "slime", 5)?;
    }
    cle_until(&mut driver, |kind| {
        matches!(kind, DecisionKind::Priority(_))
    })?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_all(&driver, "Ooze").len(), 0);
    Ok(())
}
