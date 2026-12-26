//! Goal: targets "of the creature type of your choice" share one creature type (Selective Snare): any group with a type
//! in common is taken, at tables of two and three seats, a group in which only pairs share one is refused, a creature
//! with every type joins any group, one with none is no target, and X is at most the largest group.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::Subtype;
use mtg_core::color::Color;
use mtg_engine::choose::NumberChoice;
use mtg_engine::choose::Target;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::zones::Zone;
use mtg_testkit::cards::creature;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_answer, cle_card, cle_settle, cle_table};
use crate::common::pid;

fn typed(name: &str, types: &[&str]) -> Arc<CardDefinition> {
    let mut card = Arc::unwrap_or_clone(creature(name, 1, &[Color::Red], 1, 1));
    card.subtypes = types.iter().map(|kind| Subtype((*kind).into())).collect();
    Arc::new(card)
}

/// Selective Snare asked for `x` targets beside a Goblin Wizard, a Goblin Warrior, an Elf Wizard, a creature without a
/// type and, with `every`, one of every type.
fn asked(seats: usize, x: u32, every: bool) -> Result<Driver, ScriptError> {
    let mut board = vec![
        ready(typed("Caster", &["Goblin", "Wizard"])),
        ready(typed("Raider", &["Goblin", "Warrior"])),
        ready(typed("Sage", &["Elf", "Wizard"])),
        ready(typed("Blank", &[])),
    ];
    if every {
        board.push(ready(card("Universal Automaton").unwrap()));
    }
    let table = cle_table(seats, 4, vec![cle_card("selective_snare")]).battlefield(1, board);
    let mut driver = Driver::from_scenario(table)?;
    driver.begin_cast("Selective Snare")?;
    while !matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        match driver.decision()?.kind {
            DecisionKind::ChooseNumber(_) => {
                driver.answer(Answer::ChooseNumber(NumberChoice::Number(x)))?;
            }
            _ => cle_answer(&mut driver)?,
        }
    }
    Ok(driver)
}

#[rstest]
#[case::two_goblins(false, &["Caster", "Raider"], true)]
#[case::two_wizards(false, &["Sage", "Caster"], true)]
#[case::nothing_in_common(false, &["Raider", "Sage"], false)]
#[case::only_pairs_share(true, &["Caster", "Raider", "Sage"], false)]
#[case::every_type_joins(true, &["Raider", "Caster", "Universal Automaton"], true)]
#[case::every_type_joins_no_unlike_pair(true, &["Raider", "Sage", "Universal Automaton"], false)]
fn cle6_the_targets_share_a_type(
    #[case] every: bool,
    #[case] chosen: &[&str],
    #[case] legal: bool,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = asked(seats, u32::try_from(chosen.len()).unwrap(), every)?;
    let targets: Vec<Target> = chosen
        .iter()
        .map(|name| driver.target_named(name).unwrap())
        .collect();
    assert_eq!(driver.choose_targets(&targets).is_ok(), legal);
    if legal {
        cle_settle(&mut driver)?;
        let hand = crate::common::names(driver.state(), Zone::Hand(pid(1)));
        assert!(chosen.iter().all(|name| hand.iter().any(|n| n == name)));
        assert_eq!(hand.len(), chosen.len());
    }
    Ok(())
}

/// The creature without a type is never offered, and X = 3 without a common type of three cannot be announced.
#[rstest]
fn cle6_what_is_offered(#[values(2, 3)] seats: usize) -> Result<(), ScriptError> {
    let driver = asked(seats, 1, false)?;
    let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind else {
        panic!("no targets asked");
    };
    assert_eq!(options.legal.len(), 3);
    assert!(!options.legal.contains(&driver.target_named("Blank")?));
    assert!(asked(seats, 3, false).is_err());
    Ok(())
}
