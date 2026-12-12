//! Goal: from `DUO_SUPPLIES_FROM` a theme's Supplies (the Foundry's) come against three or more heroes only and as
//! Warbands, so a Foundry boss against two heroes loses them and one against three or more trades them for Warbands,
//! and is otherwise the boss of generation 23; other party sizes, other themes and older runs are unchanged.

use mtg_campaign::Scale;
use mtg_campaign::run::{CONTENT, DUO_SPREAD_FROM, DUO_SUPPLIES_FROM, THEME_SUPPLIES_FROM};
use mtg_campaign::scale::{SUPPLIES, WARBAND};
use proptest::prelude::*;
use rstest::rstest;

use crate::personality::first_fight;

fn count(cards: &[String], id: &str) -> usize {
    cards.iter().filter(|card| *card == id).count()
}

#[rstest]
fn a_foundry_boss_trades_its_supplies(
    #[values(("warrens", 1), ("spire", 1), ("foundry", 3), ("gloamwood", 1))] theme: (&str, u8),
    #[values(1, 2, 3, 4, 6)] heroes: u8,
) {
    let (theme, heat) = theme;
    let older = first_fight(theme, heat, DUO_SPREAD_FROM, heroes, 21).boss;
    let mut now = first_fight(theme, heat, DUO_SUPPLIES_FROM, heroes, 21).boss;
    let lost = usize::from(theme == "foundry" && heroes >= 2);
    let gained = usize::from(theme == "foundry" && heroes >= 3);
    assert_eq!(
        count(&now.reinforcements, SUPPLIES) + lost,
        count(&older.reinforcements, SUPPLIES),
        "{theme} {heroes}"
    );
    assert_eq!(
        count(&now.reinforcements, WARBAND),
        count(&older.reinforcements, WARBAND) + gained,
        "{theme} {heroes}"
    );
    now.reinforcements.clone_from(&older.reinforcements);
    assert_eq!(now, older, "{theme} {heroes}");
}

proptest! {
    #[test]
    fn theme_supplies_need_three_heroes_and_come_as_warbands_from_their_generation(
        heroes in 1usize..7,
        generation in THEME_SUPPLIES_FROM..=CONTENT,
        supplies in 0usize..3,
        relics in 0usize..7,
    ) {
        let with = Scale::theme_reinforcements(heroes, generation, (supplies, None), (relics, false));
        let without = Scale::theme_reinforcements(heroes, generation, (0, None), (relics, false));
        let (least, card) = if generation >= DUO_SUPPLIES_FROM { (3, WARBAND) } else { (2, SUPPLIES) };
        let added = if heroes >= least { supplies } else { 0 };
        prop_assert_eq!(with.len(), without.len() + added);
        prop_assert_eq!(count(&with, card), count(&without, card) + added);
    }
}

#[test]
fn duo_supplies_is_the_current_generation() {
    assert_eq!(CONTENT, DUO_SUPPLIES_FROM);
    assert_eq!(DUO_SUPPLIES_FROM, DUO_SPREAD_FROM + 1);
}
