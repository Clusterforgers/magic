//! Goal: a resolution that lets its controller cast several cards has them cast one at a time in the order the caster chooses (CR 608.2g), so a later spell can target one cast before it: Etali's Twincast, exiled first, waits until the Lightning Bolt it copies is on the stack, the caster picks among two or more castable cards, a single one is asked yes or no and a land is never offered, at two to four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::choose::{CardsChoice, Target, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{bear, forest};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::{name_of, names};

/// The order the caster casts the exiled cards in.
const R6082G_ORDER: [&str; 3] = ["Lightning Bolt", "Twincast", "Grizzly Bears"];

/// Etali attacks seat 1 over the tops Twincast, Lightning Bolt, Grizzly Bears and Forest (one per seat, from seat 0):
/// the caster picks the cards in `R6082G_ORDER`, aims the Bolt at seat 1 and Twincast at the Bolt, and answers yes to a
/// single card. Returns the game and the questions asked ("pick" with the names offered, or the question's text).
fn r6082g_etali(seats: usize) -> Result<(Driver, Vec<String>), ScriptError> {
    let tops = [
        card("Twincast").unwrap(),
        card("Lightning Bolt").unwrap(),
        bear(),
        forest(),
    ];
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .battlefield(0, [ready(card("Etali, Primal Storm").unwrap())]);
    for (seat, top) in tops.into_iter().take(seats).enumerate() {
        scenario = scenario.library(seat, vec![top]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Etali, Primal Storm", 1)])?;
    let (mut asked, mut aimed) = (Vec::new(), 0);
    for _ in 0..40 {
        let decision = driver.decision()?.clone();
        match &decision.kind {
            DecisionKind::ChooseCards(options) => {
                let state = driver.state();
                let offered: Vec<String> = (options.from.iter())
                    .map(|id| name_of(state, *id))
                    .collect();
                asked.push(format!("pick {}", offered.join("/")));
                let next = R6082G_ORDER.iter().find_map(|name| {
                    (options.from.iter().copied()).find(|id| name_of(state, *id) == *name)
                });
                driver.answer(Answer::ChooseCards(CardsChoice(next.into_iter().collect())))?;
            }
            DecisionKind::YesNo(question) => {
                asked.push(question.text.clone());
                driver.answer(Answer::YesNo(YesNoChoice(true)))?;
            }
            // The Bolt is cast first, at seat 1; Twincast after it, at the Bolt.
            DecisionKind::ChooseTargets(_) => {
                let state = driver.state();
                let target = if aimed == 0 {
                    driver.target_player(1)
                } else {
                    let bolt = (state.stack().iter())
                        .find(|id| name_of(state, **id) == "Lightning Bolt")
                        .expect("the Bolt is on the stack");
                    Target::Object(state.object(*bolt).unwrap().reference())
                };
                aimed += 1;
                driver.choose_targets(&[target])?;
            }
            DecisionKind::Priority(_) if asked.is_empty() && !driver.state().stack().is_empty() => {
                driver.pass()?;
            }
            _ => break,
        }
    }
    Ok((driver, asked))
}

#[rstest]
#[case::two_seats(2, &[
    "Cast Lightning Bolt without paying its mana cost?",
    "Cast Twincast without paying its mana cost?",
])]
#[case::three_seats(3, &[
    "pick Lightning Bolt/Grizzly Bears",
    "pick Twincast/Grizzly Bears",
    "Cast Grizzly Bears without paying its mana cost?",
])]
#[case::four_seats_with_a_land(4, &[
    "pick Lightning Bolt/Grizzly Bears",
    "pick Twincast/Grizzly Bears",
    "Cast Grizzly Bears without paying its mana cost?",
])]
fn r6082g_a_spell_cast_later_targets_one_cast_before_it(
    #[case] seats: usize,
    #[case] asked: &[&str],
) -> Result<(), ScriptError> {
    let (driver, got) = r6082g_etali(seats)?;
    assert_eq!(got, asked);
    let state = driver.state();
    let stack = names(state, Zone::Stack);
    let cast = R6082G_ORDER.len().min(seats);
    assert_eq!(
        stack,
        R6082G_ORDER[..cast],
        "the stack lists them bottom first, as cast"
    );
    let bolt = state.object(state.stack()[0]).unwrap().reference();
    let twincast = state.object(state.stack()[1]).unwrap();
    assert_eq!(twincast.choices().targets, vec![vec![Target::Object(bolt)]]);
    assert_eq!(
        names(state, Zone::Exile),
        if seats == 4 {
            vec!["Forest"]
        } else {
            Vec::<&str>::new()
        }
    );
    Ok(())
}
