//! Goal: from `DUO_SPREAD_FROM` a boss against exactly two heroes spreads its pressure by `DUO_CAP` and `DUO_LIFE_GAP`,
//! its fight plan and its game seat carry it, and a plan stored without one reads as none; other party sizes and older
//! runs keep the engine's default.

use std::sync::Arc;

use mtg_campaign::run::{CONTENT, DUO_SPREAD_FROM, WARBANDS_GROWN_FROM};
use mtg_campaign::scale::{DUO_CAP, DUO_LIFE_GAP};
use mtg_campaign::{Scale, content};
use mtg_engine::GameSetup;
use mtg_engine::format::Commander;
use mtg_engine::spotlight::Duo;
use rstest::rstest;

use crate::personality::first_fight;

#[rstest]
fn only_two_heroes_of_a_new_run_meet_the_spread(
    #[values(("warrens", 1), ("spire", 1), ("foundry", 3), ("gloamwood", 1))] theme: (&str, u8),
    #[values(1, 2, 3, 4, 6)] heroes: u8,
    #[values(WARBANDS_GROWN_FROM, DUO_SPREAD_FROM)] generation: u32,
) {
    let (theme, heat) = theme;
    let expected = (heroes == 2 && generation >= DUO_SPREAD_FROM).then_some(Duo {
        cap: DUO_CAP,
        life_gap: Some(DUO_LIFE_GAP),
        lull: None,
        whole_fight: false,
    });
    assert_eq!(Scale::duo(usize::from(heroes), generation), expected);
    let content = content().unwrap();
    let plan = first_fight(theme, heat, generation, heroes, 21);
    assert_eq!(plan.boss.duo, expected, "{theme} {heroes} {generation}");
    let heroes = usize::from(heroes);
    let land = || mtg_testkit::cards::land(mtg_core::color::Color::Green);
    let mut decks: Vec<Vec<_>> = (0..heroes)
        .map(|_| (0..40).map(|_| land()).collect())
        .collect();
    decks.push(crate::common::boss_deck(&plan));
    let setup = plan
        .apply(content, GameSetup::new(Arc::new(Commander), 4, decks))
        .unwrap();
    assert_eq!(setup.players[heroes].duo, expected);
    assert!(setup.players[..heroes].iter().all(|p| p.duo.is_none()));
}

#[test]
fn the_spread_is_new_tighter_than_the_default_and_optional_when_stored() {
    assert_eq!(CONTENT, DUO_SPREAD_FROM);
    assert_eq!(DUO_SPREAD_FROM, WARBANDS_GROWN_FROM + 1);
    assert!((50..mtg_engine::spotlight::DUO_CAP).contains(&DUO_CAP));
    let plan = first_fight("warrens", 1, CONTENT, 2, 21);
    let mut json = serde_json::to_value(&plan.boss).unwrap();
    let stored = json.as_object_mut().unwrap();
    assert!(stored.remove("duo").is_some());
    let read: mtg_campaign::BossSeat = serde_json::from_value(json).unwrap();
    assert_eq!(read.duo, None);
}
