//! Goal: at the largest table the engine allows, twenty thousand permanents, a thought of every level ends below the
//! server's think deadline and its answer is one the rules take; a bot without a clock ends its thoughts too, with the
//! same answers in every run. A seat with no time to weigh an attack sends everything at a player who dies of it whatever
//! blocks, and else nobody.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_testkit::brain::combat::swarm;
use mtg_testkit::brain::seen::Seen;
use mtg_testkit::brain::{Level, SeatBrain, brain, paced_brain};
use mtg_testkit::cards::free_creature;
use mtg_testkit::crowd::Throng;
use mtg_testkit::stopwatch::Stopwatch;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// The server's think deadline: no decision may take longer.
const DEADLINE: Duration = Duration::from_secs(5);

/// The permanents laid, just below the most a battlefield holds.
const LAID: usize = 19_800;

/// The permanents of the mixed crowd: thousands of them change all others, and the layers note each pair.
const MIXED: usize = 5_000;

/// The first `answers` answers at the `throng` of `brains`, each taken by the rules, and the longest thought.
fn answered(
    throng: Throng,
    answers: usize,
    brains: impl Fn(PlayerId) -> Box<dyn SeatBrain>,
) -> (Vec<Answer>, Duration) {
    let laid = match throng {
        Throng::Mixed => MIXED,
        _ => LAID,
    };
    let mut engine = Engine::new(throng.setup(laid).unwrap()).unwrap();
    let seats = engine.state().players().len();
    let mut brains: Vec<_> = (0..seats)
        .map(|n| brains(PlayerId::from_index(n)))
        .collect();
    let mut given = Vec::new();
    let mut longest = Duration::ZERO;
    while given.len() < answers {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let watch = Stopwatch::start();
        let answer = brains[decision.player.index()].choose(&decision, Some(&engine));
        longest = longest.max(watch.worked());
        engine.apply(answer.clone()).unwrap();
        given.push(answer);
    }
    (given, longest)
}

#[rstest]
fn a_timed_thought_ends_within_its_deadline(
    #[values(Level::Easy, Level::Normal, Level::Hard, Level::VeryHard)] level: Level,
    #[values(Throng::Doubled, Throng::Mixed, Throng::Alike, Throng::Counted)] throng: Throng,
) {
    let (given, longest) = answered(throng, 4, |seat| brain(level, 11, seat, true));
    assert_ne!(given.len(), 0, "nothing was asked");
    assert!(longest < DEADLINE, "{level:?} thought {longest:?}");
}

#[rstest]
fn a_thought_without_a_clock_ends_at_the_same_place(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values(Throng::Doubled, Throng::Alike)] throng: Throng,
) {
    let play = || answered(throng, 3, |seat| paced_brain(level, 11, seat));
    assert_eq!(play().0, play().0);
}

#[rstest]
#[case::nobody_blocks(3, 2, 0, 6, true)]
#[case::one_short(3, 2, 0, 7, false)]
#[case::each_blocker_stops_one(5, 2, 2, 6, true)]
#[case::too_many_blockers(5, 2, 3, 6, false)]
#[case::a_crowd(300, 1, 250, 40, true)]
#[case::a_crowd_held_off(300, 1, 280, 40, false)]
fn without_time_all_attack_where_it_surely_kills(
    #[case] sent: usize,
    #[case] power: i32,
    #[case] blockers: usize,
    #[case] life: i32,
    #[case] goes: bool,
) {
    let engine = Scenario::new(3)
        .at(9, 0, Step::DeclareAttackers)
        .battlefield(0, vec![ready(free_creature("Ours", power, 2)); sent])
        .battlefield(2, vec![ready(free_creature("Theirs", 1, 1)); blockers])
        .life(1, 1_000)
        .life(2, life)
        .build()
        .unwrap();
    let DecisionKind::DeclareAttackers(options) = &engine.decision().unwrap().kind else {
        panic!("no attack is asked for");
    };
    let attack = swarm(&Seen::new(engine.state(), pid(0)), options);
    assert_eq!(attack.is_some(), goes);
    if let Some(attack) = attack {
        assert_eq!(attack.len(), sent);
        let at = AttackTarget::Player(pid(2));
        assert!(attack.iter().all(|(_, target)| *target == at));
    }
}
