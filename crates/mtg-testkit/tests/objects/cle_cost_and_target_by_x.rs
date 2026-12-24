//! Goal: one X that both the sacrifice of a cost and the target read (Sidisi, Regent of the Mire: "mana value X" and "X
//! plus 1"; Scrap Welder: "less than X"; CR 107.3a, 601.2b): the ability offers exactly the X for which a permanent to
//! sacrifice and a card to return both exist, is not offered without such a pair, takes a token as mana value 0, sacrifices
//! only a permanent of that mana value, and leaves the graveyards of others alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_engine::choose::NumberChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{creature, free_creature};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_card, cle_count, cle_settle};
use crate::common::pid;

const SIDISI: &str = "Sidisi, Regent of the Mire";
const WELDER: &str = "Scrap Welder";

/// A creature or an artifact of the mana value, named for it.
fn of_value(prefix: &str, value: u32, kind: CardType) -> Arc<CardDefinition> {
    let name = format!("{prefix} {value}");
    if kind == CardType::Artifact {
        let cost = mtg_testkit::cards::cost(value, &[]);
        return Arc::new(
            CardDefinition::new(&name)
                .with_type(kind)
                .with_mana_cost(cost),
        );
    }
    match value {
        0 => free_creature(&name, 1, 1),
        value => creature(&name, value - 1, &[Color::Black], 1, 1),
    }
}

/// The engine of `slug` under seat 0 with permanents of the mana values `held` and cards of those of `buried` in seat 0's
/// graveyard; seat 1's graveyard has a card of every value.
fn table(slug: &str, seats: usize, held: &[u32], buried: &[u32]) -> Driver {
    let kind = if slug == "scrap_welder" {
        CardType::Artifact
    } else {
        CardType::Creature
    };
    let mut ours = vec![ready(cle_card(slug))];
    ours.extend(held.iter().map(|v| ready(of_value("Held", *v, kind))));
    let scenario = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .battlefield(0, ours)
        .graveyard(0, buried.iter().map(|v| of_value("Buried", *v, kind)))
        .graveyard(1, (0..8).map(|v| of_value("Theirs", v, kind)));
    Driver::from_scenario(scenario).unwrap()
}

/// The values of X offered.
fn offered(driver: &Driver) -> Vec<u32> {
    let DecisionKind::ChooseNumber(options) = &driver.decision().unwrap().kind else {
        panic!("X is asked: {:?}", driver.decision().unwrap().kind);
    };
    (options.min..=options.max.expect("X has a limit"))
        .filter(|x| !options.except.contains(x))
        .collect()
}

#[rstest]
#[case::two_pairs(&[1, 3], &[2, 4, 7], &[1, 3])]
#[case::one_pair(&[0, 1, 5], &[1, 3], &[0])]
#[case::no_pair(&[1, 3], &[1, 3, 5], &[])]
#[case::nothing_buried(&[1, 3], &[], &[])]
#[case::nothing_held(&[], &[5], &[])]
fn cle_sidisi_offers_the_x_that_fits(
    #[case] held: &[u32],
    #[case] buried: &[u32],
    #[case] fits: &[u32],
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let driver = table("sidisi_regent_of_the_mire", seats, held, buried);
    let on_offer = driver.offered_abilities(SIDISI)?;
    assert_eq!(on_offer.is_empty(), fits.is_empty(), "{on_offer:?}");
    for x in fits {
        let mut driver = table("sidisi_regent_of_the_mire", seats, held, buried);
        driver.begin_ability(SIDISI, 0)?;
        // A single value is taken without a question.
        if fits.len() > 1 {
            assert_eq!(offered(&driver), fits);
            driver.answer(Answer::ChooseNumber(NumberChoice::Number(*x)))?;
        }
        cle_settle(&mut driver)?;
        assert_eq!(cle_all(&driver, &format!("Held {x}")).len(), 0);
        assert_eq!(cle_all(&driver, &format!("Buried {}", x + 1)).len(), 1);
        assert_eq!(cle_count(&driver, Zone::Graveyard(pid(1)), "Theirs 2"), 1);
    }
    Ok(())
}

#[rstest]
#[case::below_the_sacrifice(&[2, 4], &[0, 3], &[2, 4])]
#[case::only_the_larger(&[2, 4], &[3], &[4])]
#[case::equal_is_not_less(&[2], &[2], &[])]
#[case::nothing_is_less_than_zero(&[0], &[0], &[])]
fn cle_the_welder_returns_only_less(
    #[case] held: &[u32],
    #[case] buried: &[u32],
    #[case] fits: &[u32],
) -> Result<(), ScriptError> {
    let driver = table("scrap_welder", 3, held, buried);
    assert_eq!(
        driver.offered_abilities(WELDER)?.is_empty(),
        fits.is_empty()
    );
    for x in fits {
        let mut driver = table("scrap_welder", 3, held, buried);
        driver.begin_ability(WELDER, 0)?;
        // A single value is taken without a question.
        if fits.len() > 1 {
            assert_eq!(offered(&driver), fits);
            driver.answer(Answer::ChooseNumber(NumberChoice::Number(*x)))?;
        }
        cle_settle(&mut driver)?;
        assert_eq!(cle_all(&driver, &format!("Held {x}")).len(), 0);
        let back: usize = buried
            .iter()
            .map(|v| cle_all(&driver, &format!("Buried {v}")).len())
            .sum();
        assert_eq!(back, 1);
    }
    Ok(())
}
