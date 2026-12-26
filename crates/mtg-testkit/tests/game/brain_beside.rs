//! Goal: the evaluation counts what a player has beside cards in hand, permanents and life, for the seat and against it,
//! and never more than a good hand.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_engine::Engine;
use mtg_engine::turn::Step;
use mtg_testkit::brain::Seen;
use mtg_testkit::brain::eval::evaluate;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::cards::{bear, island, monarcher, w15a_initiator};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::scenario::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// An even table in seat 0's main phase.
fn even(seats: usize) -> Scenario {
    let mine = || [island(), island(), island(), bear()].map(ready);
    let table = Scenario::new(seats).at(7, 0, Step::Main1);
    (0..seats).fold(table, |table, seat| table.battlefield(seat, mine()))
}

/// The worth of the table to seat 0, with and without `rule`.
fn worth(engine: &Engine, rule: Rule) -> (f64, f64) {
    let seen = Seen::new(engine.state(), pid(0));
    let mut blind = Knobs::TUNED;
    blind.without = f64::from(rule as u8);
    (
        with_knobs(Knobs::TUNED, || evaluate(&seen)),
        with_knobs(blind, || evaluate(&seen)),
    )
}

/// The table once seat 0 has cast the instant `spell`, its only card, and it has resolved.
fn after(seats: usize, spell: Arc<CardDefinition>) -> Engine {
    let name = spell.name.clone();
    let mut driver = Driver::from_scenario(even(seats).hand(0, vec![spell])).unwrap();
    driver.cast(&name).unwrap();
    while !driver.state().stack().is_empty() {
        driver.answer_passively().unwrap();
    }
    driver.engine().clone()
}

#[rstest]
#[case::energy(Rule::Stores, |table: Scenario, seat| table.counters(seat, CounterKind::Other("energy".into()), 8))]
#[case::experience(Rule::Stores, |table: Scenario, seat| table.counters(seat, CounterKind::Other("experience".into()), 5))]
#[case::emblem(Rule::Crowns, |table: Scenario, seat| table.emblems(seat, vec![card("Phyrexian Arena").unwrap()]))]
#[case::flashback(Rule::Stores, |table: Scenario, seat| table.graveyard(seat, vec![card("Faithless Looting").unwrap(); 4]))]
fn what_a_player_has_beside_the_table_counts(
    #[case] rule: Rule,
    #[case] give: fn(Scenario, usize) -> Scenario,
    #[values(2, 4)] seats: usize,
) {
    let (base, blind) = worth(&even(seats).build().unwrap(), rule);
    assert!((base - blind).abs() < 1e-9);
    let (mine, unread) = worth(&give(even(seats), 0).build().unwrap(), rule);
    assert!(
        mine > base + 1.0 && mine < base + 10.0,
        "{mine} against {base}"
    );
    assert!((unread - blind).abs() < 1e-9);
    let (theirs, _) = worth(&give(even(seats), 1).build().unwrap(), rule);
    assert!(theirs < base - 0.2, "{theirs} against {base}");
}

#[rstest]
#[case::monarch(monarcher("Crown"))]
#[case::initiative(w15a_initiator("Undercity Map"))]
fn a_designation_is_worth_more_than_the_card_that_brings_it(
    #[case] spell: Arc<CardDefinition>,
    #[values(2, 4)] seats: usize,
) {
    let (before, _) = worth(
        &even(seats)
            .hand(0, vec![Arc::clone(&spell)])
            .build()
            .unwrap(),
        Rule::Crowns,
    );
    let (now, blind) = worth(&after(seats, spell), Rule::Crowns);
    assert!(
        now > before && blind < before,
        "{before}, {now}, {blind} without"
    );
}
