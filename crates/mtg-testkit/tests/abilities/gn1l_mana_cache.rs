//! Goal: Mana Cache puts a charge counter for each untapped land that player controls at the beginning of each player's
//! end step, counting the lands of the player whose turn it is and not its controller's, at two to four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::value::CounterKind;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_testkit::cards::mountain;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// Answers every question passively until nothing is on the stack or resolving and priority is asked.
fn settle(driver: &mut Driver) -> Result<(), ScriptError> {
    for _ in 0..200 {
        let idle = driver.state().stack().is_empty() && driver.state().resolving().is_none();
        if idle && matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
            return Ok(());
        }
        driver.answer_passively()?;
    }
    Err(ScriptError::Stuck("settling".into()))
}

/// The charge counters on Mana Cache.
fn charge(driver: &Driver) -> u32 {
    let cache = driver.id_of("Mana Cache").unwrap();
    driver
        .state()
        .object(cache)
        .unwrap()
        .permanent()
        .unwrap()
        .counters_of(&CounterKind::Charge)
}

#[rstest]
fn mana_cache_counts_the_lands_of_the_player_whose_end_step_it_is(#[values(2, 3, 4)] seats: usize) {
    // Seat 0 controls the Cache and one Mountain, seat 1 three Mountains, the other seats none.
    let scenario = Scenario::new(seats)
        .battlefield(0, [ready(card("Mana Cache").unwrap()), ready(mountain())])
        .battlefield(1, [ready(mountain()), ready(mountain()), ready(mountain())]);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    let mut expected = 0;
    for (turn, lands) in [(1, 1), (2, 3), (3, 0), (4, 0)].into_iter().take(seats) {
        driver.idle_until(turn, Step::End).unwrap();
        settle(&mut driver).unwrap();
        expected += lands;
        assert_eq!(
            charge(&driver),
            expected,
            "after the end step of turn {turn}"
        );
    }
}
