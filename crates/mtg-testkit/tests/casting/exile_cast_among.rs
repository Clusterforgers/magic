//! Goal: Etali, Primal Storm exiles the top card of every library and its controller may cast any number of the exiled spells for free in the order they choose (CR 608.2g), at tables of two to four seats: with two or more castable cards the caster picks the next one or none, a single card left is offered in the same way, a land is never offered and stays in exile, the cards not cast stay in exile, the spells go on the stack in the order cast, and a spell with X is cast with X 0.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_engine::Event;
use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{creature, forest};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::names;

/// The top card of a library from a spec: `land`, `fireball` (X spell with a target) or a bear named by the spec.
fn top(spec: &str) -> Arc<CardDefinition> {
    match spec {
        "land" => forest(),
        "fireball" => card("Fireball").unwrap(),
        name => creature(name, 3, &[], 2, 2),
    }
}

/// Etali attacks seat 1 and its controller casts `cast`, in that order: each pick takes the first of them not cast yet
/// among the cards offered (none when there is none). Returns the game,
/// the questions asked ("pick Alpha/Beta" with the names offered) and the events of the answers.
fn attack(tops: &[&str], cast: &[&str]) -> Result<(Driver, Vec<String>, Vec<Event>), ScriptError> {
    let mut scenario = Scenario::new(tops.len())
        .at(1, 0, Step::Main1)
        .battlefield(0, [ready(card("Etali, Primal Storm").unwrap())]);
    for (seat, spec) in tops.iter().enumerate() {
        scenario = scenario.library(seat, vec![top(spec)]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Etali, Primal Storm", 1)])?;
    let (mut asked, mut events, mut done) = (Vec::new(), Vec::new(), Vec::<String>::new());
    for _ in 0..40 {
        let decision = driver.decision()?.clone();
        match &decision.kind {
            DecisionKind::ChooseCards(options) => {
                let offered: Vec<(String, _)> = (options.from.iter())
                    .map(|id| (driver.state().object(*id).unwrap().card().name.clone(), *id))
                    .collect();
                let names: Vec<&str> = offered.iter().map(|(name, _)| name.as_str()).collect();
                asked.push(format!("pick {}", names.join("/")));
                let next = (cast.iter())
                    .filter(|name| !done.iter().any(|cast| cast == *name))
                    .find_map(|name| offered.iter().find(|(offered, _)| offered == name));
                let pick: Vec<_> = next.iter().map(|(_, id)| *id).collect();
                done.extend(next.map(|(name, _)| name.clone()));
                events.extend(driver.answer(Answer::ChooseCards(CardsChoice(pick)))?);
            }
            DecisionKind::ChooseTargets(_) => {
                let foe = driver.target_player(1);
                events.extend(driver.choose_targets(&[foe])?);
            }
            DecisionKind::Priority(_)
                if asked.is_empty()
                    && (driver.state().stack().iter())
                        .any(|id| driver.state().object(*id).unwrap().ability().is_some()) =>
            {
                driver.pass()?;
            }
            _ => break,
        }
    }
    Ok((driver, asked, events))
}

#[rstest]
#[case::two_seats_none(&["Alpha", "Beta"], &[], &["pick Alpha/Beta"])]
#[case::two_seats_one(&["Alpha", "Beta"], &["Beta"], &["pick Alpha/Beta", "pick Alpha"])]
#[case::two_seats_both_last_found_first(&["Alpha", "Beta"], &["Beta", "Alpha"], &["pick Alpha/Beta", "pick Alpha"])]
#[case::land_is_not_offered(&["Alpha", "land", "Gamma"], &["Gamma", "Alpha"], &["pick Alpha/Gamma", "pick Alpha"])]
#[case::only_lands(&["land", "land"], &[], &[])]
#[case::four_seats_some(
    &["Alpha", "land", "Gamma", "Delta"],
    &["Delta", "Alpha"],
    &["pick Alpha/Gamma/Delta", "pick Alpha/Gamma", "pick Gamma"]
)]
#[case::an_x_spell_with_x_0(&["fireball", "Beta", "land"], &["Beta", "Fireball"], &["pick Fireball/Beta", "pick Fireball"])]
fn any_number_of_the_exiled_spells_are_cast_free_in_the_order_chosen(
    #[case] tops: &[&str],
    #[case] cast: &[&str],
    #[case] asked: &[&str],
) -> Result<(), ScriptError> {
    let (driver, got, events) = attack(tops, cast)?;
    assert_eq!(got, asked);
    for spell in &events {
        if let Event::SpellCast { choices, .. } = spell {
            assert_eq!(choices.x.unwrap_or(0), 0);
        }
    }
    // The stack lists the spells bottom first: in the order they were cast.
    let stack = names(driver.state(), Zone::Stack);
    assert_eq!(stack, cast, "{stack:?}");
    let exile = names(driver.state(), Zone::Exile);
    assert_eq!(exile.len(), tops.len() - cast.len(), "{exile:?}");
    assert_eq!(
        exile.iter().filter(|name| *name == "Forest").count(),
        tops.iter().filter(|spec| **spec == "land").count()
    );
    Ok(())
}
