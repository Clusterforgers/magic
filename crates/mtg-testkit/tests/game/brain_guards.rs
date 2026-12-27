//! Goal: a creature stays home for the attacks to come only when that lessens them, and nothing does where they are lethal
//! whatever stays home.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::keyword::Keyword;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_testkit::brain::Seen;
use mtg_testkit::brain::combat::safe_attack;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::cards::keyworded_creature;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// How many of seat 0's 5/5 attack a seat without creatures at a table of three, beside a seat with `fliers` of 4/4 and
/// `ground` of 5/5 that took their turn; the rules of `without` are left out.
fn sent(ours: usize, life: i32, fliers: usize, ground: usize, without: Rule) -> usize {
    let army = |name: &str, many: usize, keys: &[Keyword], size: i32| {
        let of = (0..many).map(|n| {
            ready(keyworded_creature(
                &format!("{name} {n}"),
                5,
                &[],
                size,
                size,
                keys,
            ))
        });
        of.collect::<Vec<_>>()
    };
    let engine = Scenario::new(3)
        .at(9, 0, Step::DeclareAttackers)
        .battlefield(0, army("Ours", ours, &[], 5))
        .battlefield(1, army("Flier", fliers, &[Keyword::Flying], 4))
        .battlefield(1, army("Ground", ground, &[], 5))
        .life(0, life)
        .life(2, 40)
        .build()
        .unwrap();
    let mut knobs = Knobs::TUNED;
    knobs.without = f64::from(without as u8);
    let DecisionKind::DeclareAttackers(options) = &engine.decision().unwrap().kind else {
        panic!("no attack is asked for");
    };
    let seen = Seen::new(engine.state(), pid(0));
    with_knobs(knobs, || safe_attack(&seen, options)).len()
}

#[rstest]
#[case::fliers_pass_them_by(3, 12, 3, 0, 3)]
#[case::one_too_many_for_the_ground(4, 9, 1, 1, 3)]
#[case::one_for_each_on_the_ground(5, 9, 1, 2, 3)]
#[case::all_of_them_block(2, 6, 1, 2, 0)]
fn who_blocks_nothing_attacks(
    #[case] ours: usize,
    #[case] life: i32,
    #[case] fliers: usize,
    #[case] ground: usize,
    #[case] sends: usize,
) {
    assert_eq!(sent(ours, life, fliers, ground, Rule::Doomed), sends);
}

#[test]
fn a_seat_that_falls_whatever_it_does_attacks_with_all() {
    assert_eq!(sent(3, 8, 2, 2, Rule::VainGuard), 3);
}
