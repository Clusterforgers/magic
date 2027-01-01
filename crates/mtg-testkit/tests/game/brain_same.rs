//! Goal: a bot game depends on its seed alone, whatever its thread played before: games with other knobs, games whose
//! answers were halted half-way, tokens that share a name with others; and a seat whose brain was given up answers as the
//! rules allow.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use mtg_core::halt::{self, Halt};
use mtg_engine::decision::Answer;
use mtg_engine::turn::Step;
use mtg_engine::{Decision, Engine};
use mtg_testkit::brain::combo::pilot::Pilot;
use mtg_testkit::brain::knobs::{Knobs, knobs};
use mtg_testkit::brain::{Level, SeatBrain, Settings, given_up, paced_brain};
use mtg_testkit::cards::free_creature;
use mtg_testkit::harness::{PlayOptions, play_brains};
use mtg_testkit::pilot_decks::pilot_setup;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// The answers of a game that are compared.
const ANSWERS: usize = 700;

/// A brain halted in the midst of every so many-th answer, as at a table that waits no longer.
struct Halted {
    inner: Box<dyn SeatBrain>,
    every: u64,
    asked: u64,
}

impl SeatBrain for Halted {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        self.asked += 1;
        let over = Arc::new(AtomicBool::new(self.asked.is_multiple_of(self.every)));
        let work = || halt::until(Halt::when(over), || self.inner.choose(decision, table));
        halt::caught(work).unwrap_or_else(|| given_up(decision))
    }
}

/// How the game of `seed` between a pilot and a Normal bot goes: its events, in words. With `halts` answers are given up.
fn game(seed: u64, halts: bool) -> String {
    let combos = Knobs {
        combos: 3.0,
        ..Knobs::TUNED
    };
    let pilot = Pilot::new(seed, pid(0), Settings::NORMAL.paced(), combos);
    let brains: [Box<dyn SeatBrain>; 2] =
        [Box::new(pilot), paced_brain(Level::Normal, seed, pid(1))];
    let mut brains = brains.map(|inner| {
        let every = if halts { 5 } else { u64::MAX };
        Box::new(Halted {
            inner,
            every,
            asked: 0,
        }) as Box<dyn SeatBrain>
    });
    let options = PlayOptions {
        max_answers: ANSWERS,
        check_invariants: false,
        ..PlayOptions::default()
    };
    match play_brains(pilot_setup(2, seed, 0).unwrap(), seed, options, &mut brains) {
        Ok(outcome) => format!("{:?}", outcome.events),
        Err(failure) => format!("{} {:?}", failure.kind, failure.events),
    }
}

#[rstest]
fn a_game_is_the_same_after_others(#[values(0, 1, 2, 3)] part: u64) {
    let seeds = move || (0..3).map(move |nth| 2_070_000 + 10 * part + nth);
    let after = std::thread::spawn(move || {
        for seed in seeds() {
            game(seed + 5, true);
            assert_eq!(knobs(), Knobs::TUNED, "seed {seed}");
        }
        seeds().map(|seed| game(seed, false)).collect::<Vec<_>>()
    });
    let after = after.join().unwrap();
    for (seed, after) in seeds().zip(after) {
        let alone = std::thread::spawn(move || game(seed, false))
            .join()
            .unwrap();
        let same = alone
            .bytes()
            .zip(after.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        let from = |text: &str| {
            text.chars()
                .skip(same.saturating_sub(200))
                .take(400)
                .collect::<String>()
        };
        assert!(
            alone == after,
            "seed {seed}:\n{}\n{}",
            from(&alone),
            from(&after)
        );
    }
}

const ATTACKS: &str = r#"{"Rule":{"rule":{"MustAttack":"This"}}}"#;
const BLOCKED: &str =
    r#"{"Rule":{"rule":{"Combat":{"who":"This","quirk":{"MustBeBlocked":"AtLeastOne"}}}}}"#;

#[rstest]
#[case::nothing_required(&[], (0, 0))]
#[case::one_attacks(&[ATTACKS], (1, 0))]
#[case::and_must_be_blocked(&[ATTACKS, BLOCKED], (1, 1))]
#[case::one_that_does_not_attack(&[BLOCKED], (0, 0))]
fn a_seat_given_up_does_what_the_rules_require(
    #[case] rules: &[&str],
    #[case] wanted: (usize, usize),
) {
    let mut card = (*free_creature("Bound", 2, 2)).clone();
    for rule in rules {
        card = card.with_rules(serde_json::from_str(rule).unwrap());
    }
    let mut engine = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .battlefield(
            0,
            [ready(Arc::new(card)), ready(free_creature("Idle", 3, 3))],
        )
        .battlefield(1, [ready(free_creature("Guard", 1, 1))])
        .build()
        .unwrap();
    let mut sent = (0, 0);
    while engine.state().turn().number() == 5 {
        let decision = engine.decision().unwrap().clone();
        let answer = given_up(&decision);
        match &answer {
            Answer::DeclareAttackers(attack) => sent.0 += attack.len(),
            Answer::DeclareBlockers(blocks) => sent.1 += blocks.len(),
            _ => {}
        }
        engine.apply(answer).unwrap();
    }
    assert_eq!(sent, wanted);
}
