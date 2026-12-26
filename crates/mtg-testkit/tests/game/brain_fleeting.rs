//! Goal: an ability whose gain lasts only the turn is named when its creature neither attacks nor blocks, and a Vehicle
//! crewed twice, and neither when the creature fights; a Hard and a Very Hard bot crew no Vehicle twice and tap nothing
//! for an ability that changes nothing.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::brain::{Level, Search, Settings, paced_brain};
use mtg_testkit::cards::{free_creature, mountain};
use mtg_testkit::corpus::card;
use mtg_testkit::sense::{Slip, Watch};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Seat 0 with `own`, nine Mountains and two creatures to crew with, in its main phase.
fn garage(own: &[&str]) -> Engine {
    let mut field: Vec<_> = own.iter().map(|name| ready(card(name).unwrap())).collect();
    field.extend((0..9).map(|_| ready(mountain())));
    field.extend((0..3).map(|at| ready(free_creature(&format!("Driver {at}"), 3, 3))));
    Scenario::new(2)
        .at(9, 0, Step::Main1)
        .library(0, vec![mountain(); 20])
        .library(1, vec![mountain(); 20])
        .battlefield(0, field)
        .battlefield(1, vec![ready(free_creature("Wall", 0, 9)); 2])
        .build()
        .unwrap()
}

/// The slips of seat 0 that activates an ability of `name` `times` times and then attacks with it when `fights`.
fn slips(name: &str, times: usize, fights: bool) -> Vec<Slip> {
    let mut engine = garage(&[name]);
    let mut watch = Watch::default();
    let mut quick = Search::new(pid(0), Settings::NORMAL.untimed(), 7);
    let mut left = times;
    while let Some(decision) = engine.decision().cloned() {
        if engine.state().turn().number() > 10 {
            break;
        }
        let own = decision.player == pid(0);
        let answer = match &decision.kind {
            DecisionKind::Priority(options) => {
                let used = options.abilities.iter().find(|ability| {
                    let object = engine.state().object(ability.object).unwrap();
                    own && left > 0 && object.card().name == name
                });
                let used = used.filter(|_| engine.state().stack().is_empty());
                used.map_or(Answer::Priority(PriorityAction::Pass), |ability| {
                    left -= 1;
                    Answer::Priority(PriorityAction::Activate(*ability))
                })
            }
            DecisionKind::DeclareAttackers(options) => {
                let named = options.attackers.iter().filter(|option| {
                    let object = engine.state().object(option.object).unwrap();
                    own && fights && object.card().name == name
                });
                Answer::DeclareAttackers(
                    named
                        .map(|option| (option.object, option.defenders[0]))
                        .collect(),
                )
            }
            _ => quick.quick(&engine, &decision),
        };
        watch.answered(&engine, &decision, &answer);
        engine.apply(answer).unwrap();
    }
    assert_eq!(left, 0, "{name} is not used");
    let findings = watch.findings().iter();
    findings
        .map(|found| found.slip)
        .filter(|slip| matches!(slip, Slip::AbilityForNothing | Slip::PumpForNothing))
        .collect()
}

#[rstest]
#[case::a_pump_that_stays_home("Avatar of Fury", 1, false, &[Slip::PumpForNothing])]
#[case::a_pump_that_attacks("Avatar of Fury", 2, true, &[])]
#[case::a_vehicle_that_stays_home("Heart of Kiran", 1, false, &[Slip::PumpForNothing])]
#[case::a_vehicle_that_attacks("Heart of Kiran", 1, true, &[])]
#[case::a_vehicle_crewed_twice("Heart of Kiran", 2, true, &[Slip::AbilityForNothing])]
fn a_gain_for_the_turn_that_goes_unused_is_named(
    #[case] name: &str,
    #[case] times: usize,
    #[case] fights: bool,
    #[case] named: &[Slip],
) {
    assert_eq!(slips(name, times, fights), named);
}

#[rstest]
fn nothing_is_crewed_twice(
    #[values(Level::Hard, Level::VeryHard)] level: Level,
    #[values("Heart of Kiran", "Smuggler's Copter")] name: &str,
    #[values(1, 2, 3, 4)] seed: u64,
) {
    let mut engine = garage(&[name]);
    let mut brains = [0, 1].map(|seat| paced_brain(level, seed, pid(seat)));
    let mut crews = 0;
    while let Some(decision) = engine.decision().cloned() {
        if engine.state().turn().number() != 9 {
            break;
        }
        let answer = brains[decision.player.index()].choose(&decision, Some(&engine));
        if let Answer::Priority(PriorityAction::Activate(ability)) = &answer
            && engine.state().object(ability.object).unwrap().card().name == name
        {
            crews += 1;
        }
        engine.apply(answer).unwrap();
    }
    assert!(crews <= 1, "crewed {crews} times");
}

/// The bot's own first choice and what its search tries beside it leave out what changes nothing.
#[rstest]
fn no_ability_is_used_for_nothing(
    #[values(
        "Scandalmonger",
        "Vampiric Dragon",
        "Flamewar, Brash Veteran",
        "The Sound of Drums",
        "Fall of Cair Andros",
        "Voodoo Doll"
    )]
    name: &str,
    #[values(1, 2)] seed: u64,
) {
    let mut engine = garage(&[name]);
    let mut watch = Watch::default();
    let mut brains = [0, 1].map(|seat| paced_brain(Level::Hard, seed, pid(seat)));
    while let Some(decision) = engine.decision().cloned() {
        if engine.state().turn().number() != 9 {
            break;
        }
        let answer = brains[decision.player.index()].choose(&decision, Some(&engine));
        watch.answered(&engine, &decision, &answer);
        engine.apply(answer).unwrap();
    }
    let slips = watch.findings().iter().map(|found| found.slip);
    assert_eq!(
        slips
            .filter(|slip| *slip == Slip::AbilityForNothing)
            .count(),
        0
    );
}
