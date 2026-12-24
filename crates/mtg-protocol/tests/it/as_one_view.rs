//! Goal: the question about each of several cards tells the player asked how many belong together, which card each
//! is about and how many yeses can be paid for; a question that stands alone says nothing of it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_engine::DecisionKind;
use mtg_engine::resolve::AsOne;
use mtg_protocol::AskingView;
use mtg_testkit::cards::{cost, forest, free_creature};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

/// "For each creature you control, sacrifice it unless you pay 4 life."
const TOLL: &str = r#"{"Spell":{"effects":[{"RepeatEach":{"over":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"as":"each",
    "effects":[{"Pay":{"cost":[{"PayLife":4}],"unpaid":[{"Sacrifice":{"filter":[{"Is":{"Bound":"each"}}]}}]}}]}}]}}"#;

/// "Add four mana in any combination of colors."
const MANA: &str = r#"{"Spell":{"effects":[{"AddMana":{"mana":{"AnyCombination":{"count":4}}}}]}}"#;

fn asked(rules: &str, creatures: usize, life: i32) -> AskingView {
    let rules: Ability = serde_json::from_str(rules).unwrap();
    let spell = CardDefinition::new("Spell")
        .with_type(CardType::Instant)
        .with_mana_cost(cost(0, &[]))
        .with_rules(rules);
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .life(0, life)
            .battlefield(
                0,
                (0..creatures).map(|_| ready(free_creature("Bear", 2, 2))),
            )
            .hand(0, [Arc::new(spell)])
            .library(0, [forest()]),
    )
    .unwrap();
    driver.cast("Spell").unwrap();
    for _ in 0..10 {
        let decision = driver.decision().unwrap().clone();
        if let DecisionKind::YesNo(_) | DecisionKind::ChooseOption(_) = decision.kind {
            return AskingView::of(driver.state(), decision.player, &decision).unwrap();
        }
        driver.pass().unwrap();
    }
    panic!("the spell asks nothing");
}

#[rstest]
#[case::each_card(TOLL, 3, 20, Some((3, 3, None)))]
#[case::life_for_one_only(TOLL, 3, 7, Some((3, 3, Some(1))))]
#[case::one_card(TOLL, 1, 20, None)]
#[case::several_mana(MANA, 0, 20, Some((4, 0, None)))]
fn a_question_says_how_many_belong_together(
    #[case] rules: &str,
    #[case] creatures: usize,
    #[case] life: i32,
    #[case] expected: Option<(u32, usize, Option<u32>)>,
) {
    let view = asked(rules, creatures, life);
    let shape = |run: &AsOne| (run.times, run.cards.len(), run.most_yes);
    assert_eq!(view.as_one.as_ref().map(shape), expected);
    let sent = serde_json::to_value(&view).unwrap();
    assert_eq!(sent.get("as_one").is_some(), expected.is_some());
    assert_eq!(serde_json::from_value::<AskingView>(sent).unwrap(), view);
}
