//! Goal: a "becomes the target" trigger names the creature that became the target as "that creature" and nothing else,
//! the controller of the spell or ability that targets it as "that player", and that spell or ability as what "counter
//! that spell" counters (CR 603.2, 115.1): a counter, damage or exile meant for the creature reaches it alone, whether a
//! spell or an ability targets it, at tables of two and four seats, and a target the trigger does not watch triggers none;
//! Bonecrusher Giant hurts the controller of the spell that targets it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_engine::Event;
use mtg_engine::events::ResolutionOutcome;
use mtg_engine::object::PermanentState;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{burn, free_creature, mountain, pinger};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::{names, on_battlefield, pid};

/// An enchantment with Shay Cormac's trigger: "Whenever a creature an opponent controls becomes the target of a spell or
/// ability you control, `effect`."
fn watcher(effect: &str) -> Arc<CardDefinition> {
    let rule = format!(
        r#"{{"Triggered":{{"when":{{"BecomesTarget":{{"what":[{{"Type":"Creature"}},{{"ControlledBy":"Opponents"}}],"by":[{{"ControlledBy":"You"}}]}}}},"effects":[{effect}]}}}}"#
    );
    Arc::new(
        CardDefinition::new("Watcher")
            .with_type(CardType::Enchantment)
            .with_rules(serde_json::from_str::<Ability>(&rule).unwrap()),
    )
}

/// Seat 0 is active in its first main phase with the watcher, a Mountain, a Pinger, its own 3/3 Pet and a Bolt for 1 in
/// hand; seat 1 controls the 3/3 Quarry.
fn table(seats: usize, effect: &str) -> Scenario {
    Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .battlefield(
            0,
            [
                ready(watcher(effect)),
                ready(mountain()),
                ready(pinger("Pinger", 0)),
                ready(free_creature("Pet", 3, 3)),
            ],
        )
        .battlefield(1, [ready(free_creature("Quarry", 3, 3))])
        .hand(0, [burn("Bolt", 1)])
}

/// What targets: a spell or an activated ability, each dealing 1 damage to its target.
#[derive(Debug, Clone, Copy)]
enum By {
    Bolt,
    Pinger,
}

/// Seat 0 targets the creature called `name` with `by`.
fn target(driver: &mut Driver, by: By, name: &str) -> Result<Vec<Event>, ScriptError> {
    let target = driver.target_named(name)?;
    match by {
        By::Bolt => driver.cast_at("Bolt", &[target]),
        By::Pinger => {
            driver.begin_activation("Pinger")?;
            driver.choose_targets(&[target])
        }
    }
}

/// Answers every question passively until the stack is empty, with the events that made.
fn settle(driver: &mut Driver) -> Result<Vec<Event>, ScriptError> {
    let mut events = Vec::new();
    for _ in 0..200 {
        if driver.state().stack().is_empty() && driver.state().resolving().is_none() {
            return Ok(events);
        }
        events.extend(driver.answer_passively()?);
    }
    Err(ScriptError::Stuck("the stack".into()))
}

/// The table once everything resolved.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
    /// Bounty counters on the Quarry.
    bounty: u32,
    /// Bounty counters put on anything else: a player, a spell or an ability.
    stray: usize,
    /// Damage marked on the Quarry and on the Pet; `None` for one that is not on the battlefield.
    damage: [Option<u32>; 2],
    /// Life seats 0 and 1 lost.
    lost: [i32; 2],
    /// Whether the spell or ability that targeted was countered.
    countered: bool,
    /// The cards in exile.
    exiled: Vec<String>,
}

const NOTHING: &str = r#"{"GainLife":{"amount":0}}"#;
const BOUNTY_ON_THAT: &str = r#"{"PutCounters":{"on":"Triggering","counter":{"Other":"bounty"}}}"#;
const BOUNTY_ON_FIRST: &str =
    r#"{"PutCounters":{"on":"TriggeringFirst","counter":{"Other":"bounty"}}}"#;
const DAMAGE_THAT: &str = r#"{"DealDamage":{"to":"Triggering","amount":1}}"#;
const DAMAGE_ITS_CONTROLLER: &str =
    r#"{"DealDamage":{"to":{"ControllerOf":"Triggering"},"amount":1}}"#;
const DAMAGE_THE_TARGETER: &str = r#"{"DealDamage":{"to":{"ControllerOf":"Dealer"},"amount":1}}"#;
const THAT_PLAYER_LOSES: &str = r#"{"LoseLife":{"who":"Triggering","amount":2}}"#;
const TRIGGERING_PLAYER_LOSES: &str = r#"{"LoseLife":{"who":"TriggeringPlayer","amount":2}}"#;
const EXILE_THAT: &str = r#"{"Exile":{"what":"Triggering"}}"#;
const COUNTER_THAT: &str = r#"{"Counter":{"what":"Triggering"}}"#;
const COUNTER_UNLESS_PAID: &str =
    r#"{"Pay":{"who":"Triggering","cost":"{2}","unpaid":[{"Counter":{"what":"Triggering"}}]}}"#;

