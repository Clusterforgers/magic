//! Goal: a bot uses the kinds of card and ability that `examples/unplayed.rs` found it never used, where a player would.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::free_creature;
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Ten lands, two of each colour.
fn lands() -> Vec<mtg_engine::PresetPermanent> {
    let names = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let both = names.iter().chain(&names);
    both.map(|land| ready(card(land).unwrap())).collect()
}

/// Plays `table` to the end of `turn` and returns the names of the cards seat 0 cast or used, Normal with the rule
/// `without` left out; the other seats attack with everything and do nothing else.
fn used(table: Scenario, turn: u32, without: f64) -> Vec<String> {
    let mut knobs = Knobs::TUNED;
    knobs.without = without;
    let mut driver = Driver::from_scenario(table).unwrap();
    let mut bot = brain(Level::Normal, 1, pid(0), false);
    let mut used = Vec::new();
    while driver.state().turn().number() <= turn && driver.engine().result().is_none() {
        let decision = driver.decision().unwrap().clone();
        let answer = match &decision.kind {
            _ if decision.player == pid(0) => {
                with_knobs(knobs, || bot.choose(&decision, Some(driver.engine())))
            }
            DecisionKind::DeclareAttackers(options) => {
                let at = AttackTarget::Player(pid(0));
                let all = options.attackers.iter().map(|option| (option.object, at));
                Answer::DeclareAttackers(all.collect())
            }
            _ => Driver::passive_answer(&decision),
        };
        let name = |id| driver.state().object(id).unwrap().card().name.clone();
        match &answer {
            Answer::Priority(PriorityAction::CastSpell(id)) => used.push(name(*id)),
            Answer::Priority(PriorityAction::Activate(ability)) => used.push(name(ability.object)),
            _ => {}
        }
        driver.answer(answer).unwrap();
    }
    used
}

/// Seat 0 at eight life is attacked by a 6/6 and a 3/3: what stops the first one is worth casting though three damage
/// still leave it at five.
#[rstest]
#[case::it_is_killed("Murder")]
#[case::it_is_exiled("Swords to Plowshares")]
#[case::it_goes_under_the_library("Condemn")]
fn an_answer_is_cast_in_a_fight_that_costs_life_anyway(#[case] name: &str) {
    let table = || {
        let army = [free_creature("Giant", 6, 6), free_creature("Ogre", 3, 3)];
        Scenario::new(2)
            .at(6, 1, Step::Main1)
            .life(0, 8)
            .hand(0, [card(name).unwrap()])
            .battlefield(0, lands())
            .battlefield(1, army.map(ready))
            .library(0, (0..9).map(|_| free_creature("Card", 1, 1)))
            .library(1, (0..9).map(|_| free_creature("Card", 1, 1)))
    };
    assert_eq!(used(table(), 6, 100.0), Vec::<String>::new());
    assert_eq!(used(table(), 6, 0.0), [name]);
}
