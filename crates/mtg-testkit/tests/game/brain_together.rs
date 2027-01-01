//! Goal: of a crowd of equal triggers that ask the same question a bot thinks over every tenth and gives the others the same answer, which is a legal answer to each; few triggers, a seat that lost life since and one whose library runs out are thought over one by one.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::turn::Step;
use mtg_engine::{Answer, DecisionKind};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::together::{CROWD, TOGETHER, Together};
use mtg_testkit::cards::forest;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// How often the seat with `count` shrines that ask for `effect` at its upkeep thinks, and its life and hand after it.
fn upkeep(count: usize, effect: &str, library: usize) -> (usize, i32, usize) {
    let ability = format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Upkeep","whose":"You"}}}},"effects":[{{"May":{{"effects":[{effect}]}}}}]}}}}"#
    );
    let shrine = CardDefinition::new("Shrine").with_type(CardType::Enchantment);
    let shrine = Arc::new(shrine.with_rules(serde_json::from_str(&ability).unwrap()));
    let table = Scenario::new(2)
        .at(4, 1, Step::End)
        .life(0, START)
        .library(0, vec![forest(); library])
        .battlefield(0, (0..count).map(|_| ready(Arc::clone(&shrine))));
    let mut engine = table.build().unwrap();
    let (seat, mut together, mut thought) = (pid(0), Together::default(), 0);
    while engine.state().turn().step() != Step::Draw {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = if let Some(given) = together.given(&engine, seat) {
            given
        } else if matches!(decision.kind, DecisionKind::YesNo(_)) {
            thought += 1;
            let yes = Answer::YesNo(YesNoChoice(true));
            together.note(&engine, seat, &yes);
            yes
        } else {
            Driver::passive_answer(&decision)
        };
        apply_answer(&mut engine, &decision, answer).unwrap();
    }
    let player = engine.state().player(seat).unwrap();
    let hand = engine
        .state()
        .zone(mtg_engine::zones::Zone::Hand(seat))
        .len();
    (thought, player.life(), hand)
}

/// The life the seat begins with.
const START: i32 = 90;

const GAIN: &str = r#"{"GainLife":{"amount":1}}"#;
const LOSE: &str = r#"{"LoseLife":{"who":"You","amount":1}}"#;
const DRAW: &str = r#"{"Draw":{"count":1}}"#;

#[rstest]
fn every_tenth_of_a_crowd_is_thought_over(#[values(5, 19, 20, 33, 60)] count: usize) {
    let (thought, life, _) = upkeep(count, GAIN, 30);
    assert_eq!(
        life,
        START + i32::try_from(count).unwrap(),
        "each was answered"
    );
    // While a crowd waits one thought stands for ten; the last of them are few again.
    let few = CROWD as usize;
    if count < few {
        assert_eq!(thought, count);
    } else {
        assert!(thought <= count / TOGETHER + few, "{thought} thoughts");
        assert!(thought < count);
    }
}

#[rstest]
fn a_seat_that_loses_life_thinks_each_time(#[values(20, 40)] count: usize) {
    let (thought, life, _) = upkeep(count, LOSE, 30);
    assert_eq!(life, START - i32::try_from(count).unwrap());
    assert_eq!(thought, count);
}

#[test]
fn the_last_cards_of_a_library_are_drawn_one_thought_at_a_time() {
    let (thought, _, hand) = upkeep(40, DRAW, 90);
    assert_eq!(hand, 41, "one for each, and the draw of the turn");
    assert!(thought < 40);
    // Two cards more than one answer may stand for: the third draw is thought over, and each after it.
    let (wary, ..) = upkeep(40, DRAW, TOGETHER + 2);
    assert!(wary >= TOGETHER, "{wary} thoughts");
}
