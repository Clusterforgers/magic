//! Goal: a payment is made without a question when what it leaves untapped does all that any other payment would have left. Over every kind of source that is named exactly (a basic beside a dual land, a creature, a Treasure, a land or an artifact with another use, a land that spends counters for its colors) and is no payment wherever two kinds of land each do something the other does not, a tap is heard, another ability wants its permanents untapped or colorless mana is asked for; it reads neither the hand nor the library; and over random boards, spells and seats no cost is left out of reach that some other payment would have left in reach.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use mtg_cards::mana::ManaCostX;
use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaCost;
use mtg_engine::decision::{Answer, PayChoice};
use mtg_engine::mana::Payment;
use mtg_engine::mana_best::could_pay;
use mtg_engine::turn::Step;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::{Driver, RandomBot, ScriptError, ready};
use proptest::prelude::*;
use rstest::rstest;

use super::one_way_to_pay::paying;
use super::refusal_detail::{card, table};

const F: &str = "Forest";
const M: &str = "Mountain";
/// {T}: Add {R} or {G}.
const GLADE: &str = "Cinder Glade";
/// {T}: Add {C}.
const WASTES: &str = "Wastes";
/// Costs {3}.
const STONE: &str = "Worn Powerstone";
const BEARS: &str = "Grizzly Bears";
const ELVES: &str = "Llanowar Elves";

/// The names of what `payment` taps, in order.
fn taps(driver: &Driver, payment: &Payment) -> Vec<String> {
    let mut names: Vec<String> = payment
        .taps
        .iter()
        .map(|tap| {
            driver
                .state()
                .object(tap.object)
                .unwrap()
                .card()
                .name
                .clone()
        })
        .collect();
    names.sort();
    names
}

#[rstest]
#[case::a_basic_before_a_dual(ELVES, &[F, GLADE], &[F])]
#[case::two_basics_before_a_dual(BEARS, &[F, M, GLADE], &[F, M])]
#[case::a_land_before_a_creature(ELVES, &[F, ELVES], &[F])]
#[case::a_land_before_what_is_given_up("Lightning Bolt", &[M, "Lotus Petal", BEARS], &[M])]
#[case::a_land_before_one_that_can_attack(STONE, &[WASTES, WASTES, WASTES, "Mutavault"], &[WASTES, WASTES, WASTES])]
#[case::a_land_before_an_artifact_with_a_use(STONE, &[WASTES, WASTES, WASTES, "Mind Stone"], &[WASTES, WASTES, WASTES])]
#[case::a_land_before_one_that_spends_counters("Mother of Runes", &["Plains", "Vivid Meadow"], &["Plains"])]
#[case::colorless_before_a_color("Sol Ring", &["Reliquary Tower", M], &["Reliquary Tower"])]
#[case::an_artifact_before_as_much_in_colors("Hedron Archive", &[M, M, M, M, "Sol Ring"], &[M, M, "Sol Ring"])]
#[case::equal_lands_all_the_same(BEARS, &[F, F, F], &[F, F])]
fn what_leaves_the_most_is_tapped(
    #[values(2, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &[&str],
    #[case] tapped: &[&str],
) -> Result<(), ScriptError> {
    let mut driver = paying(players, name, "", mine)?;
    let best = driver.engine().best_payment().expect("one is best");
    assert_eq!(taps(&driver, &best), tapped);
    driver.answer(Answer::PayMana(PayChoice::Manual(best)))?;
    assert!(driver.engine().announcement().is_none(), "it is paid");
    Ok(())
}

#[rstest]
#[case::two_colors_for_the_generic(BEARS, &[F, F, M])]
#[case::a_color_or_a_use(STONE, &[M, M, M, "Mutavault"])]
#[case::life_for_the_color(ELVES, &[F, "Llanowar Wastes"])]
#[case::only_what_is_given_up("Lightning Bolt", &[F, "Lotus Petal", BEARS])]
#[case::only_a_creature(ELVES, &[M, ELVES])]
#[case::mana_turned_into_another(STONE, &[F, F, F, "Izzet Signet"])]
#[case::convoke("Conclave Tribunal", &["Plains", "Plains", "Plains", "Plains", BEARS])]
#[case::a_phyrexian_symbol("Birthing Pod", &[F, F, F, F])]
#[case::the_spell_counts_the_colors("Tajuru Stalwart", &[F, F, F, GLADE])]
#[case::something_hears_a_tap(ELVES, &[F, GLADE, "Manabarbs"])]
#[case::colorless_is_asked_for("Sol Ring", &["Reliquary Tower", M, "Eldrazi Displacer"])]
#[case::a_deck_that_asks_for_it("Sol Ring", &[WASTES, M])]
fn a_payment_that_gives_something_up_is_asked(
    #[values(2, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &[&str],
) -> Result<(), ScriptError> {
    let driver = paying(players, name, "", mine)?;
    assert_eq!(driver.engine().best_payment(), None);
    Ok(())
}

