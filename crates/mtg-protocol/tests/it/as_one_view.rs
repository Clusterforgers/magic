//! Goal: the question about each of several cards tells the player asked how many belong together, which card each
//! is about and how many yeses can be paid for; a question asked with the one its answer leads to says which, and a
//! search the two places in the words of the card; a question that stands alone says nothing of it. The targets of several kinds are sent each with its own question, where
//! a page that does not know them still reads the first.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_engine::DecisionKind;
use mtg_engine::resolve::{AsOne, Then};
use mtg_engine::turn::Step;
use mtg_protocol::AskingView;
use mtg_testkit::bot::RandomBot;
use mtg_testkit::cards::{cost, forest, free_creature};
use mtg_testkit::corpus::card;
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

#[rstest]
#[case::how_much("Minds Aglow", 'n', &[])]
#[case::the_targets_of_x("Curse of the Swine", 't', &[])]
#[case::the_cards_of_a_cost("Plumb the Forbidden", 'c', &[])]
#[case::two_places("Cultivate", 's', &["onto the battlefield tapped", "into your hand"])]
#[case::the_target_of_a_mode("Simic Charm", 'h', &[])]
#[case::the_target_of_a_way_to_cast("Cyclonic Rift", 'h', &[])]
#[case::a_card_that_pays_and_a_target("Jinxed Idol", 'a', &[])]
#[case::two_places_again("Peregrination", 's', &["onto the battlefield tapped", "into your hand"])]
fn a_question_says_what_its_answer_leads_to(
    #[case] name: &str,
    #[case] then: char,
    #[case] places: &[&str],
) {
    let lands =
        ["Forest", "Island", "Swamp"].map(|land| (0..4).map(move |_| ready(card(land).unwrap())));
    let mut engine = Scenario::new(2)
        .at(2, 0, Step::Main1)
        .hand(0, [card(name).unwrap()])
        .battlefield(0, lands.into_iter().flatten())
        .battlefield(0, (0..3).map(|_| ready(free_creature("Ox", 2, 2))))
        .battlefield(1, (0..2).map(|_| ready(free_creature("Bear", 2, 2))))
        .library(0, (0..9).map(|_| forest()))
        .library(1, (0..9).map(|_| forest()))
        .build()
        .unwrap();
    let mut bot = RandomBot::new(3, 0).favouring(name);
    while engine.as_one().is_none() {
        let decision = engine.decision().unwrap().clone();
        let answer = bot.choose_in(&decision, engine.state());
        engine.apply(answer).unwrap();
    }
    let decision = engine.decision().unwrap().clone();
    let view = AskingView::in_game(&engine, decision.player, &decision).unwrap();
    let led = match view.as_one.as_ref().unwrap().then.as_deref().unwrap() {
        Then::Number(_) => 'n',
        Then::Targets(_) => 't',
        Then::Split(_) => 's',
        Then::Cards(_) => 'c',
        Then::Others(_) => 'o',
        Then::Choices(_) => 'h',
        Then::Target(_) => 'a',
    };
    assert_eq!(
        (led, view.places.as_slice()),
        (
            then,
            &*places.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>()
        )
    );
}

#[rstest]
#[case::four_kinds("Decimate", &["Destroy target creature.", "Destroy target enchantment.", "Destroy target land."])]
#[case::two_kinds("Plague Spores", &["Destroy target land."])]
#[case::one_kind("Doom Blade", &[])]
fn targets_asked_for_together_each_have_their_question(
    #[case] name: &str,
    #[case] questions: &[&str],
) {
    let lands = ["Forest", "Mountain", "Swamp"].map(|land| (0..4).map(move |_| land));
    let kinds = ["Sol Ring", "Propaganda", "Grizzly Bears", "Grizzly Bears"];
    let mut engine = Scenario::new(2)
        .at(2, 0, Step::Main1)
        .hand(0, [card(name).unwrap()])
        .battlefield(
            0,
            (lands.into_iter().flatten().chain(kinds)).map(|name| ready(card(name).unwrap())),
        )
        .library(0, (0..9).map(|_| forest()))
        .library(1, (0..9).map(|_| forest()))
        .build()
        .unwrap();
    let mut bot = RandomBot::new(3, 0).favouring(name);
    let decision = loop {
        let decision = engine.decision().unwrap().clone();
        if matches!(decision.kind, DecisionKind::ChooseTargets(_)) {
            break decision;
        }
        let answer = bot.choose_in(&decision, engine.state());
        engine.apply(answer).unwrap();
    };
    let view = AskingView::in_game(&engine, decision.player, &decision).unwrap();
    let asked: Vec<_> = (view.later.iter())
        .map(|one| one.question.as_deref().unwrap_or_default())
        .collect();
    assert_eq!(asked, questions);
    let clauses: BTreeSet<_> = (view.later.iter())
        .map(|one| one.clause)
        .chain([view.clause])
        .collect();
    assert!(
        !clauses.contains(&None),
        "each kind has its words: {clauses:?}"
    );
    assert_eq!(clauses.len(), questions.len() + 1, "and words of its own");
    let sent = serde_json::to_value(&view).unwrap();
    assert_eq!(sent.get("later").is_some(), !questions.is_empty());
    assert_eq!(sent.get("as_one"), None, "an older page reads none of it");
    assert_eq!(serde_json::from_value::<AskingView>(sent).unwrap(), view);
}
