//! Goal: from `DUO_SPREAD_FROM` a boss against exactly two heroes sets the tighter share cap `DUO_CAP` (its fight plan
//! and its game seat carry it, a plan stored without one reads as none), and a boss of a theme that eases its bosses
//! for two (the Warrens) draws Supplies in place of Reinforcements and starts with `DUO_BOSS_LIFE`; other party sizes,
//! other themes and older runs meet the boss of generation 22.

use std::sync::Arc;

use mtg_campaign::run::{CONTENT, DUO_SPREAD_FROM, WARBANDS_GROWN_FROM};
use mtg_campaign::scale::{DUO_BOSS_LIFE, DUO_CAP, REINFORCEMENT, SUPPLIES};
use mtg_campaign::{Scale, content};
use mtg_engine::GameSetup;
use mtg_engine::format::Commander;
use rstest::rstest;

use crate::personality::first_fight;

#[rstest]
fn only_two_heroes_of_a_new_run_meet_the_eased_boss(
    #[values(("warrens", 1), ("spire", 1), ("foundry", 3), ("gloamwood", 1))] theme: (&str, u8),
    #[values(1, 2, 3, 4, 6)] heroes: u8,
    #[values(WARBANDS_GROWN_FROM, DUO_SPREAD_FROM)] generation: u32,
) {
    let (theme, heat) = theme;
    let expected = (heroes == 2 && generation >= DUO_SPREAD_FROM).then_some(DUO_CAP);
    assert_eq!(Scale::duo_cap(usize::from(heroes), generation), expected);
    let content = content().unwrap();
    let plan = first_fight(theme, heat, generation, heroes, 21);
    assert_eq!(plan.boss.duo_cap, expected, "{theme} {heroes} {generation}");
    // Against two heroes a Warrens boss draws Supplies in place of Reinforcements and starts with more life; every other
    // boss is the one of the generation before.
    let older = first_fight(theme, heat, WARBANDS_GROWN_FROM, heroes, 21).boss;
    let eases = content.theme(theme).unwrap().boss_eased_for_two;
    assert_eq!(eases, theme == "warrens");
    let duo = expected.is_some() && eases;
    assert_eq!(Scale::eased(usize::from(heroes), generation, eases), duo);
    let swapped: Vec<String> = older
        .reinforcements
        .iter()
        .map(|card| {
            if duo && card == REINFORCEMENT {
                SUPPLIES.to_owned()
            } else {
                card.clone()
            }
        })
        .collect();
    assert_eq!(plan.boss.reinforcements, swapped);
    assert_eq!(plan.boss.relics, older.relics);
    assert_eq!(plan.boss.life, if duo { DUO_BOSS_LIFE } else { older.life });
    assert_eq!(
        plan.boss.life,
        Scale::boss_life_in(usize::from(heroes), duo)
    );
    let heroes = usize::from(heroes);
    let land = || mtg_testkit::cards::land(mtg_core::color::Color::Green);
    let mut decks: Vec<Vec<_>> = (0..heroes)
        .map(|_| (0..40).map(|_| land()).collect())
        .collect();
    decks.push(crate::common::boss_deck(&plan));
    let setup = plan
        .apply(content, GameSetup::new(Arc::new(Commander), 4, decks))
        .unwrap();
    assert_eq!(setup.players[heroes].duo_cap, expected);
    assert!(setup.players[..heroes].iter().all(|p| p.duo_cap.is_none()));
}

#[test]
fn the_duo_cap_is_new_tighter_than_the_default_and_optional_when_stored() {
    assert_eq!(CONTENT, DUO_SPREAD_FROM);
    assert_eq!(DUO_SPREAD_FROM, WARBANDS_GROWN_FROM + 1);
    assert!((50..mtg_engine::spotlight::DUO_CAP).contains(&DUO_CAP));
    let plan = first_fight("warrens", 1, CONTENT, 2, 21);
    let mut json = serde_json::to_value(&plan.boss).unwrap();
    let stored = json.as_object_mut().unwrap();
    assert!(stored.remove("duo_cap").is_some());
    let read: mtg_campaign::BossSeat = serde_json::from_value(json).unwrap();
    assert_eq!(read.duo_cap, None);
}
