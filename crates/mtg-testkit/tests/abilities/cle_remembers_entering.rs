//! Goal: what a permanent chooses as it enters and remembers (CR 607.2d, 614.12) is the permanent's: a spell that
//! resolves and a card put onto the battlefield from the graveyard both hold their choice, two of them hold their own,
//! one with nothing to choose holds nothing, and one that comes back chooses anew.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::keyword::Keyword;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::keywords::keywords_of;
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_testkit::cards::free_creature;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_answer, cle_card, cle_settle, cle_table};

const GUARD: &str = "Dauntless Bodyguard";

/// Settles the stack; a choice of cards takes the one called `wanted`.
fn choose(driver: &mut Driver, wanted: &str) -> Result<(), ScriptError> {
    for _ in 0..60 {
        let DecisionKind::ChooseCards(options) = driver.decision()?.kind.clone() else {
            if matches!(driver.decision()?.kind, DecisionKind::Priority(_))
                && driver.state().stack().is_empty()
            {
                return Ok(());
            }
            cle_answer(driver)?;
            continue;
        };
        let state = driver.state();
        let picked = options
            .from
            .iter()
            .find(|id| state.object(**id).unwrap().card().name == wanted);
        let picked = vec![*picked.expect("the creature is offered")];
        driver.answer(Answer::ChooseCards(CardsChoice(picked)))?;
    }
    panic!("the stack does not settle");
}

/// The guard `id` is sacrificed, and the names of the creatures that are indestructible then.
fn sacrifice(driver: &mut Driver, id: ObjectId) -> Result<Vec<String>, ScriptError> {
    let DecisionKind::Priority(options) = driver.decision()?.kind.clone() else {
        panic!("seat 0 has priority");
    };
    let action = *options
        .abilities
        .iter()
        .find(|ability| ability.object == id)
        .unwrap();
    driver.answer(Answer::Priority(PriorityAction::Activate(action)))?;
    cle_settle(driver)?;
    let state = driver.state();
    let mut held: Vec<String> = ["One", "Two", "Three"]
        .into_iter()
        .filter(|name| {
            keywords_of(state, cle_all(driver, name)[0])
                .into_iter()
                .any(|keyword| matches!(keyword, Keyword::Indestructible))
        })
        .map(str::to_owned)
        .collect();
    held.sort();
    Ok(held)
}

#[rstest]
#[case::cast(false)]
#[case::from_the_graveyard(true)]
fn cle_each_guard_holds_its_own_choice(
    #[case] returns: bool,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let guard = || cle_card("dauntless_bodyguard");
    let crew = ["One", "Two", "Three"].map(|name| ready(free_creature(name, 1, 1)));
    let scenario = cle_table(seats, 2, vec![guard(), guard()]).battlefield(0, crew);
    let mut driver = Driver::from_scenario(scenario)?;
    let mut guards = Vec::new();
    for wanted in ["Two", "Three"] {
        driver.begin_cast(GUARD)?;
        choose(&mut driver, wanted)?;
        let new = cle_all(&driver, GUARD)
            .into_iter()
            .find(|id| !guards.contains(id))
            .unwrap();
        guards.push(new);
    }
    let mut first = "Two";
    if returns {
        for to in [ManualZone::Graveyard, ManualZone::Battlefield] {
            driver.manual(ManualAction::Move {
                object: guards[0],
                to,
            })?;
            choose(&mut driver, "One")?;
        }
        first = "One";
    }
    assert_eq!(sacrifice(&mut driver, guards[1])?, ["Three"]);
    let mut both = vec![first, "Three"];
    both.sort_unstable();
    assert_eq!(sacrifice(&mut driver, guards[0])?, both);
    Ok(())
}

#[test]
fn cle_a_guard_alone_holds_nothing() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(cle_table(2, 2, vec![cle_card("dauntless_bodyguard")]))?;
    driver.begin_cast(GUARD)?;
    cle_settle(&mut driver)?;
    let guard = cle_all(&driver, GUARD)[0];
    driver.manual(ManualAction::Move {
        object: guard,
        to: ManualZone::Hand,
    })?;
    cle_settle(&mut driver)?;
    assert_eq!(cle_all(&driver, GUARD), []);
    Ok(())
}
