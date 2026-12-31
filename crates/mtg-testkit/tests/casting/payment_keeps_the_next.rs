//! Goal: the payment the game proposes, and makes by itself, leaves the next spell of the payer castable where some payment as cheap does: over basics, dual lands, artifacts and lands with another use, for one color, two of a color and a card beside several, with a commander's tax counted; it leaves an enchanted land for last, taps no more and gives up nothing for it, changes nothing where no payment helps, and over random boards and hands never leaves fewer cards castable than the first payment found.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaCost;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PayOptions};
use mtg_engine::mana::propose;
use mtg_engine::mana_best::could_pay;
use mtg_engine::turn::Step;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::{Driver, ScriptError, ready};
use proptest::prelude::*;
use rstest::rstest;

use super::refusal_detail::{card, table};

const F: &str = "Forest";
const M: &str = "Mountain";
const P: &str = "Plains";
const U: &str = "Island";
/// {T}: Add {R} or {G}.
const GLADE: &str = "Cinder Glade";
/// Costs {3}.
const STONE: &str = "Worn Powerstone";
const BEARS: &str = "Grizzly Bears";
/// {W}, an instant.
const SWORDS: &str = "Swords to Plowshares";
/// {U}{U}.
const COUNTER: &str = "Counterspell";
const BOLT: &str = "Lightning Bolt";
const ANGEL: &str = "Serra Angel";

/// `name` cast from a hand that holds `hand` too, with `mine` on the battlefield, up to its payment.
fn paying(
    players: usize,
    name: &str,
    hand: &[&str],
    mine: &[&str],
    target: Option<&str>,
) -> Result<Driver, ScriptError> {
    let hand = std::iter::once(&name).chain(hand).map(|name| card(name));
    let mine = mine.iter().map(|name| ready(card(name))).collect();
    let mut driver = Driver::from_scenario(table(
        players,
        Step::Main1,
        hand.collect(),
        mine,
        Vec::new(),
    ))?;
    driver.begin_cast(name)?;
    if let Some(target) = target {
        let DecisionKind::ChooseTargets(asked) = &driver.decision()?.kind else {
            panic!("no targets asked");
        };
        let wanted = asked.legal.iter().copied().find(|legal| {
            legal.object().is_some_and(|object| {
                driver.state().object(object.id).unwrap().card().name == target
            })
        });
        driver.choose_targets(&[wanted.unwrap()])?;
    }
    driver.expect_decision(0, "pay-mana")?;
    Ok(driver)
}

fn asked(driver: &Driver) -> &PayOptions {
    match &driver.decision().unwrap().kind {
        DecisionKind::PayMana(options) => options,
        other => panic!("asks {}", other.name()),
    }
}

/// The names of what the proposal taps, in order.
fn proposed(driver: &Driver) -> Vec<String> {
    let payment = asked(driver).proposal.as_ref().unwrap();
    let name = |id| driver.state().object(id).unwrap().card().name.clone();
    let mut names: Vec<String> = payment.taps.iter().map(|tap| name(tap.object)).collect();
    names.sort();
    names
}

#[rstest]
#[case::a_color_of_one_land(STONE, &[SWORDS], &[P, U, U, U], &[U, U, U])]
#[case::whatever_the_order(STONE, &[SWORDS], &[U, U, U, P], &[U, U, U])]
#[case::two_of_a_color(STONE, &[COUNTER], &[U, U, P, P, P], &[P, P, P])]
#[case::two_of_the_rarer_color(STONE, &[COUNTER], &[P, P, P, P, U, U, F], &[P, P, P])]
#[case::beside_a_colored_part(BEARS, &[BOLT], &[M, F, F], &[F, F])]
#[case::a_dual_land_stays_for_its_color(BEARS, &[BOLT], &[GLADE, F, F], &[F, F])]
#[case::the_dual_land_left_casts_it_as_well(BEARS, &[BOLT], &[M, GLADE, F], &[F, M])]
#[case::two_cards_of_different_colors(STONE, &[BOLT, COUNTER], &[M, U, U, F, F, F], &[F, F, F])]
#[case::two_cards_beside_colorless_lands(
    "Hedron Archive",
    &[SWORDS, "Murder"],
    &["Wastes", "Wastes", "Wastes", "Wastes", P, "Swamp", "Swamp", "Swamp"],
    &["Wastes", "Wastes", "Wastes", "Wastes"]
)]
#[case::the_most_common_color_goes_first(STONE, &[BEARS, SWORDS], &[F, M, P, F, F, "Sol Ring"], &[F, F, M])]
#[case::of_two_cards_the_one_in_reach(STONE, &[ANGEL, BOLT], &[M, F, F, F], &[F, F, F])]
fn the_next_spell_stays_castable(
    #[values(2, 4)] players: usize,
    #[case] name: &str,
    #[case] hand: &[&str],
    #[case] mine: &[&str],
    #[case] tapped: &[&str],
) -> Result<(), ScriptError> {
    let mut driver = paying(players, name, hand, mine, None)?;
    let mut expected: Vec<&str> = tapped.to_vec();
    expected.sort_unstable();
    assert_eq!(proposed(&driver), expected);
    // What the game pays by itself is what it proposes.
    let sources = asked(&driver).proposal.clone().unwrap().taps;
    driver.answer(Answer::PayMana(PayChoice::Auto))?;
    for tap in sources {
        let permanent = driver.state().object(tap.object).unwrap().permanent();
        assert!(permanent.unwrap().tapped());
    }
    Ok(())
}

