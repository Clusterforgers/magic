//! Goal: a question which counters a cost removes from among several permanents is the asked seat's own: while it waits and is answered in part, no other seat's view changes and the table is told only that the seat has priority, at two to four seats, for one kind of counter and for any; once it is paid every seat sees the counters gone alike.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::CountersChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_protocol::{DecidingView, DecisionName, StateView, project_events};
use mtg_testkit::cards::{bear, forest, free_creature};
use mtg_testkit::scenario::with_counters;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;
use serde_json::Value;

fn seat(index: usize) -> PlayerId {
    PlayerId::from_index(index)
}

/// Seat 0 controls an Altar that takes three counters from among its creatures, and two creatures with counters.
fn table(seats: usize, counter: &str) -> Scenario {
    let ability = format!(
        r#"{{"Activated":{{"cost":[{{"RemoveCountersAmong":{{{counter}"count":3,"from":[{{"Type":"Creature"}}]}}}}],"effects":[{{"GainLife":{{"amount":1}}}}]}}}}"#
    );
    let altar = Arc::new(
        CardDefinition::new("Altar")
            .with_type(CardType::Artifact)
            .with_rules(serde_json::from_str(&ability).unwrap()),
    );
    let cub = with_counters(
        ready(free_creature("Cub", 1, 1)),
        CounterKind::PlusOnePlusOne,
        2,
    );
    let mut scenario = Scenario::new(seats).battlefield(
        0,
        [
            ready(altar),
            with_counters(ready(bear()), CounterKind::PlusOnePlusOne, 3),
            cub,
        ],
    );
    for player in 0..seats {
        scenario = scenario
            .library(player, vec![forest(); 8])
            .hand(player, [forest()]);
    }
    scenario
}

fn views(driver: &Driver, seats: usize) -> Vec<Value> {
    (0..seats)
        .map(|player| StateView::for_player(driver.state(), seat(player)))
        .chain([StateView::for_spectator(driver.state())])
        .map(|view| serde_json::to_value(view).unwrap())
        .collect()
}

#[rstest]
fn the_question_reaches_its_own_seat_alone_and_the_counters_that_go_reach_all(
    #[values(2, 3, 4)] seats: usize,
    #[values("", r#""counter":"+1/+1","#)] counter: &str,
    #[values([3, 0], [2, 1], [1, 2])] removed: [u32; 2],
) {
    let mut driver = Driver::from_scenario(table(seats, counter)).unwrap();
    let before = driver.state().clone();
    let shown = views(&driver, seats);
    let logged = driver.engine().events().len();
    driver.begin_activation("Altar").unwrap();
    let decision = driver.decision().unwrap().clone();
    assert_eq!(decision.player, seat(0));
    assert!(
        matches!(decision.kind, DecisionKind::RemoveCounters(_)),
        "{decision:?}"
    );
    assert_eq!(views(&driver, seats), shown, "nothing shows while it waits");
    assert_eq!(
        driver.engine().events().len(),
        logged,
        "nothing is logged while it waits"
    );
    assert_eq!(
        DecidingView::told(driver.engine(), &decision),
        DecidingView {
            seat: seat(0),
            kind: DecisionName::Priority
        }
    );
    driver
        .answer(Answer::RemoveCounters(CountersChoice::Removed(
            removed.to_vec(),
        )))
        .unwrap();
    let events = driver.engine().events()[logged..].to_vec();
    let all: Vec<PlayerId> = (0..seats).map(seat).collect();
    let batches = project_events(&before, &events, &all, u64::try_from(logged).unwrap()).unwrap();
    for batch in &batches {
        assert_eq!(
            serde_json::to_value(&batch.events).unwrap(),
            serde_json::to_value(&batches[0].events).unwrap(),
            "the counters are public"
        );
    }
    for view in views(&driver, seats) {
        for (name, left) in [("Grizzly Bears", 3 - removed[0]), ("Cub", 2 - removed[1])] {
            let held: u64 = view["objects"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|object| object["name"] == name)
                .flat_map(|object| object["counters"].as_array().cloned().unwrap_or_default())
                .map(|counter| counter[1].as_u64().unwrap())
                .sum();
            assert_eq!(held, u64::from(left), "{name}");
        }
    }
}
