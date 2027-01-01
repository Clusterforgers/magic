//! Goal: a creature stays home for the attacks to come only when that lessens them, and on trial whenever it holds back
//! as much as it deals.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::keyword::Keyword;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_testkit::brain::Seen;
use mtg_testkit::brain::combat::{safe_attack, sentries_home};
use mtg_testkit::brain::knobs::{Knobs, Rule, on_trial, with_knobs};
use mtg_testkit::cards::keyworded_creature;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// How many of seat 0's 5/5 attack a seat without creatures at a table of three, beside a seat with `fliers` of 4/4 and
/// `ground` of 5/5 that took their turn.
fn sent(ours: usize, life: i32, fliers: usize, ground: usize) -> usize {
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
    let DecisionKind::DeclareAttackers(options) = &engine.decision().unwrap().kind else {
        panic!("no attack is asked for");
    };
    let seen = Seen::new(engine.state(), pid(0));
    with_knobs(Knobs::TUNED, || safe_attack(&seen, options)).len()
}

#[rstest]
#[case::fliers_pass_them_by(3, 12, 3, 0, 3)]
#[case::one_too_many_for_the_ground(4, 9, 1, 1, 3)]
#[case::one_for_each_on_the_ground(5, 9, 1, 2, 3)]
#[case::all_of_them_block(2, 6, 1, 2, 0)]
#[case::too_few_to_block_enough(3, 8, 2, 2, 1)]
fn who_blocks_nothing_attacks(
    #[case] ours: usize,
    #[case] life: i32,
    #[case] fliers: usize,
    #[case] ground: usize,
    #[case] sends: usize,
) {
    assert_eq!(sent(ours, life, fliers, ground), sends);
}

/// How many of seat 0's creatures of these sizes still attack a player at `life` who has those of `theirs`, under the
/// trial of the rule.
fn going(
    ours: &[(i32, i32)],
    theirs: &[(i32, i32)],
    life: i32,
    keys: &[Keyword],
    seats: usize,
) -> usize {
    let army = |name: &str, sizes: &[(i32, i32)], keys: &[Keyword]| {
        let of = sizes.iter().enumerate().map(|(n, (power, toughness))| {
            let name = format!("{name} {n}");
            ready(keyworded_creature(&name, 2, &[], *power, *toughness, keys))
        });
        of.collect::<Vec<_>>()
    };
    let engine = Scenario::new(seats)
        .at(9, 0, Step::DeclareAttackers)
        .battlefield(0, army("Ours", ours, keys))
        .battlefield(1, army("Theirs", theirs, &[]))
        .life(1, life)
        .build()
        .unwrap();
    let DecisionKind::DeclareAttackers(options) = &engine.decision().unwrap().kind else {
        panic!("no attack is asked for");
    };
    let seen = Seen::new(engine.state(), pid(0));
    let at = |id| (id, AttackTarget::Player(pid(1)));
    let all = options.attackers.iter().map(|one| at(one.object)).collect();
    let knobs = Knobs {
        trial: on_trial(Rule::Sentries as u32),
        ..Knobs::TUNED
    };
    with_knobs(knobs, || sentries_home(&seen, options, all)).len()
}

#[rstest]
#[case::holds_back_as_much(&[(2, 2)], &[(2, 1)], 20, &[], 2, 0)]
#[case::holds_back_more(&[(2, 2)], &[(3, 2)], 20, &[], 2, 0)]
#[case::deals_more(&[(4, 4)], &[(2, 1)], 20, &[], 2, 1)]
#[case::holds_nothing_back(&[(2, 1)], &[(3, 3)], 20, &[], 2, 1)]
#[case::nobody_to_hold_back(&[(2, 2)], &[], 20, &[], 2, 1)]
#[case::one_guard_is_enough(&[(2, 2), (2, 2)], &[(2, 1)], 20, &[], 2, 1)]
#[case::stays_awake(&[(2, 2)], &[(2, 1)], 20, &[Keyword::Vigilance], 2, 1)]
#[case::kills(&[(2, 2), (2, 2)], &[(2, 1)], 2, &[], 2, 2)]
#[case::among_several(&[(2, 2)], &[(2, 1)], 20, &[], 3, 1)]
fn who_holds_back_as_much_stays(
    #[case] ours: &[(i32, i32)],
    #[case] theirs: &[(i32, i32)],
    #[case] life: i32,
    #[case] keys: &[Keyword],
    #[case] seats: usize,
    #[case] goes: usize,
) {
    assert_eq!(going(ours, theirs, life, keys, seats), goes);
}
