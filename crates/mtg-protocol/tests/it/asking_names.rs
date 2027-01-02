//! Goal: a question calls what it is about by its name and its number: the card a trigger is about, the card looked at, and how many "that many" is, whatever the effect does with it; and a choice a card keeps, a price it asks and what a cost pays for are asked with their use, at two seats and at four.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_engine::DecisionKind;
use mtg_protocol::AskingView;
use mtg_testkit::cards::{bear, forest, free_creature};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use super::asking_words::card;

/// The rules of a card that may do `effect` to another creature that enters under its player's control.
fn on_entering(effect: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":[{{"Type":"Creature"}},"Other",{{"ControlledBy":"You"}}],"to":"Battlefield"}}}},"effects":[{{"May":{{"effects":[{effect}]}}}}]}}}}"#
    )
}

/// A Herald with `rule`: the rules text of a card, one ability as JSON, or the name of a real card in its place.
fn herald(rule: &str) -> Arc<CardDefinition> {
    if let Ok(real) = mtg_testkit::corpus::card(rule) {
        return real;
    }
    if rule.starts_with('{') {
        let plain = card("Herald", "Creature — Bird", "Flying");
        return Arc::new(
            CardDefinition::clone(&plain).with_rules(serde_json::from_str(rule).unwrap()),
        );
    }
    card("Herald", "Creature — Bird", rule)
}

/// The question that waits once `cause` resolved beside a Herald with `rule`, as the seat that answers reads it.
fn question(rule: &str, cause: Arc<CardDefinition>, seats: usize) -> String {
    let named = cause.name.clone();
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .library(0, vec![forest(); 12])
            .library(1, vec![forest(); 12])
            .battlefield(0, [ready(herald(rule))])
            .battlefield(1, [ready(bear())])
            .hand(0, [cause, forest()]),
    )
    .unwrap();
    driver.cast(&named).unwrap();
    for _ in 0..4 * seats {
        let decision = driver.decision().unwrap();
        if !matches!(decision.kind, DecisionKind::Priority(_)) {
            let own = match &decision.kind {
                DecisionKind::YesNo(options) => options.text.clone(),
                DecisionKind::ChooseCards(options) => options.text.clone(),
                DecisionKind::ChooseOption(options) => options.text.clone(),
                DecisionKind::ChooseNumber(options) => options.text.clone(),
                other => panic!("{other:?}"),
            };
            let asking = AskingView::in_game(driver.engine(), decision.player, decision);
            return asking.and_then(|asking| asking.question).unwrap_or(own);
        }
        driver.pass().unwrap();
    }
    panic!("no question came");
}

fn cub() -> Arc<CardDefinition> {
    free_creature("Cub", 1, 1)
}

fn heal() -> Arc<CardDefinition> {
    card("Heal", "Sorcery", "You gain 3 life.")
}

#[rstest]
#[case::a_counter(
    &on_entering(r#"{"PutCounters":{"on":"Triggering","counter":"+1/+1"}}"#),
    cub(),
    "Put a +1/+1 counter on Cub?"
)]
#[case::tapped(
    &on_entering(r#"{"Tap":{"what":"Triggering"}}"#),
    cub(),
    "Tap Cub?"
)]
#[case::that_many_cards(
    "Whenever you gain life, you may draw that many cards.",
    heal(),
    "Draw 3 cards?"
)]
#[case::that_much_life(
    "Whenever you gain life, you may put that many +1/+1 counters on Herald.",
    heal(),
    "Put 3 +1/+1 counters on Herald?"
)]
#[case::a_number_of_the_cause(
    "Pantlaza, Sun-Favored",
    card("Hatchling", "Creature \u{2014} Dinosaur", "Flying"),
    "Discover 2?"
)]
#[case::the_card_looked_at(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other"],"to":"Battlefield"}},"effects":[{"LookAtTop":{"as":"top"}},{"May":{"effects":[{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{"tapped":true}}}}]}}]}}"#,
    cub(),
    "Put Forest onto the battlefield tapped?"
)]
fn a_question_names_what_it_is_about(
    #[case] rule: &str,
    #[case] cause: Arc<CardDefinition>,
    #[case] expected: &str,
    #[values(2, 4)] seats: usize,
) {
    assert_eq!(question(rule, cause, seats), expected);
}

#[rstest]
#[case::a_type(
    "Creature \u{2014} Bird",
    "As Totem enters, choose a creature type.\nOther creatures you control of the chosen type get +1/+1.",
    "Choose a creature type: other creatures you control of the chosen type get +1/+1."
)]
#[case::a_color(
    "Artifact",
    "As Totem enters, choose a color.\n{T}: Add one mana of the chosen color.",
    "Choose a color: add one mana of the chosen color."
)]
fn a_choice_a_card_keeps_is_asked_with_its_use(
    #[case] type_line: &str,
    #[case] text: &str,
    #[case] expected: &str,
    #[values(2, 4)] seats: usize,
) {
    assert_eq!(
        question("Flying", card("Totem", type_line, text), seats),
        expected
    );
}
