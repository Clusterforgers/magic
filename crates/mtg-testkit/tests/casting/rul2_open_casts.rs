//! Goal: a spell is offered exactly when some way to announce it can be finished: a legendary sorcery with a legendary creature or planeswalker, a spell whose targets are legal only once it is kicked with the mana for the kicker, modes with a cost of their own paid beside a free cast, and a land face from a graveyard with a permission; what is offered is never taken back.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::PresetPermanent;
use mtg_engine::decision::{DecisionKind, PriorityOptions};
use mtg_engine::events::Event;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// `n` permanents of each `(name, n)`.
fn board(cards: &[(&str, usize)]) -> Vec<PresetPermanent> {
    cards
        .iter()
        .flat_map(|(name, n)| std::iter::repeat_n(*name, *n))
        .map(|name| ready(card(name).unwrap()))
        .collect()
}

fn offered(driver: &Driver) -> PriorityOptions {
    match &driver.decision().unwrap().kind {
        DecisionKind::Priority(options) => PriorityOptions::clone(options),
        other => panic!("priority was expected: {other:?}"),
    }
}

#[rstest]
#[case::legendary_without_a_legend("Urza's Ruinous Blast", &[("Plains", 5), ("Grizzly Bears", 1)], &[], false)]
#[case::legendary_with_one("Urza's Ruinous Blast", &[("Plains", 5), ("Sauron, the Dark Lord", 1)], &[], true)]
#[case::legendary_with_one_of_another("Urza's Ruinous Blast", &[("Plains", 5)], &[("Sauron, the Dark Lord", 1)], false)]
#[case::legendary_with_a_planeswalker("Urza's Ruinous Blast", &[("Plains", 5), ("Jace Beleren", 1)], &[], true)]
#[case::kicked_alone_has_a_target("Tear Asunder", &[("Forest", 3), ("Swamp", 1)], &[("Grizzly Bears", 1)], true)]
#[case::the_kicker_is_too_much("Tear Asunder", &[("Forest", 2), ("Swamp", 1)], &[("Grizzly Bears", 1)], false)]
#[case::unkicked_has_a_target("Tear Asunder", &[("Forest", 2)], &[("Sol Ring", 1)], true)]
#[case::no_mode_is_paid("Final Showdown", &[("Plains", 1)], &[], false)]
#[case::one_mode_is_paid("Final Showdown", &[("Plains", 2)], &[], true)]
#[case::free_its_mode_is_not("Final Showdown", &[("Omniscience", 1)], &[], false)]
#[case::free_its_mode_is_paid("Final Showdown", &[("Omniscience", 1), ("Mountain", 1)], &[], true)]
fn a_spell_is_offered_when_it_can_be_announced(
    #[case] spell: &str,
    #[case] mine: &[(&str, usize)],
    #[case] theirs: &[(&str, usize)],
    #[case] castable: bool,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .battlefield(0, board(mine))
            .battlefield(seats - 1, board(theirs))
            .hand(0, vec![card(spell).unwrap()]),
    )?;
    assert_eq!(!offered(&driver).castable.is_empty(), castable);
    if castable {
        driver.begin_cast(spell)?;
        assert!(
            !driver
                .engine()
                .events()
                .iter()
                .any(|event| matches!(event, Event::AnnouncementRewound { .. })),
            "the cast is taken back"
        );
    }
    Ok(())
}

#[rstest]
#[case::without_a_permission(&[("Swamp", 1)], 0)]
#[case::with_a_permission(&[("Crucible of Worlds", 1)], 1)]
fn the_land_face_of_a_card_in_the_graveyard_is_offered(
    #[case] mine: &[(&str, usize)],
    #[case] faces: usize,
) -> Result<(), ScriptError> {
    let driver = Driver::from_scenario(
        Scenario::new(2)
            .battlefield(0, board(mine))
            .graveyard(0, vec![card("Malakir Rebirth // Malakir Mire").unwrap()]),
    )?;
    assert_eq!(offered(&driver).faces.len(), faces);
    assert_eq!(offered(&driver).castable, []);
    Ok(())
}
