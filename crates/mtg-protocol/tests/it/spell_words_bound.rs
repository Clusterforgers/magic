//! Goal: a spell whose words take the card writers minutes holds up no table: every seat's view and question is drawn in seconds at each step while Spinal Embrace is cast in combat, takes a creature of an opponent, untaps it and gives it up at the end step for life equal to its toughness.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::controller_of;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_protocol::{AskingView, StateView};
use mtg_testkit::cards::{free_creature, island, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::stopwatch::Stopwatch;
use mtg_testkit::{Driver, Scenario, ready, tapped};

/// Far above what the bounded words take and far below what the unbounded ones do.
const PATIENCE: Duration = Duration::from_secs(20);

/// Draws what every seat sees and is asked.
fn draw(driver: &Driver) {
    let started = Stopwatch::start();
    for seat in 0..4 {
        let viewer = PlayerId::from_index(seat);
        let _ = StateView::for_player(driver.state(), viewer);
        if let Ok(decision) = driver.decision() {
            let _ = AskingView::of(driver.state(), viewer, decision);
        }
    }
    assert!(started.worked() < PATIENCE, "{:?}", started.worked());
}

#[test]
fn spinal_embrace_is_cast_in_combat_and_every_view_is_drawn() {
    let lands = [island(), island(), island(), island(), swamp(), swamp()];
    let scenario = Scenario::new(4)
        .at(5, 0, Step::DeclareAttackers)
        .hand(0, [card("Spinal Embrace").unwrap()])
        .battlefield(0, lands.map(ready))
        .battlefield(0, [ready(free_creature("Raider", 2, 2))])
        .battlefield(3, [tapped(free_creature("Prize", 4, 5))]);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.attack(&[("Raider", 3)]).unwrap();
    draw(&driver);
    let prize = driver.id_of("Prize").unwrap();
    let me = PlayerId::from_index(0);
    driver.begin_cast("Spinal Embrace").unwrap();
    draw(&driver);
    let target = driver.target_named("Prize").unwrap();
    driver.choose_targets(&[target]).unwrap();
    draw(&driver);
    if matches!(driver.decision().unwrap().kind, DecisionKind::PayMana(_)) {
        driver
            .pay_tapping(
                &["Island", "Island", "Island", "Island", "Swamp", "Swamp"],
                0,
            )
            .unwrap();
    }
    draw(&driver);
    assert_eq!(driver.state().stack().len(), 1);
    while !driver.state().stack().is_empty() {
        driver.pass().unwrap();
        draw(&driver);
    }
    let taken = driver.state().object(prize).unwrap();
    assert_eq!(controller_of(driver.state(), prize), Some(me));
    assert!(!taken.permanent().unwrap().tapped());
    let life = driver.state().player(me).unwrap().life();
    for _ in 0..80 {
        if driver.state().object(prize).unwrap().zone() != Zone::Battlefield {
            break;
        }
        driver.answer_passively().unwrap();
        draw(&driver);
    }
    assert_eq!(
        driver.state().object(prize).unwrap().zone(),
        Zone::Graveyard(PlayerId::from_index(3))
    );
    assert_eq!(driver.state().player(me).unwrap().life(), life + 5);
}
