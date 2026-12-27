//! Goal: counters that keep the seat's creatures at home are taken while the attack given up is worth less or goes at
//! somebody else, and turned down when that attack wins.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::free_creature;
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Whether seat 0 with `own` creatures takes the counters of the Orzhov Advokist of seat 1 with `life` life left, at a
/// table of `seats`.
fn takes(level: Level, seats: usize, own: usize, life: i32, knobs: Knobs) -> bool {
    let army = (0..own).map(|_| ready(free_creature("Soldier", 2, 2)));
    let mut table = Scenario::new(seats)
        .at(5, 0, Step::End)
        .battlefield(0, army.collect::<Vec<_>>())
        .battlefield(1, [ready(card("Orzhov Advokist").unwrap())])
        .life(1, life);
    for seat in 0..seats {
        let library = (0..5).map(|_| free_creature("Card", 1, 1));
        table = table.library(seat, library.collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(table).unwrap();
    for _ in 0..40 {
        let decision = driver.decision().unwrap().clone();
        let asked = matches!(decision.kind, DecisionKind::ChooseCards(_));
        if asked && decision.player == pid(0) {
            let mut bot = brain(level, 1, pid(0), false);
            let answer = with_knobs(knobs, || bot.choose(&decision, Some(driver.engine())));
            return !matches!(answer, Answer::ChooseCards(picked) if picked.0.is_empty());
        }
        driver.answer(Driver::passive_answer(&decision)).unwrap();
    }
    panic!("no counters were offered");
}

#[rstest]
#[case::an_army_wins_instead(2, 15, 20, false)]
#[case::a_few_that_finish(2, 3, 4, false)]
#[case::one_creature_grows(2, 1, 40, true)]
#[case::the_army_goes_at_somebody_else(3, 15, 20, true)]
fn counters_are_taken_for_an_attack_worth_less(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[case] seats: usize,
    #[case] own: usize,
    #[case] life: i32,
    #[case] taken: bool,
) {
    assert_eq!(takes(level, seats, own, life, Knobs::TUNED), taken);
    let mut before = Knobs::TUNED;
    before.without = f64::from(Rule::Truce as u8);
    assert!(
        takes(level, seats, own, life, before),
        "the rule changes nothing"
    );
}
