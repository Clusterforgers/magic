//! Goal: where a team shares its turn, each of its players who controls an Attraction rolls to visit as the precombat main phase begins, once each and in turn order, each player's sprocket marker moves and their crank asks them, and each is asked at the end step to reassemble, while a Saga gets one counter (CR 505.5, 714.3b, 805.4); where turns are not shared the active player alone does all of it; the log replays to the same state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use common::pid;
use mtg_core::house::HouseRules;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::choose::{CardsChoice, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::{Event, replay};
use mtg_testkit::cards::{p170b_contraption, p170b_rigger, un33_attraction};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// Four seats, 0 and 1 against 2 and 3; `rides` of them control an Attraction, `riggers` have a Rigger that assembles a
/// Contraption. The first turn begins, of seat 0 and in a shared turn of seat 1 too.
fn table(mode: Option<TeamMode>, rides: &[usize], riggers: &[usize]) -> Scenario {
    let mut scenario = Scenario::new(4).at(1, 0, Step::Upkeep);
    if let Some(mode) = mode {
        scenario = scenario.house_rules(HouseRules {
            teams: Some(Teams {
                mode,
                seats: vec![0, 0, 1, 1],
            }),
            ..HouseRules::default()
        });
    }
    for seat in 0..4 {
        let mut board = Vec::new();
        if seat == 0 {
            board.push(ready(
                mtg_testkit::corpus::card("History of Benalia").unwrap(),
            ));
        }
        if rides.contains(&seat) {
            board.push(ready(un33_attraction(&format!("Ride {seat}"))));
        }
        if riggers.contains(&seat) {
            board.push(ready(p170b_rigger(&format!("Tinker {seat}"), 1)));
            scenario = scenario.contraptions(seat, [p170b_contraption(&format!("Gizmo {seat}"))]);
        }
        scenario = scenario.battlefield(seat, board);
    }
    scenario
}

/// The seats asked to crank and to reassemble in the first turn, in order; every Tinker assembles in the upkeep, every
/// crank takes what it is offered.
fn first_turn(driver: &mut Driver) -> Result<(Vec<usize>, Vec<usize>), ScriptError> {
    let (mut cranked, mut reassembled) = (Vec::new(), Vec::new());
    while driver.state().turn().number() == 1 {
        let decision = driver.decision()?.clone();
        let seat = decision.player.index();
        match &decision.kind {
            DecisionKind::ChooseCards(options) if options.text.contains("to crank") => {
                cranked.push(seat);
                driver.answer(Answer::ChooseCards(CardsChoice(options.from.clone())))?;
            }
            DecisionKind::ChooseOption(options) if options.text.contains("reassemble") => {
                reassembled.push(seat);
                driver.answer(Answer::ChooseOption(OptionChoice(1)))?;
            }
            DecisionKind::ChooseOption(options) if options.text.ends_with("to a sprocket.") => {
                driver.answer(Answer::ChooseOption(OptionChoice(0)))?;
            }
            DecisionKind::Priority(_)
                if driver.state().turn().step() == Step::Upkeep
                    && !driver.state().contraption_deck(pid(seat)).is_empty()
                    && driver.state().stack().is_empty() =>
            {
                driver.begin_activation(&format!("Tinker {seat}"))?;
            }
            _ => {
                driver.answer_passively()?;
            }
        }
    }
    Ok((cranked, reassembled))
}

#[rstest]
#[case::both_of_a_giant(Some(TeamMode::TwoHeadedGiant), &[0, 1], &[0, 1], &[0, 1], &[0, 1])]
#[case::both_of_a_pair(Some(TeamMode::SharedTurns), &[0, 1, 2], &[0, 1, 3], &[0, 1], &[0, 1])]
#[case::the_second_alone(Some(TeamMode::TwoHeadedGiant), &[1, 2], &[1], &[1], &[1])]
#[case::one_rides_the_other_cranks(Some(TeamMode::TwoHeadedGiant), &[0], &[1], &[0], &[1])]
#[case::turns_not_shared(Some(TeamMode::Teams), &[0, 1], &[0, 1], &[0], &[0])]
#[case::no_teams(None, &[0, 1], &[0, 1], &[0], &[0])]
fn each_active_player_rolls_cranks_and_reassembles_once(
    #[case] mode: Option<TeamMode>,
    #[case] rides: &[usize],
    #[case] riggers: &[usize],
    #[case] rolled: &[usize],
    #[case] cranked: &[usize],
) -> Result<(), ScriptError> {
    let scenario = table(mode, rides, riggers);
    let setup = scenario.clone().setup().unwrap();
    let mut driver = Driver::from_scenario(scenario)?;
    let asked = first_turn(&mut driver)?;
    assert_eq!(asked, (cranked.to_vec(), cranked.to_vec()));
    let events = driver.engine().events();
    let of = |seat: fn(&Event) -> Option<usize>| -> Vec<usize> {
        events.iter().filter_map(seat).collect()
    };
    let rolls = of(|event| match event {
        Event::RolledToVisit { player, .. } => Some(player.index()),
        _ => None,
    });
    assert_eq!(rolls, rolled);
    let moves = of(|event| match event {
        Event::P170bSprocketMoved { player, .. } => Some(player.index()),
        _ => None,
    });
    assert_eq!(moves, cranked);
    let saga = driver.id_of("History of Benalia")?;
    let lore = (driver.state().object(saga))
        .and_then(|object| object.permanent())
        .map(|permanent| permanent.counters_of(&mtg_cards::value::CounterKind::lore()));
    assert_eq!(lore, Some(1));
    let replayed = replay(&setup, events).unwrap();
    assert_eq!(replayed.state_hash(), driver.engine().state_hash());
    Ok(())
}
