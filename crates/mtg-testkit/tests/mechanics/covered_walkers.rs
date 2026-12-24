//! Goal: a planeswalker card that an Aura turned into a land is no planeswalker while that lasts, so it stays on the
//! battlefield at any loyalty and every invariant accepts it, and one that is a planeswalker still dies at no loyalty
//! (CR 704.5i), for several planeswalkers at two to four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::value::CounterKind;
use mtg_engine::zones::Zone;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, attached_to, ready, with_counters};
use rstest::rstest;

#[rstest]
fn a_walker_that_lost_its_loyalty_stays_only_while_it_is_a_land(
    #[values(2, 3, 4)] seats: usize,
    #[values("Jace Beleren", "Ajani Goldmane", "Garruk Wildspeaker")] walker: &str,
    #[values(false, true)] covered: bool,
) {
    let mut table = Scenario::new(seats).battlefield(
        1,
        [with_counters(
            ready(card(walker).unwrap()),
            CounterKind::Loyalty,
            3,
        )],
    );
    let mut own = vec![ready(card("Vampire Hexmage").unwrap())];
    if covered {
        let moon = ready(card("Imprisoned in the Moon").unwrap());
        own.push(attached_to(moon, 1, 0));
    }
    table = table.battlefield(0, own);
    let mut driver = Driver::from_scenario(table).unwrap();
    let id = driver.id_of(walker).unwrap();
    let target = driver.target_named(walker).unwrap();
    driver.begin_activation("Vampire Hexmage").unwrap();
    driver.choose_targets(&[target]).unwrap();
    // The driver checks every invariant after each answer.
    for _ in 0..seats {
        driver.pass().unwrap();
    }
    let object = driver.state().object(id);
    let stays = object.is_some_and(|o| o.zone() == Zone::Battlefield);
    assert_eq!(stays, covered, "{walker} at {seats} seats");
    if let Some(permanent) = object.filter(|_| covered).and_then(|o| o.permanent()) {
        assert_eq!(permanent.counters_of(&CounterKind::Loyalty), 0);
    }
}