/// What the table shows when the trigger did `effect` for the Quarry, which then took the 1 damage it was targeted for
/// unless the targeting was countered or the Quarry left.
fn seen(bounty: u32, damage: Option<u32>, lost: [i32; 2], countered: bool) -> Seen {
    Seen {
        bounty,
        stray: 0,
        damage: [damage, Some(0)],
        lost,
        countered,
        exiled: if damage.is_none() {
            vec!["Quarry".to_owned()]
        } else {
            Vec::new()
        },
    }
}

#[rstest]
#[case::nothing(NOTHING, seen(0, Some(1), [0, 0], false))]
#[case::a_counter_on_that_creature(BOUNTY_ON_THAT, seen(1, Some(1), [0, 0], false))]
#[case::a_counter_on_the_first(BOUNTY_ON_FIRST, seen(1, Some(1), [0, 0], false))]
#[case::damage_to_that_creature(DAMAGE_THAT, seen(0, Some(2), [0, 0], false))]
#[case::damage_to_that_creatures_controller(DAMAGE_ITS_CONTROLLER, seen(0, Some(1), [0, 1], false))]
#[case::damage_to_the_targeting_controller(DAMAGE_THE_TARGETER, seen(0, Some(1), [1, 0], false))]
#[case::that_player_loses_life(THAT_PLAYER_LOSES, seen(0, Some(1), [2, 0], false))]
#[case::the_triggering_player_loses_life(TRIGGERING_PLAYER_LOSES, seen(0, Some(1), [2, 0], false))]
#[case::exile_that_creature(EXILE_THAT, seen(0, None, [0, 0], false))]
#[case::counter_that_spell(COUNTER_THAT, seen(0, Some(0), [0, 0], true))]
#[case::counter_it_unless_that_player_pays(COUNTER_UNLESS_PAID, seen(0, Some(0), [0, 0], true))]
fn that_creature_is_the_target_and_that_player_the_targeting_controller(
    #[case] effect: &str,
    #[case] expected: Seen,
    #[values(By::Bolt, By::Pinger)] by: By,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(seats, effect))?;
    let mut events = target(&mut driver, by, "Quarry")?;
    events.extend(settle(&mut driver)?);
    assert_eq!(seen_on(&driver, &events), expected, "{by:?}");
    Ok(())
}

/// A creature of the trigger's own controller is no creature an opponent controls: the trigger does nothing.
#[rstest]
fn a_target_the_trigger_does_not_watch_triggers_nothing(
    #[values(
        BOUNTY_ON_THAT,
        DAMAGE_THAT,
        DAMAGE_ITS_CONTROLLER,
        THAT_PLAYER_LOSES,
        EXILE_THAT,
        COUNTER_THAT
    )]
    effect: &str,
    #[values(By::Bolt, By::Pinger)] by: By,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(seats, effect))?;
    let mut events = target(&mut driver, by, "Pet")?;
    events.extend(settle(&mut driver)?);
    let untouched = Seen {
        damage: [Some(0), Some(1)],
        ..seen(0, Some(0), [0, 0], false)
    };
    assert_eq!(seen_on(&driver, &events), untouched, "{by:?}");
    Ok(())
}

/// What the table shows after `events`.
fn seen_on(driver: &Driver, events: &[Event]) -> Seen {
    let state = driver.state();
    let bounty = CounterKind::Other("bounty".into());
    let quarry = on_battlefield(state, "Quarry");
    let damage = ["Quarry", "Pet"].map(|name| {
        on_battlefield(state, name)
            .and_then(|id| state.object(id)?.permanent())
            .map(PermanentState::damage)
    });
    let stray = events
        .iter()
        .filter(|event| {
            matches!(event, Event::CountersChanged(changed)
                if changed.counter == bounty
                    && changed.on.object().is_none_or(|on| Some(on.id) != quarry))
        })
        .count();
    let countered = events.iter().any(|event| {
        matches!(
            event,
            Event::ResolutionEnded {
                outcome: ResolutionOutcome::Countered,
                ..
            }
        )
    });
    let lost = [0, 1].map(|seat| 20 - state.player(pid(seat)).unwrap().life());
    Seen {
        bounty: quarry
            .and_then(|id| state.object(id)?.permanent())
            .map_or(0, |permanent| permanent.counters_of(&bounty)),
        stray,
        damage,
        lost,
        countered,
        exiled: names(state, Zone::Exile),
    }
}

/// Bonecrusher Giant deals 2 damage to the controller of the spell that targets it, never to its own controller, and an
/// ability that targets it triggers nothing.
#[rstest]
#[case::a_spell(By::Bolt, [2, 0])]
#[case::an_ability(By::Pinger, [0, 0])]
fn bonecrusher_giant_hurts_the_controller_of_the_spell_that_targets_it(
    #[case] by: By,
    #[case] lost: [i32; 2],
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let giant = mtg_testkit::corpus::card("Bonecrusher Giant // Stomp").unwrap();
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .at(1, 0, Step::Main1)
            .battlefield(0, [ready(mountain()), ready(pinger("Pinger", 0))])
            .battlefield(1, [ready(giant)])
            .hand(0, [burn("Bolt", 1)]),
    )?;
    target(&mut driver, by, "Bonecrusher Giant")?;
    settle(&mut driver)?;
    let state = driver.state();
    assert_eq!(
        [0, 1].map(|seat| 20 - state.player(pid(seat)).unwrap().life()),
        lost
    );
    Ok(())
}
