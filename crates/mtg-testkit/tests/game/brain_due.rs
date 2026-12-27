//! Goal: a turn on top is taken, a turn is not skipped for a little, and no spell or ability that loses the game a turn
//! later is used while the game is open; one that wins now is.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::free_creature;
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

const LANDS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// Where the card is that seat 0 may use.
#[derive(Debug, Clone, Copy)]
enum Place {
    Hand,
    Field,
    Theirs,
}

/// Whether seat 0, with ten lands and `army` soldiers against as many guards but one and `life` life, uses `name` in its
/// turn or the next one of the other seat.
fn uses(name: &str, place: Place, army: usize, life: i32, level: Level) -> bool {
    let lands = || {
        LANDS
            .iter()
            .chain(&LANDS)
            .map(|land| ready(card(land).unwrap()))
    };
    let creature = |name: &str, power| ready(free_creature(name, power, 2));
    let mut mine: Vec<_> = lands().collect();
    let mut theirs = mine.clone();
    mine.extend((0..army).map(|_| creature("Soldier", 2)));
    theirs.extend((1..army).map(|_| creature("Guard", 1)));
    let the = card(name).unwrap();
    let mut table = Scenario::new(2).at(5, 0, Step::Main1).life(1, life);
    match place {
        Place::Hand => table = table.hand(0, [the]),
        Place::Field => mine.push(ready(the)),
        Place::Theirs => theirs.push(ready(the)),
    }
    table = table.battlefield(0, mine).battlefield(1, theirs);
    for seat in 0..2 {
        let library = (0..9).map(|_| free_creature("Card", 1, 1));
        table = table.library(seat, library.collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(table).unwrap();
    let mut bot = brain(level, 1, pid(0), false);
    let named = |driver: &Driver, id| driver.state().object(id).unwrap().card().name == name;
    while driver.state().turn().number() < 7 && driver.engine().result().is_none() {
        let decision = driver.decision().unwrap().clone();
        let answer = if decision.player == pid(0) {
            bot.choose(&decision, Some(driver.engine()))
        } else {
            Driver::passive_answer(&decision)
        };
        let used = match &answer {
            Answer::Priority(PriorityAction::CastSpell(id)) => named(&driver, *id),
            Answer::Priority(PriorityAction::Activate(ability)) => named(&driver, ability.object),
            _ => false,
        };
        if used {
            return true;
        }
        driver.answer(answer).unwrap();
    }
    false
}

#[rstest]
#[case::a_turn_on_top("Time Warp", Place::Hand, true)]
#[case::a_turn_that_loses("Final Fortune", Place::Hand, false)]
#[case::the_last_turn("Glorious End", Place::Hand, false)]
#[case::a_turn_for_three_damage("Chronatog", Place::Field, false)]
#[case::a_turn_for_an_enchantment("Lethal Vapors", Place::Theirs, false)]
fn what_is_set_for_a_later_turn_counts_now(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[case] name: &str,
    #[case] place: Place,
    #[case] used: bool,
) {
    assert_eq!(uses(name, place, 2, 40, level), used);
}

/// A Chronatog alone at an open table: one damage, four for the next turn.
#[rstest]
#[case::enough(4, true)]
#[case::a_little_damage(30, false)]
fn a_turn_is_skipped_for_the_win(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[case] life: i32,
    #[case] used: bool,
) {
    assert_eq!(uses("Chronatog", Place::Field, 0, life, level), used);
}
