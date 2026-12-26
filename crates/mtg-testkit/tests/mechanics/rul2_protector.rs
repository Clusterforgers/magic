//! Goal: a battle whose protector left the game, or controls it now, gets another opponent of its controller as its protector (CR 704.5w, 704.5x): at once when only one is left, else the one its controller names; a battle that is no Siege goes to its controller, a protector who stays is kept, and the log replays to the same state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Subtype};
use mtg_core::ids::PlayerId;
use mtg_engine::battle::protector;
use mtg_engine::choose::{ChoiceOption, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::replay;
use mtg_testkit::scenario::{protected_by, with_counters};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::pid;

/// Seat 0 controls a battle, a Siege or of no type, that seat `of` protects, in its own main phase.
fn game(seats: usize, of: usize, siege: bool) -> Result<Driver, ScriptError> {
    let mut front = CardDefinition::new("Front").with_type(CardType::Battle);
    if siege {
        front.subtypes = vec![Subtype("Siege".to_owned())];
    }
    let front = Arc::new(front);
    let front = with_counters(ready(front), CounterKind::defense(), 4);
    Driver::from_scenario(Scenario::new(seats).battlefield(0, [protected_by(front, of)]))
}

fn protects(driver: &Driver) -> Option<PlayerId> {
    protector(driver.state(), driver.id_of("Front").unwrap())
}

#[rstest]
#[case::a_protector_who_stays(3, 1, true, Some(2), &[], 1)]
#[case::the_last_opponent_at_once(3, 1, true, Some(1), &[], 2)]
#[case::one_of_two(4, 1, true, Some(1), &[2, 3], 3)]
#[case::its_controller_beside_one_opponent(2, 0, true, None, &[], 1)]
#[case::its_controller_beside_three(4, 0, true, None, &[1, 2, 3], 3)]
#[case::no_siege_and_its_protector_leaves(3, 1, false, Some(1), &[], 0)]
#[case::no_siege_its_controller_protects(3, 0, false, None, &[], 0)]
fn another_opponent_protects_the_battle(
    #[case] seats: usize,
    #[case] of: usize,
    #[case] siege: bool,
    #[case] leaves: Option<usize>,
    #[case] asked: &[usize],
    #[case] after: usize,
) -> Result<(), ScriptError> {
    let mut driver = game(seats, of, siege)?;
    if let Some(seat) = leaves {
        driver.concede(pid(seat))?;
    }
    if let DecisionKind::ChooseOption(options) = driver.decision()?.kind.clone() {
        let seats: Vec<ChoiceOption> = asked
            .iter()
            .map(|seat| ChoiceOption::Player(pid(*seat)))
            .collect();
        assert_eq!(options.options, seats);
        assert_eq!(driver.decision()?.player, pid(0));
        driver.answer(Answer::ChooseOption(OptionChoice(asked.len() - 1)))?;
    } else {
        assert!(asked.is_empty(), "no protector is asked");
    }
    assert!(matches!(driver.decision()?.kind, DecisionKind::Priority(_)));
    assert_eq!(protects(&driver), Some(pid(after)));
    if leaves.is_none() {
        let replayed = replay(driver.engine().setup(), driver.engine().events()).unwrap();
        assert_eq!(replayed.state_hash(), driver.state().state_hash());
    }
    Ok(())
}
