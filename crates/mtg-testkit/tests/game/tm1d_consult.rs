//! Goal: under shared team turns a player may consult on a living teammate's opening decision only (CR 805.3a): keep or mulligan while the teammate declares (the starting team first), exactly the owed cards of their hand while they bottom, never an opponent, oneself, a teammate who is done, a table whose teams take their own turns or a game past the opening; advice never answers the teammate's decision, who may still take a mulligan.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common::pid;

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, MulliganChoice};
use mtg_engine::player::MulliganStatus;
use mtg_engine::state::Stage;
use mtg_engine::tm1d_consult::OpeningAdvice;
use mtg_engine::zones::Zone;
use mtg_testkit::fuzz_setup;
use rstest::rstest;

const KEEP: Answer = Answer::Mulligan(MulliganChoice::Keep);
const MULLIGAN: Answer = Answer::Mulligan(MulliganChoice::Mulligan);

/// A four-seat game of `mode` with the teams in `layout`, at the opening hands.
fn opening(mode: TeamMode, layout: &[u32]) -> Engine {
    let setup = fuzz_setup(4, 7).with_house_rules(HouseRules {
        teams: Some(Teams {
            mode,
            seats: layout.to_vec(),
        }),
        ..HouseRules::default()
    });
    let engine = Engine::new(setup).unwrap();
    assert_eq!(engine.state().stage(), Stage::Mulligan);
    engine
}

fn status(engine: &Engine, seat: usize) -> MulliganStatus {
    engine.state().player(pid(seat)).unwrap().mulligan_status()
}

fn consulted(engine: &Engine, seat: usize) -> Vec<usize> {
    engine
        .state()
        .tm1d_consulted(pid(seat))
        .into_iter()
        .map(PlayerId::index)
        .collect()
}

fn allowed(engine: &Engine, from: usize, to: usize, advice: &OpeningAdvice) -> bool {
    engine
        .state()
        .tm1d_check_advice(pid(from), pid(to), advice)
        .is_ok()
}

/// The seats of the starting team and of the other team, at a table with the teams 0+1 and 2+3.
fn starting(engine: &Engine) -> ([usize; 2], [usize; 2]) {
    if engine.state().first_player().index() < 2 {
        ([0, 1], [2, 3])
    } else {
        ([2, 3], [0, 1])
    }
}

fn hand(engine: &Engine, seat: usize) -> Vec<mtg_core::ids::ObjectId> {
    engine.state().zone(Zone::Hand(pid(seat))).to_vec()
}

#[rstest]
#[case::together(&[0, 0, 1, 1], 1)]
#[case::apart(&[0, 1, 0, 1], 2)]
fn a_giant_teammate_consults_on_the_keep_and_the_bottom(
    #[case] layout: &[u32],
    #[case] mate: usize,
) {
    let mut engine = opening(TeamMode::TwoHeadedGiant, layout);
    // The starting team declares first (CR 805.3a): while seat 0's team waits, the other team keeps.
    while consulted(&engine, 0).is_empty() {
        let foe = engine.decisions()[0].player;
        assert!(!engine.state().are_teammates(foe, pid(0)));
        engine.apply_for(foe, KEEP).unwrap();
    }
    // Each may consult on its teammate only.
    assert_eq!(consulted(&engine, 0), [mate]);
    assert!(allowed(&engine, 0, mate, &OpeningAdvice::Keep));
    assert!(allowed(&engine, 0, mate, &OpeningAdvice::Mulligan));
    let foe = (1..4).find(|seat| *seat != mate).unwrap();
    assert!(!allowed(&engine, 0, foe, &OpeningAdvice::Keep));
    assert!(!allowed(&engine, 0, 0, &OpeningAdvice::Keep));
    let first = hand(&engine, mate)[0];
    assert!(!allowed(
        &engine,
        0,
        mate,
        &OpeningAdvice::Bottom(vec![first])
    ));

    // Advice to keep answers nothing: the teammate takes mulligans until keeping puts a card on the bottom.
    // Every other seat keeps.
    engine.apply_for(pid(0), KEEP).unwrap();
    while !matches!(status(&engine, mate), MulliganStatus::Bottoming(_)) {
        let decisions = engine.decisions();
        let Some(decision) = decisions.iter().find(|d| d.player == pid(mate)) else {
            let other = decisions.iter().find(|d| d.player != pid(0)).unwrap();
            engine.apply_for(other.player, KEEP).unwrap();
            continue;
        };
        assert!(consulted(&engine, 0).contains(&mate));
        let DecisionKind::Mulligan(options) = &decision.kind else {
            panic!("{decision:?}");
        };
        let answer = if options.bottom_if_keep > 0 {
            KEEP
        } else {
            MULLIGAN
        };
        engine.apply_for(pid(mate), answer).unwrap();
    }
    let MulliganStatus::Bottoming(count) = status(&engine, mate) else {
        unreachable!()
    };
    let cards = hand(&engine, mate);
    let owed: Vec<_> = cards.iter().copied().take(count).collect();
    assert!(allowed(
        &engine,
        0,
        mate,
        &OpeningAdvice::Bottom(owed.clone())
    ));
    let one_more: Vec<_> = cards.iter().copied().take(count + 1).collect();
    assert!(!allowed(&engine, 0, mate, &OpeningAdvice::Bottom(one_more)));
    let foreign = hand(&engine, 0)[0];
    assert!(!allowed(
        &engine,
        0,
        mate,
        &OpeningAdvice::Bottom(vec![foreign])
    ));
    assert!(!allowed(&engine, 0, mate, &OpeningAdvice::Keep));
    assert!(!allowed(
        &engine,
        foe,
        mate,
        &OpeningAdvice::Bottom(owed.clone())
    ));

    // Once the teammate has bottomed, the opening is over and there is nothing to consult on.
    engine
        .apply_for(pid(mate), Answer::BottomCards(owed))
        .unwrap();
    assert_eq!(consulted(&engine, 0), Vec::<usize>::new());
    assert_ne!(engine.state().stage(), Stage::Mulligan);
}

#[rstest]
#[case::teams(TeamMode::Teams)]
#[case::shared(TeamMode::SharedTurns)]
#[case::giant(TeamMode::TwoHeadedGiant)]
fn only_teams_that_share_their_turns_consult(#[case] mode: TeamMode) {
    let engine = opening(mode, &[0, 0, 1, 1]);
    let ([a, b], [c, d]) = starting(&engine);
    let shares = mode != TeamMode::Teams;
    assert_eq!(consulted(&engine, a), if shares { vec![b] } else { vec![] });
    assert_eq!(allowed(&engine, a, b, &OpeningAdvice::Keep), shares);
    // A team that declares after the starting team is not consulted on yet (CR 805.3a).
    assert_eq!(consulted(&engine, c), Vec::<usize>::new());
    assert!(!allowed(&engine, c, d, &OpeningAdvice::Keep));
}

#[test]
fn a_teammate_who_kept_is_no_longer_consulted() {
    let mut engine = opening(TeamMode::TwoHeadedGiant, &[0, 0, 1, 1]);
    let ([a, b], _) = starting(&engine);
    engine.apply_for(pid(b), KEEP).unwrap();
    assert_eq!(consulted(&engine, a), Vec::<usize>::new());
    assert_eq!(consulted(&engine, b), [a]);
    assert!(!allowed(&engine, a, b, &OpeningAdvice::Mulligan));
}
