//! Goal: a payment says what it puts at stake: the cards and abilities of the payer that one way to pay leaves castable and another does not, each with whether the proposed payment keeps it; nothing where no way loses anything, where nothing could be paid for besides or where the card waits for the payer's own turn; a payment that takes a creature, a Treasure or a land with another use is no plain one; two cards that want the same land are no settled matter; and over random lands and hands the proposed payment of a settled one keeps every card any other payment the bots find would keep.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::mana::ManaCostX;
use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaCost;
use mtg_engine::decision::{Answer, PayChoice};
use mtg_engine::mana_best::could_pay;
use mtg_engine::turn::Step;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::{Driver, RandomBot, ScriptError, ready};
use proptest::prelude::*;
use rstest::rstest;

use super::refusal_detail::{card, table};

const F: &str = "Forest";
const I: &str = "Island";
const M: &str = "Mountain";
const BEARS: &str = "Grizzly Bears";
/// Costs {U}{U}.
const COUNTER: &str = "Counterspell";
const BOLT: &str = "Lightning Bolt";
/// Its abilities cost {2}{W} and {2}{U}; here only the second can be paid.
const MAGE: &str = "Azorius Guildmage";

/// Seat 0 at the payment of `name`, with `hand` beside it and `mine` on the battlefield.
fn paying(players: usize, name: &str, hand: &[&str], mine: &[&str]) -> Result<Driver, ScriptError> {
    let hand = std::iter::once(&name).chain(hand).map(|name| card(name));
    let mine = mine.iter().map(|name| ready(card(name))).collect();
    let scenario = table(players, Step::Main1, hand.collect(), mine, Vec::new());
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_cast(name)?;
    driver.expect_decision(0, "pay-mana")?;
    Ok(driver)
}

#[rstest]
#[case::nothing_held(&[], &[F, F, I, I], &[], true, true)]
#[case::a_color_held_back(&[COUNTER], &[F, F, I, I], &[(COUNTER, true)], true, false)]
#[case::equal_lands(&[COUNTER], &[F, F, F, F], &[], true, true)]
#[case::out_of_reach_either_way(&[COUNTER], &[F, I, I], &[], true, true)]
#[case::in_reach_either_way(&["Llanowar Elves"], &[F, F, F, I, I], &[], true, true)]
#[case::two_cards_kept(&[COUNTER, BOLT], &[F, F, I, I, M], &[(COUNTER, true), (BOLT, true)], true, false)]
#[case::one_card_or_the_other(&[COUNTER, BOLT], &[F, I, I, M], &[(COUNTER, true), (BOLT, false)], false, false)]
#[case::an_ability(&[], &[F, F, F, F, I, MAGE], &[(MAGE, true)], true, false)]
fn what_one_payment_keeps_and_another_does_not(
    #[values(2, 4)] players: usize,
    #[case] hand: &[&str],
    #[case] mine: &[&str],
    #[case] at_stake: &[(&str, bool)],
    #[case] settled: bool,
    #[case] equal: bool,
) -> Result<(), ScriptError> {
    let driver = paying(players, BEARS, hand, mine)?;
    let found = driver.engine().payment_stakes().expect("few ways to pay");
    let named: Vec<(String, bool)> = (found.wants.iter())
        .map(|(one, kept)| {
            let object = driver.state().object(one.object).unwrap();
            (object.card().name.clone(), *kept)
        })
        .collect();
    let named: Vec<(&str, bool)> = named
        .iter()
        .map(|(name, kept)| (name.as_str(), *kept))
        .collect();
    assert_eq!(named, at_stake);
    assert_eq!((found.settled, found.equal), (settled, equal));
    assert!(found.plain);
    Ok(())
}

#[rstest]
#[case::lands_alone(&[F, F, M], true, false)]
#[case::a_creature_is_needed(&[F, "Llanowar Elves"], false, true)]
#[case::a_creature_could_help(&[F, F, "Llanowar Elves"], true, true)]
#[case::what_is_given_up_is_needed(&[F, "Lotus Petal"], false, true)]
#[case::a_land_that_can_attack_is_needed(&[F, "Mutavault"], false, true)]
fn a_payment_is_plain_when_it_takes_nothing_with_another_use(
    #[case] mine: &[&str],
    #[case] plain: bool,
    #[case] others_give: bool,
) -> Result<(), ScriptError> {
    let driver = paying(2, BEARS, &[], mine)?;
    let found = driver.engine().payment_stakes().expect("few ways to pay");
    assert_eq!((found.plain, found.others_give), (plain, others_give));
    assert!(
        plain || !found.settled,
        "what is given up is the payer's to decide"
    );
    Ok(())
}

const SOURCES: [&str; 9] = [
    F,
    F,
    I,
    M,
    "Plains",
    "Cinder Glade",
    "Sol Ring",
    "Mind Stone",
    "Llanowar Elves",
];
const HAND: [&str; 6] = [
    COUNTER,
    BOLT,
    "Swords to Plowshares",
    "Goblin Chieftain",
    "Serra Angel",
    "Giant Growth",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn a_settled_payment_keeps_all_that_any_other_keeps(
        picks in prop::collection::vec(0..SOURCES.len(), 2..8),
        held in prop::collection::vec(0..HAND.len(), 0..4),
        seed in any::<u64>(),
    ) {
        let mine: Vec<&str> = picks.iter().map(|at| SOURCES[*at]).collect();
        let hand: Vec<&str> = held.iter().map(|at| HAND[*at]).collect();
        let Ok(driver) = paying(2, BEARS, &hand, &mine) else { return Ok(()) };
        let Some(found) = driver.engine().payment_stakes() else { return Ok(()) };
        if !found.settled { return Ok(()) }
        let decision = driver.decision().unwrap().clone();
        let costs: Vec<ManaCost> = ["{U}{U}", "{R}", "{W}", "{1}{R}{R}", "{3}{W}{W}", "{G}"]
            .iter()
            .map(|cost| cost.parse::<ManaCostX>().unwrap().rest().clone())
            .collect();
        let left = |answer: Answer| {
            let mut engine = driver.engine().clone();
            apply_answer(&mut engine, &decision, answer).ok()?;
            Some(could_pay(engine.state(), PlayerId(0), &costs))
        };
        let own = left(Answer::PayMana(PayChoice::Auto)).expect("the game pays");
        for draw in 0..16 {
            let other = RandomBot::new(seed.wrapping_add(draw), 5).choose(&decision);
            if !matches!(other, Answer::PayMana(PayChoice::Manual(_))) { continue }
            for (at, could) in left(other).unwrap_or_default().into_iter().enumerate() {
                prop_assert!(!could || own[at] || !held.contains(&at), "{} with {mine:?}", HAND[at]);
            }
        }
    }
}
