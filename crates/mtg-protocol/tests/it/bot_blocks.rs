//! Goal: the bot games of this crate play on where a block costs mana its player lacks (CR 509.1d): at tables of two to four seats a creature under Archangel of Tithes attacks seats with creatures and no lands, the random bots declare blocks they cannot pay for, and every seeded game ends.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::Event;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step as TurnStep;
use mtg_testkit::cards::{free_creature, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::run_game;

#[rstest]
fn a_block_nobody_can_pay_for_ends_no_game(#[values(2, 3, 4)] seats: usize) {
    let (mut asked, mut attacks) = (0, 0);
    for seed in 0..12 {
        let mut scenario = Scenario::new(seats)
            .seed(seed)
            .at(2, 0, TurnStep::Main1)
            .battlefield(0, [ready(card("Archangel of Tithes").unwrap())])
            .battlefield(
                0,
                (0..3).map(|i| ready(free_creature(&format!("Raider {i}"), 2, 2))),
            )
            .library(0, (0..8).map(|_| plains()));
        for seat in 1..seats {
            scenario = scenario
                .battlefield(
                    seat,
                    (0..3).map(|i| ready(free_creature(&format!("Guard {seat}{i}"), 1, 4))),
                )
                .library(seat, (0..8).map(|_| free_creature("Recruit", 1, 1)));
        }
        run_game(scenario.setup().unwrap(), seed, |step| {
            asked += usize::from(
                step.decision
                    .is_some_and(|d| matches!(d.kind, DecisionKind::DeclareBlockers(_))),
            );
            attacks += step
                .events
                .iter()
                .filter(|event| matches!(event, Event::AttackersDeclared { .. }))
                .count();
        });
    }
    assert!(
        asked > 0 && attacks > 0,
        "{asked} blocks, {attacks} attacks"
    );
}
