//! Goal: the control changes a replacement makes from damage dealt at once take timestamps in the order of their ids:
//! Khârn the Betrayer blocked by one to three creatures changes control once for each, every change later than the one
//! before, so the opponent chosen last controls it, at two and four seats; the effects in force stay in the order of
//! their ids and timestamps, and each game replays to its state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;
use common::combat::to_blockers;
use common::pid;
use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::controller_of;
use mtg_engine::choose::{ChoiceOption, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::replay;
use mtg_engine::turn::Step;
use mtg_testkit::cards::{forest, free_creature};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

const KHARN: &str = "Khârn the Betrayer";

/// Seat 0 about to attack with Khârn the Betrayer; seat 1 holds `walls` 1/6 creatures to block it.
fn table(seats: usize, walls: usize) -> Driver {
    let blockers: Vec<_> = (0..walls)
        .map(|at| ready(free_creature(&format!("Wall {at}"), 1, 6)))
        .collect();
    let scenario = (0..seats).fold(
        Scenario::new(seats)
            .at(2, 0, Step::DeclareAttackers)
            .battlefield(0, [ready(card(KHARN).unwrap())])
            .battlefield(1, blockers),
        |scenario, seat| scenario.library(seat, vec![forest(); 8]),
    );
    Driver::from_scenario(scenario).unwrap()
}

/// Khârn attacks seat 1 and every wall blocks it; each opponent seat 0 is asked for is the next of `picks`. Returns the
/// opponents chosen, in the order asked.
fn fight(driver: &mut Driver, walls: usize, picks: &[usize]) -> Vec<PlayerId> {
    driver.attack(&[(KHARN, 1)]).unwrap();
    to_blockers(driver, 1).unwrap();
    let names: Vec<String> = (0..walls).map(|at| format!("Wall {at}")).collect();
    let blocks: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), KHARN)).collect();
    driver.block(&blocks).unwrap();
    let mut chosen = Vec::new();
    for _ in 0..200 {
        if driver.state().turn().step() == Step::EndCombat {
            break;
        }
        let decision = driver.decision().unwrap().clone();
        match &decision.kind {
            DecisionKind::ChooseOption(options)
                if options
                    .options
                    .iter()
                    .all(|option| matches!(option, ChoiceOption::Player(_))) =>
            {
                let wanted = pid(picks[chosen.len() % picks.len()]);
                let at = options
                    .options
                    .iter()
                    .position(|option| *option == ChoiceOption::Player(wanted))
                    .unwrap();
                chosen.push(wanted);
                driver
                    .answer(Answer::ChooseOption(OptionChoice(at)))
                    .unwrap();
            }
            _ => {
                driver.answer(Driver::passive_answer(&decision)).unwrap();
            }
        }
    }
    chosen
}

#[rstest]
#[case::one_blocker_two_seats(2, 1, &[1])]
#[case::two_blockers_two_seats(2, 2, &[1])]
#[case::three_blockers_two_seats(2, 3, &[1])]
#[case::one_blocker_four_seats(4, 1, &[3])]
#[case::two_blockers_four_seats(4, 2, &[2, 3])]
#[case::three_blockers_four_seats(4, 3, &[3, 1, 2])]
#[case::three_blockers_the_first_again(4, 3, &[2, 3, 2])]
fn the_opponent_chosen_last_controls_kharn(
    #[case] seats: usize,
    #[case] walls: usize,
    #[case] picks: &[usize],
) {
    let mut driver = table(seats, walls);
    let asked = fight(&mut driver, walls, picks);
    let state = driver.state();
    let kharn = common::on_battlefield(state, KHARN).unwrap();
    // A single opponent is no choice, so the question is asked only with three or more seats.
    let last = asked.last().copied().unwrap_or(pid(1));
    if seats > 2 {
        assert_eq!(asked.len(), walls, "one choice for each blocker's damage");
    }
    assert_eq!(controller_of(state, kharn), Some(last));
    let effects: Vec<(u64, u64)> = state
        .effects()
        .iter()
        .map(|effect| (effect.id.0, effect.timestamp))
        .collect();
    assert!(
        effects
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1),
        "{effects:?}"
    );
    assert!(
        effects.len() >= walls,
        "a control change for each blocker: {effects:?}"
    );
    let replayed = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), state.state_hash());
}
