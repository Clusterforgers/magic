//! Goal: under shared team turns the starting team declares keep or mulligan first, then each other team in turn order (CR 103.5d, 805.3a), every round of mulligans, and the mulligans are taken together once all have declared; a table whose teams take their own turns asks every seat at once.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, MulliganChoice};
use mtg_engine::player::MulliganStatus;
use mtg_engine::state::Stage;
use mtg_testkit::fuzz_setup;
use rstest::rstest;

/// A game of `mode` with the teams in `layout`, one seat per entry, at the opening hands.
fn opening(mode: TeamMode, layout: &[u32], seed: u64) -> Engine {
    let setup = fuzz_setup(layout.len(), seed).with_house_rules(HouseRules {
        teams: Some(Teams {
            mode,
            seats: layout.to_vec(),
        }),
        ..HouseRules::default()
    });
    Engine::new(setup).unwrap()
}

fn status(engine: &Engine, seat: PlayerId) -> MulliganStatus {
    engine.state().player(seat).unwrap().mulligan_status()
}

/// The place of `seat`'s team in turn order from the starting player.
fn place(engine: &Engine, seat: PlayerId) -> usize {
    let state = engine.state();
    state
        .turn_order_from(state.first_player())
        .iter()
        .position(|each| *each == seat || state.are_teammates(*each, seat))
        .unwrap()
}

/// The seats asked to keep or mulligan now.
fn declaring(engine: &Engine) -> Vec<PlayerId> {
    engine
        .decisions()
        .into_iter()
        .filter(|d| matches!(d.kind, DecisionKind::Mulligan(_)))
        .map(|d| d.player)
        .collect()
}

#[rstest]
#[case::giant_together(TeamMode::TwoHeadedGiant, &[0, 0, 1, 1])]
#[case::giant_apart(TeamMode::TwoHeadedGiant, &[0, 1, 0, 1])]
#[case::three_teams(TeamMode::SharedTurns, &[0, 1, 2, 0, 1, 2])]
fn teams_declare_in_turn_order_from_the_starting_team(
    #[case] mode: TeamMode,
    #[case] layout: &[u32],
    #[values(3, 11)] seed: u64,
) {
    let mut engine = opening(mode, layout, seed);
    let mut places = Vec::new();
    while engine.state().stage() == Stage::Mulligan {
        let asked = declaring(&engine);
        if let Some(seat) = asked.first().copied() {
            // One team at a time: the earliest team with a seat still to declare.
            let now = place(&engine, seat);
            assert!(asked.iter().all(|other| place(&engine, *other) == now));
            // A mulligan declared earlier is taken only once every team has declared.
            assert!(
                engine
                    .state()
                    .alive_players()
                    .all(|p| status(&engine, p) != MulliganStatus::NeedsHand)
            );
            let deciding = engine
                .state()
                .alive_players()
                .filter(|p| status(&engine, *p) == MulliganStatus::Deciding);
            assert!(deciding.map(|p| place(&engine, p)).all(|at| at >= now));
            places.push((engine.state().player(seat).unwrap().mulligans(), now));
            let again = engine.state().player(seat).unwrap().mulligans() == 0;
            let choice = if again {
                MulliganChoice::Mulligan
            } else {
                MulliganChoice::Keep
            };
            engine.apply_for(seat, Answer::Mulligan(choice)).unwrap();
            continue;
        }
        let decision = engine.decisions().into_iter().next().unwrap();
        let DecisionKind::BottomCards(options) = &decision.kind else {
            panic!("{decision:?}");
        };
        let cards = options.hand.iter().copied().take(options.count).collect();
        engine
            .apply_for(decision.player, Answer::BottomCards(cards))
            .unwrap();
    }
    // Each round runs from the starting team (place 0) to the last; every seat declared twice.
    assert_eq!(places.len(), layout.len() * 2);
    assert!(places.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(places[0].1, 0);
}

#[test]
fn a_teams_table_asks_every_seat_at_once() {
    let engine = opening(TeamMode::Teams, &[0, 0, 1, 1], 3);
    assert_eq!(declaring(&engine).len(), 4);
}

#[rstest]
#[case::giant(TeamMode::TwoHeadedGiant)]
#[case::shared(TeamMode::SharedTurns)]
fn the_waiting_team_declares_once_the_starting_team_has(#[case] mode: TeamMode) {
    let mut engine = opening(mode, &[0, 1, 0, 1], 3);
    let first = engine.state().first_player();
    let starting: Vec<_> = declaring(&engine);
    assert_eq!(starting.len(), 2);
    assert!(
        starting
            .iter()
            .all(|p| engine.state().are_teammates(*p, first))
    );
    // The starting team declares in whatever order it likes.
    for seat in starting.iter().rev() {
        engine
            .apply_for(*seat, Answer::Mulligan(MulliganChoice::Keep))
            .unwrap();
    }
    let others = declaring(&engine);
    assert_eq!(others.len(), 2);
    assert!(
        others
            .iter()
            .all(|p| !engine.state().are_teammates(*p, first))
    );
}