/// What a payment would tell of a hand or a library is asked or not whatever they hold.
#[rstest]
#[case(BEARS, &[F, F, M])]
#[case(BEARS, &[F, M, GLADE])]
#[case(STONE, &[M, M, M, "Mutavault"])]
fn the_hand_changes_nothing(#[case] name: &str, #[case] mine: &[&str]) -> Result<(), ScriptError> {
    let with = |hand: &[&str]| -> Result<Option<Vec<String>>, ScriptError> {
        let mine = mine.iter().map(|name| ready(card(name))).collect();
        let hand = std::iter::once(&name).chain(hand).map(|name| card(name));
        let mut driver =
            Driver::from_scenario(table(2, Step::Main1, hand.collect(), mine, Vec::new()))?;
        driver.begin_cast(name)?;
        driver.expect_decision(0, "pay-mana")?;
        Ok(driver
            .engine()
            .best_payment()
            .map(|best| taps(&driver, &best)))
    };
    let alone = with(&[])?;
    for hand in [
        &["Lightning Bolt"][..],
        &["Giant Growth", "Wastes"],
        &["Counterspell", M],
    ] {
        assert_eq!(with(hand)?, alone, "{hand:?}");
    }
    Ok(())
}

const SOURCES: [&str; 14] = [
    F,
    F,
    M,
    "Plains",
    GLADE,
    WASTES,
    "Mutavault",
    "Mind Stone",
    "Sol Ring",
    ELVES,
    "Boros Garrison",
    "Vivid Meadow",
    "Izzet Signet",
    "Lotus Petal",
];
const SPELLS: [&str; 6] = [
    BEARS,
    ELVES,
    STONE,
    "Hedron Archive",
    "Sol Ring",
    "Mother of Runes",
];
/// What the payer might want to pay next, colored mana alone and beside generic.
const NEXT: [&str; 16] = [
    "{1}",
    "{2}",
    "{3}",
    "{R}",
    "{G}",
    "{W}",
    "{U}",
    "{C}",
    "{1}{R}",
    "{1}{G}",
    "{R}{G}",
    "{R}{R}",
    "{G}{G}",
    "{2}{W}",
    "{R}{W}",
    "{2}{G}{G}",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(160))]

    #[test]
    fn nothing_another_payment_leaves_is_lost(
        players in 2usize..5,
        spell in 0..SPELLS.len(),
        picks in prop::collection::vec(0..SOURCES.len(), 1..8),
        seed in any::<u64>(),
    ) {
        let mine: Vec<&str> = picks.iter().map(|at| SOURCES[*at]).collect();
        // A spell these sources cannot pay for asks nothing.
        let Ok(driver) = paying(players, SPELLS[spell], "", &mine) else { return Ok(()) };
        let Some(best) = driver.engine().best_payment() else { return Ok(()) };
        let decision = driver.decision().unwrap().clone();
        // Nothing asks for colorless mana here, so what a color pays it pays as well.
        let next: Vec<ManaCost> = NEXT
            .iter()
            .filter(|cost| **cost != "{C}")
            .map(|cost| cost.parse::<ManaCostX>().unwrap().rest().clone())
            .collect();
        let left = |answer: Answer| {
            let mut engine = driver.engine().clone();
            apply_answer(&mut engine, &decision, answer).ok()?;
            Some(could_pay(engine.state(), PlayerId(0), &next))
        };
        let kept = left(Answer::PayMana(PayChoice::Manual(best))).expect("the best payment pays");
        let mut lost: BTreeMap<String, Answer> = BTreeMap::new();
        for draw in 0..24 {
            let other = RandomBot::new(seed.wrapping_add(draw), 5).choose(&decision);
            if !matches!(other, Answer::PayMana(PayChoice::Manual(_) | PayChoice::Auto)) {
                continue;
            }
            for (at, could) in left(other.clone()).unwrap_or_default().into_iter().enumerate() {
                if could && !kept[at] {
                    lost.insert(next[at].to_string(), other.clone());
                }
            }
        }
        prop_assert!(lost.is_empty(), "{} with {mine:?}: {lost:?}", SPELLS[spell]);
    }
}
