//! Goal: a permanent that exiled cards names them to every viewer while they stay in exile, one that exiled nothing
//! has no such field, two copies that exiled different cards are told apart by it, and each exiled card names the permanent whose leaving brings it back.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::decision::Answer;
use mtg_engine::{DecisionKind, Engine};
use mtg_protocol::{ObjectView, StateView};
use mtg_testkit::cards::{forest, free_creature};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};

const PRIEST: &str = "Banisher Priest";

fn views(engine: &Engine) -> [StateView; 3] {
    let state = engine.state();
    [
        StateView::for_player(state, PlayerId(0)),
        StateView::for_player(state, PlayerId(1)),
        StateView::for_spectator(state),
    ]
}

fn seen(view: &StateView, id: ObjectId) -> &ObjectView {
    view.objects.iter().find(|object| object.id == id).unwrap()
}

#[test]
fn two_copies_name_the_cards_they_exiled() {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .hand(0, [card(PRIEST).unwrap(), card(PRIEST).unwrap()])
            .battlefield(0, (0..6).map(|_| ready(card("Plains").unwrap())))
            .battlefield(
                1,
                ["Elk", "Owl"].map(|name| ready(free_creature(name, 1, 1))),
            )
            .library(0, [forest()])
            .library(1, [forest()]),
    )
    .unwrap();
    let prey = ["Elk", "Owl"].map(|name| driver.id_of(name).unwrap());
    let mut priests = Vec::new();
    for victim in prey {
        driver.cast(PRIEST).unwrap();
        for _ in 0..12 {
            let decision = driver.decision().unwrap().clone();
            if let DecisionKind::ChooseTargets(options) = &decision.kind {
                priests.push(options.source);
                let target = options
                    .legal
                    .iter()
                    .copied()
                    .find(|target| matches!(target, Target::Object(object) if object.id == victim))
                    .unwrap();
                driver
                    .answer(Answer::ChooseTargets(TargetChoice::Targets(vec![target])))
                    .unwrap();
            } else if driver.state().stack().is_empty()
                && priests.last().is_some_and(|_| {
                    driver.state().object(victim).unwrap().zone() == mtg_engine::zones::Zone::Exile
                })
            {
                break;
            } else {
                driver.pass().unwrap();
            }
        }
    }
    for view in views(driver.engine()) {
        for (priest, victim) in priests.iter().zip(prey) {
            assert_eq!(seen(&view, *priest).exiled_with, vec![victim]);
            assert_eq!(seen(&view, victim).exiled_until, Some(*priest));
            assert_eq!(seen(&view, *priest).exiled_until, None);
        }
        let plains = view
            .objects
            .iter()
            .find(|object| object.name == "Plains")
            .unwrap();
        let sent = serde_json::to_value(plains).unwrap();
        assert!(sent.get("exiled_with").is_none(), "{sent}");
    }
}
