//! Goal: an order question names an ability that something else gave after the permanent that has it, and says what it does in the words of the card that gave it, for an ability a permanent gives as long as it lies there and for one a spell or ability gives until end of turn.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_engine::Answer;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::{DecisionKind, PayChoice};
use mtg_engine::turn::Step;
use mtg_testkit::cards::swamp;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

/// The attackers named by `attackers` attack beside what `beside` puts into play; every question before the first one
/// about an order that holds `words` is answered the plain way. Returns each entry's source by name with its words.
fn asked(attackers: &[&str], beside: &[&str], seats: usize, last: Step) -> Vec<(String, String)> {
    let named = |names: &[&str]| -> Vec<Arc<CardDefinition>> {
        names.iter().map(|name| card(name).unwrap()).collect()
    };
    let mut mine = named(attackers);
    mine.extend(named(beside));
    let mut scenario = Scenario::new(seats)
        .at(3, 0, Step::Main1)
        .battlefield(0, mine.into_iter().map(ready).collect::<Vec<_>>());
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..5).map(|_| swamp()));
    }
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.pass_until(Step::DeclareAttackers).unwrap();
    let attacks: Vec<(&str, usize)> = attackers.iter().map(|name| (*name, 1)).collect();
    driver.attack(&attacks).unwrap();
    let mut seen = Vec::new();
    for _ in 0..80 {
        if driver.state().turn().step() > last {
            break;
        }
        match driver.decision().unwrap().kind.clone() {
            DecisionKind::OrderTriggers(options) => {
                for entry in &options.triggers {
                    let source = driver.state().object(entry.source.id).unwrap();
                    seen.push((source.card().name.clone(), entry.text.clone()));
                }
                let order: Vec<usize> = (0..options.triggers.len()).collect();
                driver.order_triggers(&order).unwrap();
            }
            DecisionKind::ChooseTargets(options) => {
                driver.choose_targets(&[options.legal[0]]).unwrap();
            }
            DecisionKind::YesNo(_) => {
                driver.answer(Answer::YesNo(YesNoChoice(false))).unwrap();
            }
            DecisionKind::PayMana(_) => {
                driver.answer(Answer::PayMana(PayChoice::Auto)).unwrap();
            }
            DecisionKind::DeclareBlockers(_) => {
                driver.block(&[]).unwrap();
            }
            _ => {
                driver.pass().unwrap();
            }
        }
    }
    seen
}

#[rstest]
#[case::given_by_a_permanent(
    &["Grizzly Bears", "Elvish Mystic"],
    &["Grothama, All-Devouring"],
    Step::DeclareAttackers,
    "Grizzly Bears",
    "You may have it fight Grothama, All-Devouring."
)]
#[case::given_until_end_of_turn(
    &["Thieving Magpie"],
    &["Family's Favor"],
    Step::CombatDamage,
    "Thieving Magpie",
    "Remove a shield counter from it. If you do, draw a card."
)]
fn a_given_ability_is_named_after_what_has_it_and_worded_by_what_gave_it(
    #[case] attackers: &[&str],
    #[case] beside: &[&str],
    #[case] last: Step,
    #[case] bearer: &str,
    #[case] words: &str,
    #[values(2, 3)] seats: usize,
) {
    let seen = asked(attackers, beside, seats, last);
    assert!(
        seen.contains(&(bearer.to_owned(), words.to_owned())),
        "{seen:#?}"
    );
}
