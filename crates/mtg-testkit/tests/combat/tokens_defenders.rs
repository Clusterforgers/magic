//! Goal: each creature that joins an attack without being declared attacks what its controller chooses for it (CR 508.4): tokens alike made together are aimed by one question, which says how many attack each defender, and myriad asks for each other opponent, offers the planeswalkers that opponent controls, and still copies a creature that left combat before the trigger resolved; the log replays to the live state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use crate::common::pid;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_engine::choose::{DivideChoice, OptionChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::{Event, replay};
use mtg_testkit::cards::{cost, forest, mountain};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// A 2/2 that makes three Glimmers tapped and attacking when it attacks.
fn caller() -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(
        r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Glimmer","colors":["White"],"types":["Creature"],"subtypes":["Glimmer"],"power":1,"toughness":1}},"count":3,"tapped":true,"attacking":true}}]}}"#,
    )
    .unwrap();
    Arc::new(
        CardDefinition::new("Caller")
            .with_type(CardType::Creature)
            .with_power_toughness(2, 2)
            .with_mana_cost(cost(0, &[]))
            .with_rules(rules),
    )
}

/// Seat 0 attacks seat 1 with `attacker`; seat 2 controls Jace Beleren and seat 1 holds a Lightning Bolt.
fn table(seats: usize, attacker: Arc<CardDefinition>) -> Scenario {
    (0..seats).fold(
        Scenario::new(seats)
            .at(1, 0, Step::Main1)
            .battlefield(0, vec![ready(attacker)])
            .battlefield(1, vec![ready(mountain())])
            .hand_named(1, ["Lightning Bolt"])
            .battlefield(2, vec![ready(card("Jace Beleren").unwrap())]),
        |scenario, seat| scenario.library(seat, (0..8).map(|_| forest())),
    )
}

/// Passes until the stack is empty, answering each choice of option with the next of `picks` and a question for tokens
/// alike with them all, how many attack each; how many were asked.
fn settle(driver: &mut Driver, picks: &[usize]) -> Result<usize, ScriptError> {
    let mut asked = 0;
    for _ in 0..40 {
        match &driver.decision()?.kind {
            DecisionKind::ChooseOption(_) => {
                let pick = picks.get(asked).copied().unwrap_or(0);
                asked += 1;
                driver.answer(Answer::ChooseOption(OptionChoice(pick)))?;
            }
            DecisionKind::DivideAmount(options) => {
                assert!(options.aimed.is_some(), "the tokens are aimed");
                let shares = options.among.iter().copied();
                let shares = shares.zip(picks.iter().map(|pick| u32::try_from(*pick).unwrap()));
                let answer = DivideChoice::Division(shares.collect());
                asked += 1;
                driver.answer(Answer::DivideAmount(answer))?;
            }
            DecisionKind::Priority(_) if !driver.state().stack().is_empty() => {
                driver.pass()?;
            }
            _ => break,
        }
    }
    let state = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(state.state_hash(), driver.state().state_hash());
    Ok(asked)
}

/// Whom each token entered attacking: a seat, or 9 for the planeswalker.
fn aims(driver: &Driver) -> Vec<usize> {
    driver
        .engine()
        .events()
        .iter()
        .filter_map(|event| match event {
            Event::TokenCreated(token) => Some(match token.attacking {
                Some(AttackTarget::Player(seat)) => seat.index(),
                Some(AttackTarget::Planeswalker(_)) => 9,
                None => panic!("the token attacks"),
            }),
            _ => None,
        })
        .collect()
}

/// How many attack seat 1, seat 2 and Jace.
#[rstest]
#[case::all_at_one(&[0, 3, 0], &[2, 2, 2])]
#[case::all_at_a_planeswalker(&[0, 0, 3], &[9, 9, 9])]
#[case::one_at_each(&[1, 1, 1], &[1, 2, 9])]
#[case::two_and_one(&[2, 0, 1], &[1, 1, 9])]
fn tokens_made_together_may_attack_different_defenders(
    #[case] picks: &[usize],
    #[case] expected: &[usize],
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(3, caller()))?;
    driver.idle_until(1, Step::DeclareAttackers)?;
    driver.attack(&[("Caller", 1)])?;
    assert_eq!(settle(&mut driver, picks)?, 1, "one question for all");
    assert_eq!(aims(&driver), expected);
    Ok(())
}

/// The options for seat 2 are the player, Jace and no token; for seat 3 the player and no token.
#[rstest]
#[case::every_player(&[0, 0], &[2, 3])]
#[case::a_planeswalker(&[1, 0], &[9, 3])]
#[case::one_opponent_only(&[2, 0], &[3])]
#[case::none(&[2, 1], &[])]
fn myriad_asks_for_each_other_opponent(
    #[case] picks: &[usize],
    #[case] expected: &[usize],
    #[values(false, true)] killed: bool,
) -> Result<(), ScriptError> {
    let patrol = "Wyrm's Crossing Patrol";
    let mut driver = Driver::from_scenario(table(4, card(patrol).unwrap()))?;
    driver.idle_until(1, Step::DeclareAttackers)?;
    driver.attack(&[(patrol, 1)])?;
    if killed {
        // Seat 1 answers the trigger with the Bolt, which resolves first.
        driver.pass()?;
        let target = driver.target_named(patrol)?;
        driver.cast_at("Lightning Bolt", &[target])?;
    }
    assert_eq!(settle(&mut driver, picks)?, 2, "one question an opponent");
    assert_eq!(aims(&driver), expected);
    let left = usize::from(!killed);
    assert_eq!(
        driver.state().combat().attackers().len(),
        left + expected.len()
    );
    driver.idle_until(1, Step::Main2)?;
    assert_eq!(driver.state().combat().attackers().len(), 0);
    let state = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(state.state_hash(), driver.state().state_hash());
    assert!(
        driver.state().player(pid(1)).unwrap().life() <= 20,
        "the attack goes on"
    );
    Ok(())
}
