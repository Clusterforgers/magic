//! Goal: a rule reaches what its words name and no more: a cost that is less for "spells you cast" is less for its controller alone and only for the spell its words count, "activated abilities of artifacts your opponents control" are their mana abilities too and never your own, and what "the next creature spell you cast this turn" gets goes to that spell alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::card::Card;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_testkit::cards::{cost, creature, forest, free_creature};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// A free card of this type with the abilities of the draft, or of its rules file once the compiler reads it.
fn drafted(slug: &str, kind: CardType) -> Arc<CardDefinition> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let draft = crates.join(format!("mtg-cli/drafts/{slug}.json"));
    let rules = crates.join(format!("mtg-cards/cards/{slug}.json"));
    let path = if draft.exists() { draft } else { rules };
    let card: Card = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let base = CardDefinition::new(slug)
        .with_type(kind)
        .with_mana_cost(cost(0, &[]));
    let all = card.faces.into_iter().flat_map(|face| face.abilities);
    Arc::new(all.fold(base, CardDefinition::with_rules))
}

fn castable(driver: &Driver, name: &str) -> bool {
    let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
        panic!("no priority");
    };
    let named =
        |id: &mtg_core::ids::ObjectId| driver.state().object(*id).unwrap().card().name == name;
    options.castable.iter().any(named)
}

/// Seat 0 controls the card; the active `caster` has one Forest, `before` free spells it casts first and a creature for {2}.
#[rstest]
#[case::nylea_yours("nylea_keen_eyed", 0, 0, true)]
#[case::nylea_theirs("nylea_keen_eyed", 1, 0, false)]
#[case::monk_first("monk_class", 0, 0, false)]
#[case::monk_second("monk_class", 0, 1, true)]
#[case::monk_third("monk_class", 0, 2, false)]
#[case::monk_second_of_theirs("monk_class", 1, 1, false)]
fn a_cost_is_less_for_the_spells_the_words_name(
    #[case] slug: &str,
    #[case] caster: usize,
    #[case] before: usize,
    #[case] less: bool,
) {
    let mut hand = vec![free_creature("Free", 1, 1); before];
    hand.push(creature("Bear", 2, &[], 2, 2));
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, caster, Step::Main1)
            .battlefield(0, [ready(drafted(slug, CardType::Enchantment))])
            .battlefield(caster, [ready(forest())])
            .hand(caster, hand),
    )
    .unwrap();
    for _ in 0..before {
        driver.cast("Free").unwrap();
        while !driver.state().stack().is_empty() {
            driver.pass().unwrap();
        }
    }
    assert_eq!(castable(&driver, "Bear"), less);
}

#[rstest]
#[case::yours(0, true)]
#[case::theirs(1, false)]
fn karn_stops_the_mana_abilities_of_the_opponents_artifacts(
    #[case] seat: usize,
    #[case] taps: bool,
) {
    let karn = drafted("karn_the_great_creator", CardType::Enchantment);
    let driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, seat, Step::Main1)
            .battlefield(0, [ready(karn)])
            .battlefield(seat, [ready(card("Sol Ring").unwrap()), ready(forest())]),
    )
    .unwrap();
    let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
        panic!("no priority");
    };
    let sources: Vec<_> = options
        .mana_abilities
        .iter()
        .map(|option| option.source.object)
        .collect();
    assert_eq!(sources.contains(&driver.id_of("Sol Ring").unwrap()), taps);
    assert!(sources.contains(&driver.id_of("Forest").unwrap()));
}

#[test]
fn savage_summoning_gives_its_counter_to_the_next_creature_spell_alone() {
    let mut driver = Driver::from_scenario(Scenario::new(2).at(3, 1, Step::Upkeep).hand(
        0,
        [
            drafted("savage_summoning", CardType::Instant),
            free_creature("First", 1, 1),
            free_creature("Second", 1, 1),
        ],
    ))
    .unwrap();
    let mine = |driver: &mut Driver| {
        while driver.decision().unwrap().player != pid(0) {
            driver.pass().unwrap();
        }
    };
    let settle = |driver: &mut Driver| {
        while !driver.state().stack().is_empty() {
            driver.pass().unwrap();
        }
    };
    mine(&mut driver);
    assert!(!castable(&driver, "First"));
    driver.cast("savage_summoning").unwrap();
    settle(&mut driver);
    mine(&mut driver);
    driver.cast("First").unwrap();
    settle(&mut driver);
    mine(&mut driver);
    assert!(!castable(&driver, "Second"), "the flash went to the first");
    let first = driver
        .state()
        .object(driver.id_of("First").unwrap())
        .unwrap();
    let counters = first
        .permanent()
        .unwrap()
        .counters_of(&CounterKind::PlusOnePlusOne);
    assert_eq!(counters, 1);
}
