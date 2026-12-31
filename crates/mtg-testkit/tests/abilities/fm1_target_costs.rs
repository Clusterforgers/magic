//! Goal: an activated ability whose own cost changes with what it targets ("This ability costs {1} less to activate for each color of the creature it targets.", Dragonfire Blade) asks the cost its chosen target gives, down to nothing and never below; before its targets are announced it is offered when some target makes it affordable (a reduction at its most, an increase at its least), and a chosen target that makes it unaffordable backs it out, at two and four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::color::Color::{self, Black, Blue, Green, Red, White};
use mtg_core::mana::ManaCost;
use mtg_engine::choose::Ce7Fewer;
use mtg_engine::decision::DecisionKind;
use mtg_testkit::cards::{cost, creature, free_creature, wastes};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// Seat 0 controls Dragonfire Blade, `lands` Wastes and a creature of `colors` called "Mount"; `seats` players.
fn blade_table(seats: usize, colors: &[Color], lands: usize) -> Scenario {
    let mut permanents = vec![
        ready(card("Dragonfire Blade").unwrap()),
        ready(creature("Mount", 0, colors, 1, 1)),
    ];
    permanents.extend((0..lands).map(|_| ready(wastes())));
    Scenario::new(seats).battlefield(0, permanents)
}

/// The cost seat 0 is asked to pay to equip the Blade to "Mount".
fn equip_cost(driver: &mut Driver) -> Result<ManaCost, ScriptError> {
    driver.begin_activation("Dragonfire Blade")?;
    let mount = driver.target_named("Mount")?;
    driver.choose_targets(&[mount])?;
    Ok(driver.pay_options()?.cost.clone())
}

#[rstest]
#[case::colorless(&[], "{4}")]
#[case::one_color(&[Red], "{3}")]
#[case::two_colors(&[White, Blue], "{2}")]
#[case::three_colors(&[White, Black, Green], "{1}")]
#[case::four_colors(&[White, Blue, Black, Red], "{0}")]
#[case::five_colors_take_no_more(&[White, Blue, Black, Red, Green], "{0}")]
fn equip_costs_one_less_for_each_color_of_the_creature_it_targets(
    #[values(2, 4)] seats: usize,
    #[case] colors: &[Color],
    #[case] expected: &str,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(blade_table(seats, colors, 4))?;
    assert_eq!(equip_cost(&mut driver)?, ManaCost::parse(expected).unwrap());
    Ok(())
}

#[rstest]
#[case::no_land_for_a_colorless_creature(&[], 0, false)]
#[case::four_colors_cost_nothing(&[White, Blue, Black, Red], 0, true)]
#[case::two_lands_for_two_colors(&[Red, Green], 2, true)]
#[case::two_lands_short_for_one_color(&[Red], 2, false)]
fn equip_is_offered_when_a_creature_s_colors_make_it_affordable(
    #[values(2, 4)] seats: usize,
    #[case] colors: &[Color],
    #[case] lands: usize,
    #[case] offered: bool,
) -> Result<(), ScriptError> {
    let driver = Driver::from_scenario(blade_table(seats, colors, lands))?;
    assert_eq!(
        !driver.offered_abilities("Dragonfire Blade")?.is_empty(),
        offered
    );
    Ok(())
}

#[test]
fn the_cheapest_target_decides_the_offer_and_the_chosen_one_the_cost() -> Result<(), ScriptError> {
    let table =
        || blade_table(2, &[Red, Green], 2).battlefield(0, [ready(creature("Gray", 0, &[], 2, 2))]);
    let mut driver = Driver::from_scenario(table())?;
    assert_ne!(driver.offered_abilities("Dragonfire Blade")?.len(), 0);
    assert_eq!(equip_cost(&mut driver)?, ManaCost::parse("{2}").unwrap());
    // The colorless creature asks the whole {4}, more than two lands pay: it is no choice, and the question says why.
    let mut driver = Driver::from_scenario(table())?;
    driver.begin_activation("Dragonfire Blade")?;
    refuses(&mut driver, "Gray")
}

/// The question for targets leaves the creature `name` out as one that costs more than can be paid.
fn refuses(driver: &mut Driver, name: &str) -> Result<(), ScriptError> {
    let dear = driver.target_named(name)?;
    let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind else {
        panic!("a target is asked");
    };
    assert!(!options.legal.contains(&dear));
    assert_eq!(options.ce7_why.as_deref(), Some(&Ce7Fewer::Ce8Taxed));
    assert!(driver.choose_targets(&[dear]).is_err());
    Ok(())
}

/// A free artifact with "{2}, {T}: Draw a card. This ability costs {1} more to activate for each color of the creature it
/// targets." (an increase by the target, which no card prints but the engine reads alike).
fn taxed() -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(
        r#"{"Activated":{"cost":[{"Mana":"{2}"},{"Changed":{"change":"Increase","mana":"{1}","per":{"Stat":{"of":{"Target":0},"stat":"Colors"}}}}],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Draw":{}}]}}"#,
    )
    .unwrap();
    Arc::new(
        CardDefinition::new("Taxed")
            .with_type(CardType::Artifact)
            .with_mana_cost(cost(0, &[]))
            .with_rules(rules),
    )
}

#[rstest]
#[case::a_colorless_target_keeps_it_affordable(true, 2, true)]
#[case::only_colored_targets(false, 2, false)]
#[case::enough_for_the_colored_one(false, 4, true)]
fn an_increase_by_the_target_is_judged_at_its_least_before_targets(
    #[case] colorless_there: bool,
    #[case] lands: usize,
    #[case] offered: bool,
) -> Result<(), ScriptError> {
    let mut permanents = vec![
        ready(taxed()),
        ready(creature("Bright", 0, &[White, Blue], 1, 1)),
    ];
    if colorless_there {
        permanents.push(ready(free_creature("Plain", 1, 1)));
    }
    permanents.extend((0..lands).map(|_| ready(wastes())));
    let mut driver = Driver::from_scenario(Scenario::new(2).battlefield(0, permanents))?;
    assert_eq!(!driver.offered_abilities("Taxed")?.is_empty(), offered);
    if colorless_there {
        driver.begin_activation("Taxed")?;
        refuses(&mut driver, "Bright")?;
    }
    Ok(())
}
