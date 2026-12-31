//! Goal: the question for X says what X costs beside mana, as an additional cost of a spell and in the cost of an ability,
//! and what X does in the modes chosen, never in the others.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_engine::DecisionKind;
use mtg_engine::choose::ModeChoice;
use mtg_engine::decision::Answer;
use mtg_protocol::AskingView;
use mtg_testkit::cards::{cost, forest, free_creature};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

const LIFE: &str = r#"{"AdditionalCost":{"cost":[{"PayLife":"X"}],"required":true}}"#;
const LAMBS: &str = r#"{"AdditionalCost":{"cost":[{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":"X"}}],"required":true}}"#;
const CHEAPER: &str =
    r#"{"CostModifier":{"applies_to":["This"],"change":"Reduce","mana":"{1}","per":"X"}}"#;
const DRAW_X: &str = r#"{"Spell":{"effects":[{"Draw":{"count":"X"}}]}}"#;
const GAIN_THREE: &str = r#"{"Spell":{"effects":[{"GainLife":{"amount":3}}]}}"#;
const BLOOD: &str =
    r#"{"Activated":{"cost":[{"PayLife":"X"}],"effects":[{"GainLife":{"amount":"X"}}]}}"#;
const COMMAND: &str = r#"{"Spell":{"effects":[{"Modal":{"choose":{"min":2,"max":2},"modes":[
    {"effects":[{"Draw":{"count":"X"}}]},
    {"effects":[{"GainLife":{"amount":3}}]},
    {"effects":[{"GainLife":{"amount":"X"}}]},
    {"effects":[{"Mill":{"count":2}}]}
]}}]}}"#;

/// A free card named "Pact" with `rules`, an `{X}` in its mana cost when `mana`.
fn pact(rules: &[&str], mana: bool, kind: CardType) -> Arc<CardDefinition> {
    let mut card = CardDefinition::new("Pact")
        .with_type(kind)
        .with_mana_cost(cost(0, &[]))
        .with_x_in_cost(u8::from(mana));
    for rules in rules {
        card = card.with_rules(serde_json::from_str::<Ability>(rules).unwrap());
    }
    Arc::new(card)
}

/// Seat 0 at `seats` seats with the card and two creatures and four Forests.
fn table(card: Arc<CardDefinition>, seats: usize) -> Driver {
    let mut own = vec![
        ready(free_creature("Bear", 2, 2)),
        ready(free_creature("Elk", 3, 3)),
    ];
    own.extend((0..4).map(|_| ready(forest())));
    let mut scenario = Scenario::new(seats);
    if card.is_type(CardType::Artifact) {
        own.push(ready(card));
    } else {
        scenario = scenario.hand(0, [card]);
    }
    Driver::from_scenario(scenario.battlefield(0, own)).unwrap()
}

/// The question for X that waits, as the seat that is asked reads it.
fn asked(driver: &Driver) -> String {
    let decision = driver.decision().unwrap();
    assert!(
        matches!(decision.kind, DecisionKind::ChooseNumber(_)),
        "{decision:?}"
    );
    let view = AskingView::in_game(driver.engine(), decision.player, decision).unwrap();
    view.question.unwrap()
}

#[rstest]
#[case::life(&[LIFE, DRAW_X], "Choose X: pay X life; draw X cards.")]
#[case::a_sacrifice(&[LAMBS, DRAW_X], "Choose X: sacrifice X creatures; draw X cards.")]
#[case::a_spell_that_does_not_read_x(&[LIFE, GAIN_THREE], "Choose X: pay X life.")]
fn an_x_says_what_it_costs_beside_mana(
    #[case] rules: &[&str],
    #[case] expected: &str,
    #[values(2, 4)] seats: usize,
) {
    let mut driver = table(pact(rules, false, CardType::Instant), seats);
    driver.begin_cast("Pact").unwrap();
    assert_eq!(asked(&driver), expected);
}

#[rstest]
#[case::cast_for_less(&[LAMBS, CHEAPER])]
#[case::a_plain_one(&[LAMBS])]
fn a_permanent_names_what_its_x_costs_too(#[case] rules: &[&str]) {
    let mut driver = table(pact(rules, false, CardType::Creature), 2);
    driver.begin_cast("Pact").unwrap();
    assert_eq!(asked(&driver), "Choose X: sacrifice X creatures.");
}

#[test]
fn the_x_of_an_ability_says_what_it_costs_beside_mana() {
    let mut driver = table(pact(&[BLOOD], false, CardType::Artifact), 2);
    driver.begin_activation("Pact").unwrap();
    assert_eq!(asked(&driver), "Choose X: pay X life; gain X life.");
}

#[rstest]
#[case::the_first(&[0, 1], "Choose X: draw X cards.")]
#[case::a_later_one(&[1, 2], "Choose X: gain X life.")]
#[case::none_that_reads_it(&[1, 3], "Choose X for Pact.")]
fn an_x_is_read_in_the_modes_chosen(#[case] modes: &[usize], #[case] expected: &str) {
    let mut driver = table(pact(&[COMMAND], true, CardType::Instant), 2);
    driver.begin_cast("Pact").unwrap();
    driver
        .answer(Answer::ChooseMode(ModeChoice::Modes(modes.to_vec())))
        .unwrap();
    assert_eq!(asked(&driver), expected);
}

#[test]
fn a_question_with_no_x_cost_is_left_as_it_is() {
    let mut driver = table(pact(&[DRAW_X], true, CardType::Instant), 2);
    driver.begin_cast("Pact").unwrap();
    assert_eq!(asked(&driver), "Choose X: draw X cards.");
}