#[rstest]
#[case::an_aura_on_a_land("Wild Growth", F, &[F, "Cinder Glade"], &["Cinder Glade"])]
#[case::the_only_land_pays_all_the_same("Wild Growth", F, &[F], &[F])]
fn the_land_an_aura_targets_is_tapped_last(
    #[case] name: &str,
    #[case] target: &str,
    #[case] mine: &[&str],
    #[case] tapped: &[&str],
) -> Result<(), ScriptError> {
    let driver = paying(2, name, &[], mine, Some(target))?;
    assert_eq!(proposed(&driver), tapped);
    Ok(())
}

/// The proposal costs nothing more for the card in the hand: the land with an ability of its own, the artifact and the
/// Treasure stay, as they do with an empty hand.
#[rstest]
#[case::a_land_with_a_use(BEARS, &["Sol Ring"], &[F, F, "Mutavault"])]
#[case::an_artifact(BEARS, &["Sol Ring"], &[F, M, "Mind Stone"])]
#[case::a_petal(BOLT, &[SWORDS], &[M, "Lotus Petal", BEARS])]
#[case::nothing_would_help(BEARS, &[ANGEL], &[F, M, P])]
fn nothing_dearer_is_given_for_it(
    #[case] name: &str,
    #[case] hand: &[&str],
    #[case] mine: &[&str],
) -> Result<(), ScriptError> {
    let target = (name == BOLT).then_some(BEARS);
    let alone = proposed(&paying(2, name, &[], mine, target)?);
    assert_eq!(proposed(&paying(2, name, hand, mine, target)?), alone);
    Ok(())
}

const SOURCES: [&str; 11] = [
    F,
    F,
    M,
    P,
    U,
    U,
    GLADE,
    "Mutavault",
    "Mind Stone",
    "Sol Ring",
    "Izzet Signet",
];
const HAND: [&str; 7] = [BOLT, SWORDS, COUNTER, ANGEL, BEARS, STONE, "Hedron Archive"];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(160))]

    #[test]
    fn no_fewer_cards_stay_castable(
        spell in 0..3usize,
        hand in prop::collection::vec(0..HAND.len(), 0..5),
        picks in prop::collection::vec(0..SOURCES.len(), 1..9),
    ) {
        let mine: Vec<&str> = picks.iter().map(|at| SOURCES[*at]).collect();
        let hand: Vec<&str> = hand.iter().map(|at| HAND[*at]).collect();
        let name = [BEARS, STONE, "Hedron Archive"][spell];
        // A spell these sources cannot pay for asks nothing.
        let Ok(driver) = paying(2, name, &hand, &mine, None) else { return Ok(()) };
        let options = asked(&driver);
        let first = propose(
            &options.cost, &options.pool, &options.sources, options.help(), options.life, &options.spend,
        );
        // A second copy counts for nothing: what is left is counted for one spell at a time.
        let hand_once: BTreeSet<&str> = hand.iter().copied().collect();
        let costs: Vec<ManaCost> = hand_once
            .into_iter()
            .filter_map(|name| card(name).mana_cost.clone())
            .collect();
        let left = |payment: PayChoice| {
            let mut engine = driver.engine().clone();
            apply_answer(&mut engine, driver.decision().unwrap(), Answer::PayMana(payment)).unwrap();
            let could = could_pay(engine.state(), PlayerId(0), &costs);
            could.iter().filter(|could| **could).count()
        };
        let (kept, before) = (
            left(PayChoice::Auto),
            left(PayChoice::Manual(first.payment.clone().unwrap())),
        );
        prop_assert!(kept >= before, "{name} beside {hand:?} with {mine:?}: {kept} < {before}");
        let payment = options.proposal.as_ref().unwrap();
        prop_assert!(payment.taps.len() <= first.payment.unwrap().taps.len());
    }
}
