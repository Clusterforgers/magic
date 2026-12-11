//! Goal: under shared team turns a team holds priority together (CR 805.5): the holder's teammate who has not passed is asked beside the holder and may act or pass for themself, the team passes only once each of them has and then the next team holds it, whatever order the seats sit in; at a Teams table each player holds priority alone. Bot games where a teammate beside the holder answers first end, keep every invariant and replay to the same state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common::pid;

use mtg_core::house::HouseRules;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::state::Stage;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, EngineError, replay};
use mtg_testkit::bot::{RandomBot, apply_answer};
use mtg_testkit::cards::free_creature;
use mtg_testkit::invariants::InvariantChecker;
use mtg_testkit::{Driver, Scenario, fuzz_setup};
use rstest::rstest;

const PASS: Answer = Answer::Priority(PriorityAction::Pass);

/// Four seats in `layout` (the team of each seat) playing `mode`, at seat 0's precombat main phase; every seat holds a
/// free creature.
fn table(mode: TeamMode, layout: &[u32]) -> Driver {
    let mut scenario = Scenario::new(layout.len())
        .house_rules(HouseRules {
            teams: Some(Teams {
                mode,
                seats: layout.to_vec(),
            }),
            ..HouseRules::default()
        })
        .at(1, 0, Step::Main1);
    for seat in 0..layout.len() {
        scenario = scenario.hand(seat, [free_creature(&format!("Imp {seat}"), 1, 1)]);
    }
    Driver::from_scenario(scenario).unwrap()
}

/// The seats asked now, the engine's own decision first.
fn asked(driver: &Driver) -> Vec<usize> {
    driver
        .engine()
        .decisions()
        .iter()
        .map(|decision| decision.player.index())
        .collect()
}

/// The teammate of `seat` in `layout` (four seats, two teams of two).
fn mate(layout: &[u32], seat: usize) -> usize {
    (0..layout.len())
        .find(|other| *other != seat && layout[*other] == layout[seat])
        .unwrap()
}

#[rstest]
#[case::giant_apart(TeamMode::TwoHeadedGiant, &[0, 1, 0, 1], vec![0, 2], vec![1, 3])]
#[case::giant_together(TeamMode::TwoHeadedGiant, &[0, 0, 1, 1], vec![0, 1], vec![2, 3])]
#[case::teams_apart(TeamMode::Teams, &[0, 1, 0, 1], vec![0], vec![1])]
#[case::teams_together(TeamMode::Teams, &[0, 0, 1, 1], vec![0], vec![1])]
fn a_team_holds_priority_until_each_of_it_passed(
    #[case] mode: TeamMode,
    #[case] layout: &[u32],
    #[case] first: Vec<usize>,
    #[case] then: Vec<usize>,
) {
    let mut driver = table(mode, layout);
    assert_eq!(asked(&driver), first);
    let holders: Vec<usize> = driver
        .state()
        .priority_holders()
        .iter()
        .map(|p| p.index())
        .collect();
    assert_eq!(holders, first);
    // The teammate passes first: the holder alone is asked, and the team still holds priority.
    if let Some(&side) = first.get(1) {
        driver.answer_for(pid(side), PASS).unwrap();
        assert_eq!(asked(&driver), [0]);
        // A teammate who passed is asked nothing more until something happens.
        assert!(matches!(
            driver.engine().clone().apply_for(pid(side), PASS),
            Err(EngineError::NoDecision)
        ));
    }
    driver.answer(PASS).unwrap();
    assert_eq!(asked(&driver), then);
    // An opponent of the team holding priority answers nothing.
    assert!(matches!(
        driver.engine().clone().apply_for(pid(0), PASS),
        Err(EngineError::NoDecision)
    ));
}

#[rstest]
#[case::apart(&[0, 1, 0, 1])]
#[case::together(&[0, 0, 1, 1])]
fn a_teammate_acts_beside_the_holder_and_the_team_gets_priority_again(#[case] layout: &[u32]) {
    let mut driver = table(TeamMode::TwoHeadedGiant, layout);
    let side = mate(layout, 0);
    let imp = driver.state().zone(Zone::Hand(pid(side)))[0];
    let DecisionKind::Priority(options) = &driver.engine().decisions()[1].kind else {
        panic!("the teammate is asked a priority decision");
    };
    // A sorcery-speed spell: the teammate's turn too (CR 805.4).
    assert!(options.castable.contains(&imp));
    driver
        .answer_for(pid(side), Answer::Priority(PriorityAction::CastSpell(imp)))
        .unwrap();
    // The cast is the teammate's to finish (its payment asks them alone), the holder waits.
    assert_eq!(asked(&driver), [side]);
    assert!(matches!(
        driver.decision().unwrap().kind,
        DecisionKind::PayMana(_)
    ));
    driver.pay_tapping(&[], 0).unwrap();
    assert_eq!(driver.state().stack().len(), 1);
    // After the spell, the team holds priority again: both are asked, nobody has passed.
    assert_eq!(asked(&driver), [0, side]);
    assert!(driver.state().priority().unwrap().passed().is_empty());
}

/// Plays a Two-Headed Giant bot game in which, wherever a teammate holds priority beside the holder, a coin decides
/// whether that teammate answers first; returns the engine and the answers the teammates gave.
fn play(layout: &[u32], seed: u64) -> (Engine, u32) {
    let setup = fuzz_setup(4, seed).with_house_rules(HouseRules {
        teams: Some(Teams {
            mode: TeamMode::TwoHeadedGiant,
            seats: layout.to_vec(),
        }),
        ..HouseRules::default()
    });
    let mut checker = InvariantChecker::new(&setup).unwrap();
    let mut engine = Engine::new(setup).unwrap();
    let mut bots: Vec<RandomBot> = (0..4).map(|seat| RandomBot::new(seed, seat)).collect();
    let mut beside = 0;
    for step in 0..6000u64 {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let asked = engine.decisions();
        let side = asked
            .iter()
            .skip(1)
            .find(|d| {
                matches!(d.kind, DecisionKind::Priority(_))
                    && engine.state().stage() != Stage::Mulligan
            })
            .cloned();
        if let Some(side) = side.filter(|_| (step.wrapping_mul(2_654_435_761) ^ seed) >> 7 & 1 == 1)
        {
            let player = side.player;
            let answer = bots[player.index()].choose_in(&side, engine.state());
            if engine.apply_for(player, answer).is_err() {
                engine.apply_for(player, PASS).unwrap();
            }
            beside += 1;
        } else if engine.state().stage() == Stage::Mulligan {
            let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
            engine.apply_for(decision.player, answer).unwrap();
        } else {
            let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
            apply_answer(&mut engine, &decision, answer).unwrap();
        }
        checker.observe_engine(&engine).unwrap();
        if engine.state().turn().number() > 12 {
            break;
        }
    }
    (engine, beside)
}

#[rstest]
#[case::apart(&[0, 1, 0, 1])]
#[case::together(&[0, 0, 1, 1])]
fn bot_games_with_teammates_answering_beside_the_holder_replay_alike(#[case] layout: &[u32]) {
    let mut beside = 0;
    for seed in 0..4 {
        let (engine, answered) = play(layout, seed);
        beside += answered;
        let rebuilt = replay(engine.setup(), engine.events()).unwrap();
        assert_eq!(rebuilt.state_hash(), engine.state_hash(), "seed {seed}");
    }
    assert!(beside > 0, "no teammate answered beside the holder");
}
