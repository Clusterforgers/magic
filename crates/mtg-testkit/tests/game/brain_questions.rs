//! Goal: each rule for the questions of a play is what finds the answer: with every rule Normal plays the position
//! right in several deals, and without that one rule it plays it wrong in some.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_testkit::brain::knobs::{Knobs, knobs, with_knobs};
use mtg_testkit::brain::suite::{cases, run};
use mtg_testkit::brain::{Level, brain};
use rstest::rstest;

/// How many of a few deals Normal plays the case `name` right in, without the rule `without`.
fn passed(name: &str, without: f64) -> u32 {
    let all = cases();
    let case = all.iter().find(|case| case.name == name).expect("the case");
    let left_out = Knobs { without, ..knobs() };
    let right = |seed: u32| {
        with_knobs(left_out, || {
            let seat = PlayerId::from_index(0);
            let mut bot = brain(Level::Normal, u64::from(seed), seat, false);
            run(case, bot.as_mut()).unwrap().passed
        })
    };
    (0..DEALS).map(|seed| u32::from(right(seed))).sum()
}

/// The deals each case is played in.
const DEALS: u32 = 8;

#[rstest]
#[case::shares("share_the_arc_by_toughness", 60.0)]
#[case::shares_over_two("split_the_bolt_over_two", 60.0)]
#[case::shares_a_walker("share_the_arc_with_the_walker", 60.0)]
#[case::orders("add_before_doubling_whatever_came_first", 63.0)]
#[case::gained_copy("copy_our_own_best", 64.0)]
#[case::swaps("sacrifice_the_one_that_pays", 68.0)]
#[case::burnt("burn_the_better_one_that_dies", 69.0)]
#[case::burnt_a_walker("burn_the_walker_that_dies", 69.0)]
#[case::costed_modes("destroy_the_enchantment_that_matters", 77.0)]
#[case::an_x_for_the_attack("slip_the_team_past_the_giants", 78.0)]
#[case::a_wall("remove_the_flyer_not_the_wall", 79.0)]
fn a_rule_finds_the_answer(#[case] name: &str, #[case] rule: f64) {
    assert_eq!(passed(name, 0.0), DEALS, "{name} with every rule");
    assert!(passed(name, rule) < DEALS, "{name} without {rule}");
}

#[rstest]
#[case("keep_the_bolt_whole_for_the_flyer")]
#[case("all_of_the_arc_for_the_win")]
#[case("promise_the_gift_to_save_the_board")]
#[case("no_gift_where_the_spell_is_enough")]
#[case("leave_the_kicker_for_the_creature")]
#[case("the_charm_that_wins")]
#[case("leave_the_kicker_for_the_creature")]
#[case("copy_their_better_one")]
#[case("sacrifice_the_least_one")]
#[case("burn_the_creature_beside_the_walkers")]
#[case("destroy_the_artifact_that_matters")]
#[case("destroy_the_artifact_and_the_enchantment")]
#[case("x_for_the_win")]
#[case("the_land_before_the_horde")]
#[case("remove_the_brute_not_the_wall")]
fn the_rules_leave_the_other_answer_where_it_is_right(#[case] name: &str) {
    assert_eq!(passed(name, 0.0), DEALS, "{name}");
}
