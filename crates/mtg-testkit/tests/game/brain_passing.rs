//! Goal: a creature that leaves in this turn's end step anyway, by its own trigger or by what brought it, is not worth a
//! creature that stays, so none is given for it unless its damage has to be stopped.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::brain::{Level, Seen, brain, leavings};
use mtg_testkit::cards::{free_creature, mountain};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// How many creatures seat 1 at `life` blocks `attacker` with, which seat 0 sends alone; it has a 3/2.
fn blocks(attacker: Arc<CardDefinition>, life: i32, rule: bool) -> usize {
    let engine = Scenario::new(2)
        .at(7, 0, Step::DeclareAttackers)
        .battlefield(0, [ready(attacker)])
        .battlefield(1, [ready(free_creature("Theirs", 3, 2))])
        .life(1, life)
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    let DecisionKind::DeclareAttackers(options) = &driver.decision().unwrap().kind else {
        panic!("no attack");
    };
    let sent = (options.attackers[0].object, AttackTarget::Player(pid(1)));
    driver.answer(Answer::DeclareAttackers(vec![sent])).unwrap();
    while !matches!(
        driver.decision().unwrap().kind,
        DecisionKind::DeclareBlockers(_)
    ) {
        driver.answer_passively().unwrap();
    }
    let decision = driver.decision().unwrap().clone();
    let answer = with_knobs(Knobs::playing(Rule::Passing, rule), || {
        brain(Level::Normal, 11, pid(1), false).choose(&decision, Some(driver.engine()))
    });
    let Answer::DeclareBlockers(blocks) = answer else {
        panic!("no blocks");
    };
    blocks.len()
}

#[rstest]
#[case::it_is_gone_anyway("Groundbreaker", 30, 0, 1)]
#[case::its_damage_kills("Groundbreaker", 5, 1, 1)]
#[case::it_trades_for_itself("Ball Lightning", 30, 0, 1)]
fn no_creature_is_given_for_one_that_leaves(
    #[case] name: &str,
    #[case] life: i32,
    #[case] with: usize,
    #[case] without: usize,
) {
    assert_eq!(blocks(card(name).unwrap(), life, true), with);
    assert_eq!(blocks(card(name).unwrap(), life, false), without);
}

#[rstest]
fn one_that_stays_is_blocked_as_before(#[values(true, false)] rule: bool) {
    assert_eq!(blocks(free_creature("Stays", 6, 1), 30, rule), 1);
}

/// What the creature is worth after the end step when Sneak Attack brought it, and that of one that lay there.
#[test]
fn what_brought_it_takes_it_away() {
    let engine = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .battlefield(0, [ready(card("Sneak Attack").unwrap())])
        .battlefield(0, vec![ready(mountain()); 2])
        .battlefield(0, [ready(free_creature("Stays", 2, 2))])
        .hand(0, [free_creature("Goes", 7, 7)])
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
        panic!("no priority");
    };
    let sneak = options.abilities[0];
    let mut bot = brain(Level::Normal, 1, pid(0), false);
    driver
        .answer(Answer::Priority(PriorityAction::Activate(sneak)))
        .unwrap();
    for _ in 0..20 {
        if driver
            .state()
            .zone(mtg_engine::zones::Zone::Hand(pid(0)))
            .is_empty()
        {
            break;
        }
        let decision = driver.decision().unwrap().clone();
        let answer = match &decision.kind {
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            _ => bot.choose(&decision, Some(driver.engine())),
        };
        driver.answer(answer).unwrap();
    }
    let seen = Seen::new(driver.state(), pid(0));
    let left = |name: &str| {
        let mut bodies = seen.bodies().into_iter();
        let body = bodies.find(|body| seen.card(body.id).unwrap().name == name);
        leavings::passing(&seen, &body.unwrap())
    };
    assert_eq!(left("Goes"), Some(0.0));
    assert_eq!(left("Stays"), None);
}
