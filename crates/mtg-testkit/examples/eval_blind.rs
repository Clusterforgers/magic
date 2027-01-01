//! What the evaluation does not see: `cargo run --release -p mtg-testkit --example eval_blind -- [rule]...`, each
//! rule on trial named by its number. Two seats at an even table; each line gives seat 0 one thing a good player would not trade for nothing and prints what that changes in
//! `eval::evaluate`. Zero is blind; poison and a card in hand are there as the yardstick.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_engine::turn::Step;
use mtg_testkit::brain::Seen;
use mtg_testkit::brain::eval::evaluate;
use mtg_testkit::brain::knobs::{Knobs, on_trial, with_knobs};
use mtg_testkit::cards::{bear, island, keyworded, monarcher, w15a_initiator};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::scenario::{Scenario, ready};

/// An even table in seat 0's main phase.
fn even() -> Scenario {
    Scenario::new(2)
        .at(7, 0, Step::Main1)
        .battlefield(0, [island(), island(), island(), bear()].map(ready))
        .battlefield(1, [island(), island(), island(), bear()].map(ready))
}

/// The worth of the table to seat 0.
fn worth(engine: &Engine) -> f64 {
    evaluate(&Seen::new(engine.state(), PlayerId::from_index(0)))
}

/// The worth once seat 0 has cast the instant `spell`, its only card, and it has resolved.
fn after(spell: Arc<CardDefinition>) -> f64 {
    let name = spell.name.clone();
    let mut driver = Driver::from_scenario(even().hand(0, vec![spell])).unwrap();
    driver.cast(&name).unwrap();
    for _ in 0..20 {
        if driver.state().stack().is_empty() {
            break;
        }
        let decision = driver.decision().unwrap().clone();
        driver.answer(Driver::passive_answer(&decision)).unwrap();
    }
    assert_eq!(driver.state().stack().len(), 0);
    worth(driver.engine())
}

fn main() {
    let rules = std::env::args().skip(1);
    let trial = rules.fold(0, |on, rule| on | on_trial(rule.parse().unwrap()));
    let knobs = Knobs {
        trial,
        ..Knobs::TUNED
    };
    with_knobs(knobs, show);
}

/// A 3/3 for seat 0 with `keys`, which seat 1's one creature may not be able to block.
fn raider(keys: &[Keyword]) -> Scenario {
    let raider = ready(keyworded("Raider", 3, 3, keys));
    Scenario::new(2)
        .at(7, 0, Step::Main1)
        .battlefield(
            0,
            [
                ready(island()),
                ready(island()),
                ready(island()),
                ready(bear()),
                raider,
            ],
        )
        .battlefield(1, [island(), island(), island(), bear()].map(ready))
}

fn show() {
    let base = worth(&even().build().unwrap());
    let other = |name: &str| CounterKind::Other(name.into());
    let given = [
        ("a card in hand", even().hand(0, vec![bear()])),
        (
            "5 poison on seat 1",
            even().counters(1, CounterKind::Poison, 5),
        ),
        ("8 energy", even().counters(0, other("energy"), 8)),
        (
            "5 experience counters",
            even().counters(0, other("experience"), 5),
        ),
        (
            "an emblem that draws a card each upkeep",
            even().emblems(0, vec![card("Phyrexian Arena").unwrap()]),
        ),
        (
            "a graveyard of four cards with flashback",
            even().graveyard(0, vec![card("Faithless Looting").unwrap(); 4]),
        ),
    ];
    for (what, scenario) in given {
        let gained = worth(&scenario.build().unwrap()) - base;
        println!("{gained:+6.2}  {what}");
    }
    let plain = worth(&raider(&[]).build().unwrap());
    for (what, key) in [
        ("a 3/3 with fear, past the same 3/3 without", Keyword::Fear),
        ("a 3/3 with shadow", Keyword::Shadow),
        ("a 3/3 with trample", Keyword::Trample),
    ] {
        let gained = worth(&raider(&[key]).build().unwrap()) - plain;
        println!("{gained:+6.2}  {what}");
    }
    let crowned = after(monarcher("Crown")) - base;
    println!("{crowned:+6.2}  the monarch");
    let first = after(w15a_initiator("Undercity Map")) - base;
    println!("{first:+6.2}  the initiative");
}
