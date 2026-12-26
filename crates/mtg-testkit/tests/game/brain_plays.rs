//! Goal: each rule about a play that is easily overlooked (put a card aside, two spells for one, mana for a spell, an
//! ability used while the mana lasts, what grows before the land, cycling, the order of two spells, the land on the back of
//! a card, the Equipment for the attack, the mana of an answer) wins the suite
//! positions made for it, is what wins them, and leaves the positions beside them, where the same play is wrong, as
//! they are.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::brain::suite::{Theme, cases, run};
use mtg_testkit::brain::{Level, brain};
use rstest::rstest;

/// Whether `level` passes the case `name` with every rule but `without`.
fn passes(name: &str, level: Level, without: Option<Rule>) -> bool {
    let all = cases();
    let case = all.iter().find(|case| case.name == name).expect(name);
    let knobs = Knobs {
        without: without.map_or(0.0, |rule| f64::from(rule as u8)),
        ..Knobs::TUNED
    };
    let mut bot = brain(level, 7, PlayerId::from_index(0), false);
    with_knobs(knobs, || run(case, bot.as_mut()))
        .unwrap()
        .passed
}

#[rstest]
#[case::foretell(Rule::Aside, "foretell_with_mana_left_over")]
#[case::suspend_early(Rule::Aside, "suspend_on_the_first_turn")]
#[case::suspend_the_dear(Rule::Aside, "suspend_what_is_out_of_reach")]
#[case::plot(Rule::Aside, "plot_what_is_out_of_reach")]
#[case::prepared(Rule::Aside, "cast_the_prepared_spell")]
#[case::two_for_one(Rule::Pairs, "two_spells_for_the_price_of_one")]
#[case::ritual(Rule::Rituals, "a_ritual_for_the_dragon")]
#[case::landfall(Rule::Growing, "the_land_waits_for_the_tracker")]
#[case::cycling(Rule::Cycles, "cycle_the_spare_land")]
#[case::payoff(Rule::Order, "the_payoff_before_what_it_sees")]
#[case::cards_first(Rule::Finders, "draw_before_the_creature")]
#[case::spell_as_land(Rule::LandFaces, "the_land_not_the_spell")]
#[case::equipment(Rule::Equips, "equip_for_the_last_points")]
#[case::tempo(Rule::Tempo, "tap_out_for_a_solid_creature")]
#[case::other_side(Rule::LandFaces, "the_other_side_of_the_land")]
fn a_rule_is_what_finds_its_play(#[case] rule: Rule, #[case] position: &str) {
    assert!(passes(position, Level::Normal, None), "{position}");
    assert!(
        !passes(position, Level::Normal, Some(rule)),
        "{position} without {rule:?}"
    );
}

#[rstest]
#[case::many_levels(Rule::Sinks, "level_up_with_all_the_mana")]
fn a_rule_is_what_finds_the_play_of_hard(#[case] rule: Rule, #[case] position: &str) {
    assert!(passes(position, Level::Hard, None), "{position}");
    assert!(
        !passes(position, Level::Hard, Some(rule)),
        "{position} without {rule:?}"
    );
}

#[test]
fn normal_plays_right_where_the_overlooked_play_is_wrong() {
    // Open: levels that change nothing one by one.
    let open = ["level_up_with_all_the_mana"];
    let failed: Vec<&str> = cases()
        .iter()
        .filter(|case| case.theme == Theme::Play && !passes(case.name, Level::Normal, None))
        .map(|case| case.name)
        .collect();
    assert_eq!(failed, open);
}
