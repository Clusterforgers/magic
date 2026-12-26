//! Goal: a creature that can block several attackers owes a block to each one all must block, and may add others: Palace
//! Guard against one or two lured attackers and a plain one, at tables of two and three seats. A creature with one block
//! satisfies one of two.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::color::Color;
use mtg_engine::turn::Step;
use mtg_testkit::cards::creature;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_card, cle_table, cle_until};

const LURE: &str =
    r#"{"Rule":{"rule":{"Combat":{"who":"This","quirk":{"MustBeBlocked":"Every"}}}}}"#;

fn lured(name: &str) -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(LURE).unwrap();
    let card = creature(name, 1, &[Color::Green], 1, 1);
    Arc::new(Arc::unwrap_or_clone(card).with_rules(rules))
}

#[rstest]
#[case::the_lured_one(true, &["Lure A", "Bear"], &["Lure A"], true)]
#[case::the_lured_one_and_another(true, &["Lure A", "Bear"], &["Lure A", "Bear"], true)]
#[case::only_the_other(true, &["Lure A", "Bear"], &["Bear"], false)]
#[case::none(true, &["Lure A", "Bear"], &[], false)]
#[case::both_lured(true, &["Lure A", "Lure B", "Bear"], &["Lure A", "Lure B"], true)]
#[case::one_of_two(true, &["Lure A", "Lure B", "Bear"], &["Lure B"], false)]
#[case::one_of_two_and_another(true, &["Lure A", "Lure B", "Bear"], &["Lure A", "Bear"], false)]
#[case::all_three(true, &["Lure A", "Lure B", "Bear"], &["Lure A", "Bear", "Lure B"], true)]
#[case::one_block_for_one_of_two(false, &["Lure A", "Lure B", "Bear"], &["Lure B"], true)]
#[case::one_block_elsewhere(false, &["Lure A", "Lure B", "Bear"], &["Bear"], false)]
fn cle6_each_block_owed_is_made(
    #[case] many: bool,
    #[case] attackers: &[&str],
    #[case] blocked: &[&str],
    #[case] legal: bool,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let guard = if many {
        cle_card("palace_guard")
    } else {
        creature("Palace Guard", 1, &[Color::White], 1, 4)
    };
    let board = attackers.iter().map(|name| {
        ready(if name.starts_with("Lure") {
            lured(name)
        } else {
            creature(name, 1, &[Color::Green], 2, 2)
        })
    });
    let table = cle_table(seats, 0, vec![])
        .battlefield(0, board)
        .battlefield(1, [ready(guard)]);
    let mut driver = Driver::from_scenario(table)?;
    driver.pass_until(Step::DeclareAttackers)?;
    let attacks: Vec<(&str, usize)> = attackers.iter().map(|name| (*name, 1)).collect();
    driver.attack(&attacks)?;
    cle_until(&mut driver, |kind| {
        matches!(kind, mtg_engine::decision::DecisionKind::DeclareBlockers(_))
    })?;
    let blocks: Vec<(&str, &str)> = blocked.iter().map(|at| ("Palace Guard", *at)).collect();
    assert_eq!(driver.block(&blocks).is_ok(), legal);
    Ok(())
}
